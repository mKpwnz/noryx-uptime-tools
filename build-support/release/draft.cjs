const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const {versionFromCargo, releasePullRequest, checkTag, ensureTag} = require('./metadata.cjs');

const {LEGACY, filesFor, noticesFor, licensesFile} = require('./files.cjs');
const LEGACY_LIMIT = 32 * 1024 * 1024;
const UPDATE_LIMIT = 128 * 1024 * 1024;
const MAC_NOTICE = '> **EXPERIMENTAL: macOS Apple Silicon (ARM64) and Intel (x64).** Both require macOS 14+ and a Metal GPU. Not notarized; native GUI/game integration remains unverified. Manual updates only.';

function renderNotes(body, version, repo) {
    if (!body?.trim() || body.length > 65536) throw new Error('Release description is empty or too large.');
    const files = {...filesFor(version), licenses: licensesFile(version)};
    const values = {version, tag: `v${version}`};
    for (const [platform, file] of Object.entries(files)) {
        values[`${platform}_file`] = file;
        values[`${platform}_url`] = `https://github.com/${repo.owner}/${repo.repo}/releases/download/v${version}/${file}`;
    }
    let notes = body.trim().replace(/\{\{([a-z][a-z0-9_]*)\}\}/g, (_, key) => {
        if (!Object.hasOwn(values, key)) throw new Error(`Unknown release placeholder: {{${key}}}`);
        return values[key];
    });
    for (const arch of ['arm64', 'x64']) {
        notes = notes.replaceAll(`noryx-uptime-tools-macos-${arch}.zip`, files[`macos_${arch}`]);
    }
    for (const [platform, legacy] of Object.entries(LEGACY)) {
        notes = notes.replaceAll(`/releases/download/v${version}/${legacy}`, `/releases/download/v${version}/${files[platform]}`);
    }
    if (!notes.includes(values.licenses_url)) notes += `\n\n[Complete open-source license texts](${values.licenses_url})`;
    if (!notes.includes(MAC_NOTICE)) notes += `\n\n${MAC_NOTICE}`;
    return notes;
}

function asset(name, data, compatibility = false) {
    return {name, data, size: data.length, compatibility,
        digest: `sha256:${crypto.createHash('sha256').update(data).digest('hex')}`};
}
function readAssets(directory, version) {
    const files = filesFor(version);
    const notices = noticesFor(version);
    const names = [...Object.values(files), ...Object.values(notices)];
    const entries = fs.readdirSync(directory, {withFileTypes: true});
    if (entries.length !== names.length || entries.some(e => !e.isFile() || !names.includes(e.name))) {
        throw new Error('Expected exactly four Tools packages and four notice files; no Lab or extra entries.');
    }
    const result = [];
    for (const name of Object.values(files)) {
        const filename = path.join(directory, name);
        const stat = fs.lstatSync(filename);
        if (!stat.isFile() || stat.size < 512 || stat.size > 256 * 1024 * 1024) throw new Error(`Invalid artifact: ${name}`);
        if ([files.windows, files.linux].includes(name) && stat.size > UPDATE_LIMIT) {
            throw new Error(`Package exceeds the 128 MiB updater limit: ${name}`);
        }
        const data = fs.readFileSync(filename);
        const valid = name.endsWith('.dmg') ? data.subarray(-512, -508).toString() === 'koly' :
            name.endsWith('.exe') ? data.subarray(0, 2).toString() === 'MZ' :
                data.subarray(0, 4).equals(Buffer.from([0x7f, 0x45, 0x4c, 0x46]));
        if (!valid) throw new Error(`Unexpected artifact format: ${name}`);
        result.push(asset(name, data));
    }
    const sections = [`NORYX | Uptime Tools v${version} — complete license texts\n`];
    for (const [platform, name] of Object.entries(notices)) {
        const filename = path.join(directory, name);
        const stat = fs.lstatSync(filename);
        if (!stat.isFile() || stat.size < 64 || stat.size > 16 * 1024 * 1024) throw new Error(`Invalid notices: ${name}`);
        const text = new TextDecoder('utf-8', {fatal: true}).decode(fs.readFileSync(filename));
        if (text.includes('\0') || !text.includes('MIT License')) throw new Error(`Incomplete notices: ${name}`);
        sections.push(`\n========== ${platform} ==========\n${text}`);
    }
    for (const [platform, name] of Object.entries(LEGACY)) {
        // Pre-0.1.4 clients can truncate larger downloads on HTTP/2.
        const canonical = result.find(a => a.name === files[platform]);
        if (canonical.size <= LEGACY_LIMIT) result.push(asset(name, canonical.data, true));
    }
    result.push(asset(licensesFile(version), Buffer.from(sections.join('\n'))));
    return result;
}

