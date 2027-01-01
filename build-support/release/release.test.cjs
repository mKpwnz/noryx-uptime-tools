const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const {versionFromCargo, releasePullRequest, checkTag, ensureTag} = require('./metadata.cjs');
const {MAC_NOTICE, renderNotes, readAssets, createDraft} = require('./draft.cjs');
const version = versionFromCargo(fs.readFileSync('Cargo.toml', 'utf8'));
const tag = `v${version}`;
const {LEGACY, filesFor, noticesFor, licensesFile} = require('./files.cjs');
const FILES = filesFor(version);
const sha = '1234567890123456789012345678901234567890';
const context = {ref: 'refs/heads/release', sha, repo: {owner: 'example', repo: 'tools'}};
const pr = {number: 7, merged_at: '2026-12-05T00:00:00Z', merge_commit_sha: sha,
    base: {ref: 'release', repo: {full_name: 'example/tools'}},
    head: {ref: 'main', repo: {full_name: 'example/tools'}}, body: '# Version {{version}}\n[Mac]({{macos_arm64_url}})'};

function assets(t) {
    const target = path.resolve('target');
    fs.mkdirSync(target, {recursive: true});
    const directory = fs.mkdtempSync(path.join(target, 'release-workflow-test-'));
    t.after(() => {
        assert.equal(path.dirname(directory), target);
        assert.ok(path.basename(directory).startsWith('release-workflow-test-'));
        fs.rmSync(directory, {recursive: true});
    });
    for (const name of Object.values(FILES)) {
        const bytes = Buffer.alloc(1024);
        if (name.endsWith('.dmg')) bytes.write('koly', 512);
        else if (name.endsWith('.exe')) bytes.write('MZ');
        else Buffer.from([0x7f, 0x45, 0x4c, 0x46]).copy(bytes);
        fs.writeFileSync(path.join(directory, name), bytes);
    }
    for (const name of Object.values(noticesFor(version))) {
        fs.writeFileSync(path.join(directory, name), `MIT License\nFull synthetic license text for ${name}\n`);
    }
    return directory;
}

function api(initial = null, pull = pr) {
    let release = initial ? {tag_name: tag, ...initial} : null;
    const uploaded = [];
    const writes = [];
    let tagRef = null;
    const github = {rest: {
        git: {
            getRef: async () => {
                if (!tagRef) throw Object.assign(new Error('Missing tag'), {status: 404});
                return {data: tagRef};
            },
            createRef: async args => {
                writes.push(args);
                tagRef = {ref: args.ref, object: {type: 'commit', sha: args.sha}};
                return {data: tagRef};
            },
        },
        pulls: {get: async () => ({data: pull})},
        repos: {
            listReleases: async () => ({data: release ? [release] : []}),
            createRelease: async args => {
                writes.push(args);
                release = {...args, id: 8, html_url: 'https://example.test/draft'};
                return {data: release};
            },
            getRelease: async () => ({data: release}),
            listReleaseAssets: async () => ({data: uploaded}),
            uploadReleaseAsset: async args => {
                writes.push(args);
                const asset = {name: args.name, state: 'uploaded', digest:
                    `sha256:${crypto.createHash('sha256').update(args.data).digest('hex')}`};
                uploaded.push(asset);
                return {data: asset};
            },
            updateRelease: async args => {
                writes.push(args);
                release = {...release, ...args};
                return {data: release};
            },
        },
    }};
    const summary = {addHeading() { return this; }, addLink() { return this; }, async write() {}};
    return {github, core: {summary}, writes, uploaded, current: () => release};
}

test('workspace version parsing handles LF/CRLF and rejects prerelease or missing versions', () => {
    for (const newline of ['\n', '\r\n']) {
        assert.equal(versionFromCargo(`[workspace.package]${newline}version = "0.1.3"${newline}[profile.release]${newline}`), '0.1.3');
    }
    assert.throws(() => versionFromCargo('[workspace.package]\nversion = "0.1.3-rc1"'));
    assert.throws(() => versionFromCargo('[package]\nversion = "0.1.3"'));
});

