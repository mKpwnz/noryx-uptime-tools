const fs = require('node:fs');

function versionFromCargo(text) {
    if (text.length > 65536) throw new Error('Cargo manifest exceeds release metadata limit.');
    const section = text.match(/\[workspace\.package\]\r?\n([\s\S]*?)(?=\r?\n\[|$)/);
    const version = section?.[1].match(/^version\s*=\s*"(\d+\.\d+\.\d+)"\s*$/m)?.[1];
    if (!version) throw new Error('Expected a stable workspace version.');
    return version;
}

function releasePullRequest(pulls, sha) {
    const matches = pulls.filter(pr => pr.merged_at && pr.merge_commit_sha === sha &&
        pr.base.ref === 'release' && pr.head.ref === 'main' &&
        pr.head.repo?.full_name && pr.head.repo.full_name === pr.base.repo?.full_name);
    if (pulls.length >= 100 || matches.length !== 1) {
        throw new Error('Release requires exactly one merged main → release PR for this commit.');
    }
    if (!matches[0].body?.trim()) throw new Error('Add the release description to the main → release PR.');
    return matches[0];
}

async function checkTag(github, repo, tag, sha) {
    let ref;
    try {
        ref = (await github.rest.git.getRef({...repo, ref: `tags/${tag}`})).data;
    } catch (error) {
        if (error.status === 404) return false;
        throw error;
    }
    let object = ref.object;
    if (object.type === 'tag') object = (await github.rest.git.getTag({...repo, tag_sha: object.sha})).data.object;
    if (object.type !== 'commit' || object.sha !== sha) {
        throw new Error(`${tag} already points to another commit. Published tags are never moved; retire an obsolete unpublished candidate explicitly or bump the version.`);
    }
    return true;
}

async function ensureTag(github, repo, tag, sha) {
    if (await checkTag(github, repo, tag, sha)) return;
    try {
        await github.rest.git.createRef({...repo, ref: `refs/tags/${tag}`, sha});
    } catch (error) {
        if (error.status !== 422) throw error;
        if (!(await checkTag(github, repo, tag, sha))) throw error;
    }
    if (!(await checkTag(github, repo, tag, sha))) throw new Error('Version tag was not persisted.');
}

async function prepare({github, context, core}) {
    const version = versionFromCargo(fs.readFileSync('Cargo.toml', 'utf8'));
    const tag = `v${version}`;
    core.setOutput('version', version);
    core.setOutput('tag', tag);
    const devBuild = context.payload.inputs?.dev_arm64 === true || context.payload.inputs?.dev_arm64 === 'true';
    const fullRelease = !devBuild && context.ref === 'refs/heads/release' &&
        (context.eventName === 'push' || context.payload.inputs?.platform === 'all');
    if (!fullRelease) return;
    const pulls = (await github.rest.repos.listPullRequestsAssociatedWithCommit({
        ...context.repo, commit_sha: context.sha, per_page: 100,
    })).data;
    const pr = releasePullRequest(pulls, context.sha);
    await checkTag(github, context.repo, tag, context.sha);
    core.setOutput('release_pr', String(pr.number));
    await core.summary.addHeading(`Build ${tag}`).addRaw(
        `Release description: #${pr.number}. Draft creation waits for all four platform packages.\n`,
    ).write();
}

module.exports = {versionFromCargo, releasePullRequest, checkTag, ensureTag, prepare};
