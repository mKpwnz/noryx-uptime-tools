const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const {versionFromCargo, releasePullRequest, checkTag, ensureTag} = require('./metadata.cjs');

const {LEGACY, filesFor, noticesFor, licensesFile} = require('./files.cjs');
const UPDATE_LIMIT = 512 * 1024 * 1024;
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

function asset(name, data) {
    return {name, data, size: data.length,
        digest: `sha256:${crypto.createHash('sha256').update(data).digest('hex')}`};
}
function validatePackageSize(name, size) {
    if (size > UPDATE_LIMIT) throw new Error(`Package exceeds the 512 MiB updater limit: ${name}`);
    if (size < 512) throw new Error(`Invalid artifact: ${name}`);
}

// Validate all packages before any remote write. Only materialize one upload at a time.
function packageAsset(name, filename) {
    const stat = fs.lstatSync(filename);
    if (!stat.isFile()) throw new Error(`Invalid artifact: ${name}`);
    const size = stat.size;
    validatePackageSize(name, size);
    const hash = crypto.createHash('sha256');
    const fd = fs.openSync(filename, 'r');
    try {
        const signature = name.endsWith('.dmg') ? Buffer.from('koly') :
            name.endsWith('.exe') ? Buffer.from('MZ') : Buffer.from([0x7f, 0x45, 0x4c, 0x46]);
        const header = Buffer.alloc(signature.length);
        fs.readSync(fd, header, 0, header.length, name.endsWith('.dmg') ? size - 512 : 0);
        if (!header.equals(signature)) throw new Error(`Unexpected artifact format: ${name}`);
        const buffer = Buffer.allocUnsafe(Math.min(size, 1024 * 1024));
        for (let offset = 0; offset < size;) {
            const count = fs.readSync(fd, buffer, 0, Math.min(buffer.length, size - offset), offset);
            if (!count) throw new Error(`Truncated artifact: ${name}`);
            hash.update(buffer.subarray(0, count));
            offset += count;
        }
    } finally {
        fs.closeSync(fd);
    }
    const digest = `sha256:${hash.digest('hex')}`;
    return {name, size, digest, get data() {
        const current = fs.lstatSync(filename);
        if (!current.isFile() || current.size !== size) throw new Error(`Artifact changed: ${name}`);
        const bytes = fs.readFileSync(filename);
        if (asset(name, bytes).digest !== digest) throw new Error(`Artifact changed: ${name}`);
        return bytes;
    }};
}

function readAssets(directory, version) {
    const files = filesFor(version);
    const notices = noticesFor(version);
    const names = [...Object.values(files), ...Object.values(notices)];
    const entries = fs.readdirSync(directory, {withFileTypes: true});
    if (entries.length !== names.length || entries.some(e => !e.isFile() || !names.includes(e.name))) {
        throw new Error('Expected exactly four Tools packages and four notice files; no Lab or extra entries.');
    }
    const result = Object.values(files).map(name => packageAsset(name, path.join(directory, name)));
    const sections = [`NORYX | Uptime Tools v${version} — complete license texts\n`];
    for (const [platform, name] of Object.entries(notices)) {
        const filename = path.join(directory, name);
        const stat = fs.lstatSync(filename);
        if (!stat.isFile() || stat.size < 64 || stat.size > 16 * 1024 * 1024) throw new Error(`Invalid notices: ${name}`);
        const text = new TextDecoder('utf-8', {fatal: true}).decode(fs.readFileSync(filename));
        if (text.includes('\0') || !text.includes('MIT License')) throw new Error(`Incomplete notices: ${name}`);
        sections.push(`\n========== ${platform} ==========\n${text}`);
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
        const label = asset.name.includes('macos-arm64') ? 'macOS Apple Silicon ARM64 (EXPERIMENTAL)' :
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

module.exports = { validatePackageSize, MAC_NOTICE, renderNotes, readAssets, assertOwnedDraft, createDraft};