async function findRelease(github, repo, tag) {
    const matches = [];
    for (let page = 1; page <= 4; page++) {
        const releases = (await github.rest.repos.listReleases({...repo, per_page: 100, page})).data;
        matches.push(...releases.filter(release => release.tag_name === tag));
        if (matches.length > 1) throw new Error('Multiple release candidates use this version.');
        if (releases.length < 100) return matches[0] ?? null;
    }
    throw new Error('Release history exceeds the bounded lookup; refusing an ambiguous new draft.');
}

function assertOwnedDraft(release, sha, marker, tag) {
    if (!release.draft) throw new Error('Release is already published; it will not be modified.');
    if (release.target_commitish !== sha || !release.body?.includes(marker)) {
        throw new Error('Existing draft belongs to another/manual candidate; it will not be overwritten.');
    }
    if (tag && release.tag_name !== tag) throw new Error('Draft version tag differs; refusing an untagged release.');
}

async function uploadAssets(github, repo, release, assets, sha, marker, tag) {
    const existing = (await github.rest.repos.listReleaseAssets({...repo, release_id: release.id, per_page: 100})).data;
    const expected = assets.map(asset => asset.name);
    if (existing.length > expected.length || existing.some(a => !expected.includes(a.name))) {
        throw new Error('Unexpected assets in draft; refusing to overwrite them.');
    }
    for (const asset of assets) {
        const current = (await github.rest.repos.getRelease({...repo, release_id: release.id})).data;
        assertOwnedDraft(current, sha, marker, tag);
        const prior = existing.find(a => a.name === asset.name);
        if (prior) {
            if (prior.state !== 'uploaded' || prior.digest !== asset.digest) throw new Error(`Draft asset mismatch: ${asset.name}`);
            continue;
        }
        const label = asset.compatibility ? 'Legacy updater compatibility (identical versioned package)' : asset.name.includes('macos-arm64') ? 'macOS Apple Silicon ARM64 (EXPERIMENTAL)' :
            asset.name.includes('macos-x64') ? 'macOS Intel x64 (EXPERIMENTAL)' : asset.name;
        const uploaded = (await github.rest.repos.uploadReleaseAsset({
            ...repo, release_id: release.id, name: asset.name, label, data: asset.data,
            headers: {'content-type': asset.name.endsWith('.dmg') ? 'application/x-apple-diskimage' : 'application/octet-stream', 'content-length': asset.size},
        })).data;
        if (uploaded.digest !== asset.digest) throw new Error(`Uploaded digest differs: ${asset.name}`);
    }
}

async function createDraft({github, context, core, directory = 'target/release-artifacts', prNumber}) {
    if (context.ref !== 'refs/heads/release') throw new Error('Only the release branch may create drafts.');
    const version = versionFromCargo(fs.readFileSync('Cargo.toml', 'utf8'));
    const pr = (await github.rest.pulls.get({...context.repo, pull_number: Number(prNumber)})).data;
    releasePullRequest([pr], context.sha);
    const notes = renderNotes(pr.body, version, context.repo);
    const assets = readAssets(directory, version);
    await checkTag(github, context.repo, `v${version}`, context.sha);
    const marker = `<!-- noryx-release-source:${context.sha} -->`;
    const ready = `<!-- noryx-release-ready:${context.sha} -->`;
    const title = `NORYX | Uptime Tools v${version}`;
    const tag = `v${version}`;
    let release = await findRelease(github, context.repo, `v${version}`);
    if (release) assertOwnedDraft(release, context.sha, marker, tag);
    await ensureTag(github, context.repo, tag, context.sha);
    if (!release) release = (await github.rest.repos.createRelease({
        ...context.repo, tag_name: `v${version}`, target_commitish: context.sha,
        name: `[UPLOADING] ${title}`, body: `${marker}\nPackages are uploading. Do not publish yet.`, draft: true, prerelease: false,
    })).data;
    assertOwnedDraft(release, context.sha, marker, tag);
    await uploadAssets(github, context.repo, release, assets, context.sha, marker, tag);
    const current = (await github.rest.repos.getRelease({...context.repo, release_id: release.id})).data;
    assertOwnedDraft(current, context.sha, marker, tag);
    if (!current.body.includes(ready)) {
        release = (await github.rest.repos.updateRelease({
            ...context.repo, release_id: release.id, name: title, tag_name: tag,
            body: `${notes}\n\n${marker}\n${ready}`, draft: true,
        })).data;
    }
    const verified = (await github.rest.repos.getRelease({...context.repo, release_id: release.id})).data;
    assertOwnedDraft(verified, context.sha, marker, tag);
    if (!verified.body.includes(ready)) throw new Error('Draft readiness was not persisted.');
    await core.summary.addHeading('Release draft ready').addLink(title, release.html_url).write();
}

module.exports = { MAC_NOTICE, renderNotes, readAssets, assertOwnedDraft, createDraft};