test('only the exact merged main-to-release PR provides release notes', () => {
    assert.equal(releasePullRequest([pr], sha).number, 7);
    for (const invalid of [{...pr, merged_at: null}, {...pr, head: {ref: 'feature'}},
        {...pr, merge_commit_sha: 'other'}, {...pr, body: '  '}]) {
        assert.throws(() => releasePullRequest([invalid], sha));
    }
    assert.throws(() => releasePullRequest([pr, pr], sha));
});

test('release notes replace only known placeholders without executing PR text', () => {
    const literal = '$(touch SHOULD_NOT_EXIST) `code` <b>HTML</b>';
    const notes = renderNotes(`${pr.body}\n${literal}\nnoryx-uptime-tools-macos-x64.zip`, '0.1.3', context.repo);
    assert.ok(notes.includes('/releases/download/v0.1.3/noryx-uptime-tools-v0.1.3-macos-arm64.dmg'));
    assert.ok(notes.includes(literal));
    assert.ok(notes.includes('noryx-uptime-tools-v0.1.3-macos-x64.dmg'));
    assert.ok(notes.includes(MAC_NOTICE));
    assert.throws(() => renderNotes('{{unknown}}', '0.1.3', context.repo));
});

test('published tag identities are immutable, including annotated tags', async () => {
    const github = {rest: {git: {
        getRef: async () => ({data: {object: {type: 'tag', sha: 'tag-object'}}}),
        getTag: async () => ({data: {object: {type: 'commit', sha: 'other'}}}),
    }}};
    await assert.rejects(checkTag(github, context.repo, 'v0.1.3', sha), /never moved/);
});

test('asset reader rejects missing packages, Lab extras and mislabeled DMGs', t => {
    const directory = assets(t);
    assert.equal(readAssets(directory, version).length, 7);
    fs.writeFileSync(path.join(directory, 'component-lab.exe'), Buffer.alloc(1024));
    assert.throws(() => readAssets(directory, version), /exactly/);
    fs.unlinkSync(path.join(directory, 'component-lab.exe'));
    fs.writeFileSync(path.join(directory, FILES.macos_x64), Buffer.alloc(1024));
    assert.throws(() => readAssets(directory, version), /format/);
    fs.unlinkSync(path.join(directory, FILES.macos_x64));
    assert.throws(() => readAssets(directory, version), /exactly/);
});

test('complete candidate creates a draft, uploads versioned packages, legacy aliases and complete notices and never publishes', async t => {
    const directory = assets(t);
    const mock = api();
    await createDraft({...mock, context, prNumber: 7, directory});
    assert.equal(mock.uploaded.length, 7);
    assert.equal(mock.current().draft, true);
    assert.equal(mock.current().target_commitish, sha);
    assert.ok(mock.current().body.includes(`noryx-release-ready:${sha}`));
    assert.ok(mock.writes.every(write => write.draft !== false));
    const count = mock.writes.length;
    mock.current().body += '\nHuman revision after generation';
    await createDraft({...mock, context, prNumber: 7, directory});
    assert.equal(mock.writes.length, count);
    assert.ok(mock.current().body.includes('Human revision'));
});

test('published, manual and other-source drafts receive no mutations', async t => {
    const directory = assets(t);
    for (const release of [
        {draft: false},
        {draft: true, target_commitish: sha, body: 'Manually created'},
        {draft: true, target_commitish: 'other', body: `<!-- noryx-release-source:${sha} -->`},
    ]) {
        const mock = api(release);
        await assert.rejects(createDraft({...mock, context, prNumber: 7, directory}));
        assert.equal(mock.writes.length, 0);
    }
});

test('missing packages and non-release branches never create a draft', async t => {
    const directory = assets(t);
    fs.unlinkSync(path.join(directory, FILES.windows));
    const mock = api();
    await assert.rejects(createDraft({...mock, context, prNumber: 7, directory}));
    await assert.rejects(createDraft({...mock, context: {...context, ref: 'refs/heads/build-test'}, prNumber: 7, directory}));
    assert.equal(mock.writes.length, 0);
});


test('canonical version tag is created once at the built commit before draft creation', async t => {
    const mock = api();
    await createDraft({...mock, context, prNumber: 7, directory: assets(t)});
    assert.deepEqual(mock.writes[0], {...context.repo, ref: `refs/tags/${tag}`, sha});
    assert.equal(mock.current().tag_name, tag);
    assert.equal(mock.writes.filter(write => write.ref).length, 1);
    const metadataWrites = mock.writes.filter(write => write.draft === true);
    assert.ok(metadataWrites.every(write => write.tag_name === tag));
});

test('concurrent tag creation is accepted only at the identical built commit', async () => {
    for (const same of [true, false]) {
        let reads = 0;
        const github = {rest: {git: {
            getRef: async () => {
                if (reads++ === 0) throw Object.assign(new Error('Missing'), {status: 404});
                return {data: {object: {type: 'commit', sha: same ? sha : 'other'}}};
            },
            createRef: async () => { throw Object.assign(new Error('Already exists'), {status: 422}); },
        }}};
        if (same) await ensureTag(github, context.repo, 'v0.1.3', sha);
        else await assert.rejects(ensureTag(github, context.repo, 'v0.1.3', sha), /never moved/);
    }
});

test('a generated untagged draft is rejected before upload or readiness', async t => {
    const mock = api();
    const create = mock.github.rest.repos.createRelease;
    mock.github.rest.repos.createRelease = async args => {
        await create(args);
        mock.current().tag_name = 'untagged-regression';
        return {data: mock.current()};
    };
    await assert.rejects(createDraft({...mock, context, prNumber: 7, directory: assets(t)}), /version tag/);
    assert.equal(mock.uploaded.length, 0);
    assert.ok(!mock.current().body.includes('noryx-release-ready'));
});


test('legacy aliases have identical bytes and the versioned license asset contains every platform', t => {
    const directory = assets(t);
    const result = readAssets(directory, version);
    for (const [platform, name] of Object.entries(LEGACY)) {
        const alias = result.find(a => a.name === name);
        const canonical = result.find(a => a.name === FILES[platform]);
        assert.equal(alias.digest, canonical.digest);
        assert.deepEqual(alias.data, canonical.data);
    }
    const text = result.find(a => a.name === licensesFile(version)).data.toString();
    for (const name of Object.values(noticesFor(version))) assert.ok(text.includes(name));
    fs.writeFileSync(path.join(directory, noticesFor(version).linux), Buffer.from([0xff, 0xfe, 0x00, ...Buffer.alloc(64)]));
    assert.throws(() => readAssets(directory, version));
});


test('large current packages keep their download but never expose an unsafe legacy alias', t => {
    const directory = assets(t);
    fs.truncateSync(path.join(directory, FILES.windows), 32 * 1024 * 1024 + 1);
    fs.truncateSync(path.join(directory, FILES.linux), 32 * 1024 * 1024);
    const names = readAssets(directory, version).map(a => a.name);
    assert.deepEqual(names.sort(), [...Object.values(FILES), LEGACY.linux, licensesFile(version)].sort());
});

test('packages outside the current updater limit fail before drafting or uploading', async t => {
    const directory = assets(t);
    fs.truncateSync(path.join(directory, FILES.windows), 128 * 1024 * 1024 + 1);
    const mock = api();
    await assert.rejects(createDraft({...mock, context, prNumber: 7, directory}), /128 MiB/);
    assert.equal(mock.writes.length, 0);
});

test('manual DEV build never prepares release tags or draft metadata', async () => {
    const {prepare} = require('./metadata.cjs');
    for (const dev of [true, 'true']) {
        const outputs = {};
        await prepare({github: {}, context: {...context, eventName: 'workflow_dispatch', payload: {inputs: {platform: 'all', dev_arm64: dev}}}, core: {setOutput: (key, value) => { outputs[key] = value; }}});
        assert.equal(outputs.version, version);
        assert.equal(outputs.tag, tag);
        assert.equal(outputs.release_pr, undefined);
    }
});
