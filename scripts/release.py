#!/usr/bin/env python3
"""Prepare, gate, and publish a stable Math Motif release on a Mac."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import tomllib


ROOT = Path(__file__).resolve().parents[1]
REPOSITORY = 'vocaro/math-motif'
VERSION = r'(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)'
CRATES = {
    'math-motif': 'src/core/Cargo.toml',
    'math-motif-c': 'src/capi/Cargo.toml',
    'math-motif-windows': 'src/bindings/windows/native/Cargo.toml',
}
VERSION_FILES = [*CRATES.values(), 'src/Cargo.lock', 'src/fuzz/Cargo.lock',
                 'src/bindings/android/build.gradle.kts',
                 'src/bindings/android/font-stix/build.gradle.kts',
                 'doc/user-guide.md', 'doc/examples/native/windows-dotnet/Gallery.csproj',
                 'doc/examples/native/README.md', 'CHANGELOG.md']
BINARY_INPUTS = ['src/core', 'src/capi', 'src/Cargo.toml', 'src/Cargo.lock',
                 'scripts/build-rust-core.sh', 'scripts/backend-options.sh', 'scripts/package-release.sh',
                 'Package.swift']
# The names of the hosted workflows whose runs on the landed commit must pass before the release exists. Those that
# the release itself starts cannot be waited for: the versioned artifact build and the registry publishers.
ARTIFACT_WORKFLOW = 'Android and Windows release artifacts'
HOSTED_WORKFLOWS = ['Android', 'Linux', 'Windows', 'WebAssembly', ARTIFACT_WORKFLOW]
# In seconds: how long all of them may take, how long one may take to appear, and the time between looks.
HOSTED_LIMIT = 60 * 60
HOSTED_START_LIMIT = 3 * 60
HOSTED_INTERVAL = 30


def run(*args, capture=False, check=True):
    return subprocess.run(args, cwd=ROOT, text=True, check=check,
                          stdout=subprocess.PIPE if capture else None)


def output(*args):
    return run(*args, capture=True).stdout.strip()


def git(*args):
    return output('git', *args)


def is_clean():
    return not git('status', '--porcelain')


def version_tuple(version):
    if not re.fullmatch(VERSION, version) or version == '0.0.0':
        raise ValueError('Expected a nonzero MAJOR.MINOR.PATCH version')
    return tuple(map(int, version.split('.')))


def current_version(root):
    return tomllib.loads((root / CRATES['math-motif']).read_text())['package']['version']


def release_notes(changelog, version):
    match = re.search(rf'^## {re.escape(version)}(?: — [^\n]*)?\n(.*?)(?=^## |\Z)',
                      changelog, re.M | re.S)
    if not match or not match[1].strip():
        raise ValueError(f'CHANGELOG.md has no release notes for {version}')
    return match[1].strip()


def version_edits(root, previous, version, subjects):
    """Calculate every tracked version update, leaving dependency and historical versions alone."""
    edits = {}

    def replace(path, pattern, count=1):
        text = (root / path).read_text()
        updated, found = re.subn(pattern, lambda match: match[1] + version + match[2], text, flags=re.M)
        if found != count:
            raise ValueError(f'Expected {count} version reference(s) to {previous} in {path}; found {found}')
        edits[path] = updated

    old = re.escape(previous)
    for path in CRATES.values():
        replace(path, rf'^(version = "){old}("$)')
    crate_names = '|'.join(re.escape(name) for name in CRATES)
    replace('src/Cargo.lock', rf'(^name = "(?:{crate_names})"\nversion = "){old}("$)', len(CRATES))
    # The fuzz targets are a workspace of their own, which locks the core that they are built from.
    replace('src/fuzz/Cargo.lock', rf'(^name = "math-motif"\nversion = "){old}("$)')
    for path in ('src/bindings/android/build.gradle.kts', 'src/bindings/android/font-stix/build.gradle.kts'):
        replace(path, rf'(mathMotifVersion"\)\.getOrElse\("){old}("\))')
    replace('doc/user-guide.md', rf'(from: "){old}("\))')
    replace('doc/examples/native/windows-dotnet/Gallery.csproj', rf'(<MathMotifVersion[^>]*>){old}(</MathMotifVersion>)')
    path = 'doc/examples/native/README.md'
    count = len(re.findall(rf'-p:MathMotifVersion={old}(?![\d.])', (root / path).read_text()))
    if not count:
        raise ValueError(f'{path} has no current version examples')
    replace(path, rf'(-p:MathMotifVersion=){old}((?![\d.]))', count)

    changelog = (root / 'CHANGELOG.md').read_text()
    if not re.search(rf'^## {re.escape(version)}(?: — [^\n]*)?\n', changelog, re.M):
        heading = '# Release notes\n'
        if not changelog.startswith(heading):
            raise ValueError('Unexpected CHANGELOG.md heading')
        bullets = '\n'.join(f'- {subject}' for subject in subjects) or '- Update the release version.'
        changelog = heading + f'\n## {version}\n\n{bullets}\n' + changelog[len(heading):]
    release_notes(changelog, version)
    edits['CHANGELOG.md'] = changelog
    return edits


def bump_versions(root, previous, version, subjects):
    for path, text in version_edits(root, previous, version, subjects).items():
        (root / path).write_text(text)


def verify_versions(root, version):
    for path, text in version_edits(root, version, version, []).items():
        if (root / path).read_text() != text:
            raise ValueError(f'{path} does not contain the prepared release metadata')


def verify_archive(commit, version, archive):
    manifest = git('show', f'{commit}:Package.swift')
    url = f'https://github.com/{REPOSITORY}/releases/download/v{version}/CMathMotif.xcframework.zip'
    with archive.open('rb') as stream:
        checksum = hashlib.file_digest(stream, 'sha256').hexdigest()
    if f'url: "{url}"' not in manifest or f'checksum: "{checksum}"' not in manifest:
        raise ValueError(f'Apple archive does not match {commit}:Package.swift')
    return checksum


def switch_to_main():
    run('git', 'switch', 'main')
    run('git', 'fetch', 'origin', 'main')
    run('git', 'merge', '--ff-only', 'origin/main')
    if git('rev-parse', 'HEAD') != git('rev-parse', 'origin/main'):
        raise ValueError('Local main must match origin/main')


def release_branch(version):
    """Give each release preparation or refresh its own branch at the current main tip."""
    branch = f'codex/release-{version}-{git("rev-parse", "--short", "HEAD")}'
    if run('git', 'show-ref', '--verify', '--quiet', f'refs/heads/{branch}', check=False).returncode == 0:
        run('git', 'switch', branch)
    else:
        run('git', 'switch', '-c', branch)
    return branch


def prepare_archive(version, archive):
    prepared = git('rev-parse', 'HEAD')
    record = archive.parent / 'built-from'
    if archive.is_file() and record.is_file():
        try:
            verify_archive(prepared, version, archive)
        except ValueError:
            pass
        else:
            built_from = record.read_text().strip()
            if (re.fullmatch(r'[0-9a-f]{40}', built_from) and
                    run('git', 'diff', '--quiet', built_from, prepared, '--', *BINARY_INPUTS, check=False).returncode == 0):
                print('Reusing the verified release archive.', flush=True)
                return prepared
    # The lower-level script builds from committed inputs and updates Package.swift.
    run('qk', 'admit', '--here', '--', 'scripts/package-release.sh', version)
    archive.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / 'src/target/release/CMathMotif.xcframework.zip', archive)
    run('git', 'add', 'Package.swift')
    if run('git', 'diff', '--cached', '--quiet', check=False).returncode != 0:
        run('git', 'commit', '-m', f'Reference the {version} Swift binary archive')
    prepared = git('rev-parse', 'HEAD')
    verify_archive(prepared, version, archive)
    record.write_text(prepared + '\n')
    return prepared


def land(branch, prepared):
    # A previous invocation may have stopped after Queuekeeper landed its commit.
    replaced = f'refs/queuekeeper/landed/{prepared}'
    result = run('git', 'rev-parse', '--verify', '--quiet', replaced, capture=True, check=False)
    if result.returncode == 0:
        return result.stdout.strip()
    result = json.loads(output('qk', 'land', branch, '--wait', '--json'))
    if result.get('state') == 'landed' and result.get('landedAs'):
        return result['landedAs']
    if result.get('state') == 'already_present':
        return git('rev-parse', prepared)
    raise ValueError(f'Queuekeeper did not land the release: {result.get("state")}')


def hosted_runs(commit):
    """The newest run of each required workflow on this commit, by workflow name. A pull request's run is of its
    merge with the base branch, so it does not count."""
    runs = json.loads(output('gh', 'run', 'list', '--repo', REPOSITORY, '--commit', commit, '--limit', '100',
                             '--json', 'databaseId,workflowName,event,status,conclusion,url'))
    newest = {}
    for hosted in sorted(runs, key=lambda hosted: hosted['databaseId']):
        if hosted['workflowName'] in HOSTED_WORKFLOWS and hosted['event'] in ('push', 'workflow_dispatch'):
            newest[hosted['workflowName']] = hosted
    return newest


def dispatch_artifacts(commit, version):
    """Build the packages of this version from main without publishing them, if main is still at this commit: a
    dispatched workflow takes a branch, not a commit."""
    run('git', 'fetch', 'origin', 'main')
    if git('rev-parse', 'origin/main') != commit:
        raise ValueError(f'{ARTIFACT_WORKFLOW} has no run on {commit}, and main has moved on. '
                         'Switch to main and rerun this command to release its current commit.')
    print(f'Starting {ARTIFACT_WORKFLOW} for {version}.', flush=True)
    run('gh', 'workflow', 'run', 'release-artifacts.yml', '--repo', REPOSITORY, '--ref', 'main',
        '-f', f'version={version}')


def wait_for_hosted_runs(commit, version):
    """Return once every required hosted run on the landed commit has passed; raise if one fails or time runs out."""
    print(f'Waiting for the hosted runs on {commit}: {", ".join(HOSTED_WORKFLOWS)}.', flush=True)
    started = time.monotonic()
    deadline, start_deadline = started + HOSTED_LIMIT, started + HOSTED_START_LIMIT
    dispatched = False
    while True:
        runs = hosted_runs(commit)
        failed = [hosted for hosted in runs.values() if hosted['status'] == 'completed' and hosted['conclusion'] != 'success']
        if failed:
            raise ValueError(f'Nothing was published: hosted runs on {commit} did not pass.\n' + '\n'.join(
                f'  {hosted["workflowName"]}: {hosted["conclusion"]}, {hosted["url"]}' for hosted in failed) +
                '\nRerun a run that was canceled or failed by chance, or land a fix on main; '
                'then rerun this command.')
        missing = [name for name in HOSTED_WORKFLOWS if name not in runs]
        unfinished = [name for name in HOSTED_WORKFLOWS if name in runs and runs[name]['status'] != 'completed']
        if not missing and not unfinished:
            print('The hosted runs passed.', flush=True)
            return
        now = time.monotonic()
        if now >= deadline:
            raise ValueError(f'Nothing was published: after {HOSTED_LIMIT // 60} minutes these hosted runs on {commit} '
                             f'had not finished: {", ".join(missing + unfinished)}. Rerun this command to wait again.')
        if missing and now >= start_deadline:
            # A push starts the artifact workflow only if it changes one of the workflow's paths.
            if missing != [ARTIFACT_WORKFLOW] or dispatched:
                raise ValueError(f'Nothing was published: no hosted run started on {commit} for {", ".join(missing)}.')
            dispatch_artifacts(commit, version)
            dispatched, start_deadline = True, now + HOSTED_START_LIMIT
        time.sleep(HOSTED_INTERVAL)


def check_api(previous, version):
    """Check the source compatibility of a proposed patch or minor release."""
    if version_tuple(version)[0] > version_tuple(previous)[0]:
        return
    baseline = f'v{previous}'
    # Both commands need the release checkout and its tags. Swift uses the core just built for the archive.
    # The checker makes a fresh dependency graph. Prefer crates that still build with the pinned Rust.
    run('qk', 'admit', '--here', '--', 'env', 'CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback',
        'cargo', 'semver-checks', '--manifest-path', 'src/core/Cargo.toml', '--default-features',
        '--baseline-rev', baseline)
    run('qk', 'admit', '--here', '--', 'swift', 'package', '--scratch-path', '.build/release-api',
        'diagnose-api-breaking-changes', baseline, '--targets', 'MathMotif')


def publish(version):
    requested = version_tuple(version)
    if not is_clean():
        raise ValueError('Start from a clean checkout of main or the release branch')
    branch = git('branch', '--show-current')
    if branch != 'main' and not branch.startswith(f'codex/release-{version}-'):
        raise ValueError('Start from main or the branch created for this version')
    run('git', 'fetch', 'origin', 'main', '--tags')
    tag = f'v{version}'
    latest = json.loads(output('gh', 'release', 'view', '--repo', REPOSITORY, '--json', 'tagName,url'))
    previous = latest['tagName'].removeprefix('v')
    if requested == version_tuple(previous):
        print(f'{tag} is already published: {latest["url"]}')
        switch_to_main()
        return
    if requested < version_tuple(previous):
        raise ValueError(f'{version} must be newer than the published {previous}')
    if git('tag', '--list', tag):
        raise ValueError(f'{tag} already exists. Inspect the corresponding GitHub release before retrying.')

    archive = ROOT / 'src/target/release' / tag / 'CMathMotif.xcframework.zip'
    if branch == 'main':
        switch_to_main()
        branch = release_branch(version)
    while True:
        source_version = current_version(ROOT)
        if source_version == previous:
            subjects = git('log', '--no-merges', '--format=%s', f'{latest["tagName"]}..HEAD').splitlines()
            bump_versions(ROOT, previous, version, subjects)
            run('python3', 'tools/rust/crate_licenses.py')
            shutil.copyfile(ROOT / 'doc/licenses/RUST-CRATES.txt', ROOT / 'src/core/licenses/RUST-CRATES.txt')
            run('python3', '-m', 'unittest', 'scripts.tests.test_rust_crate_licenses')
            run('git', 'add', *VERSION_FILES, 'doc/licenses/RUST-CRATES.txt', 'src/core/licenses/RUST-CRATES.txt')
            run('git', 'commit', '-m', f'Prepare Math Motif {version} release')
        elif source_version != version:
            raise ValueError(f'Checkout version {source_version} does not match {previous} or {version}')
        verify_versions(ROOT, version)

        prepared = prepare_archive(version, archive)
        check_api(previous, version)
        # It fails for a fault that it finds, and when it could not measure.
        run('qk', 'run', 'fuzz')
        landed = land(branch, prepared)
        run('git', 'fetch', 'origin', 'main')
        run('git', 'merge-base', '--is-ancestor', landed, 'origin/main')
        if run('git', 'diff', '--quiet', prepared, landed, '--', *BINARY_INPUTS, 'src/bindings/apple/Sources',
               check=False).returncode == 0:
            break
        # Another change landed ahead of the release. Refresh the archive and repeat the checks at the new main.
        print('The core or Swift package changed during landing; checking the new revision.', flush=True)
        switch_to_main()
        branch = release_branch(version)

    checksum = verify_archive(landed, version, archive)
    wait_for_hosted_runs(landed, version)
    notes = release_notes(git('show', f'{landed}:CHANGELOG.md'), version)
    notes_file = archive.parent / 'release-notes.md'
    notes_file.write_text(notes + f'\n\n**Full changelog:** https://github.com/{REPOSITORY}/compare/{latest["tagName"]}...{tag}\n')
    run('gh', 'release', 'create', tag, str(archive), '--repo', REPOSITORY, '--target', landed,
        '--title', f'Math Motif {version}', '--notes-file', str(notes_file), '--latest')
    run('git', 'fetch', 'origin', 'tag', tag)
    if git('rev-parse', f'{tag}^{{commit}}') != landed:
        raise ValueError('The published tag differs from the validated landed commit')
    release = json.loads(output('gh', 'release', 'view', tag, '--repo', REPOSITORY,
                                '--json', 'tagName,isDraft,isPrerelease,assets,url'))
    if (release['tagName'] != tag or release['isDraft'] or release['isPrerelease'] or
            not any(asset['name'] == archive.name and asset['state'] == 'uploaded' and
                    asset['digest'] == f'sha256:{checksum}' for asset in release['assets'])):
        raise ValueError('GitHub did not confirm the stable release and Apple archive digest')
    print(f'Published {release["url"]}')
    switch_to_main()
    print('The release artifact and registry publication workflows will run automatically.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('version', help='Stable release version (MAJOR.MINOR.PATCH)')
    args = parser.parse_args()
    try:
        publish(args.version)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f'Release stopped: {error}', file=sys.stderr)
        raise SystemExit(1)


if __name__ == '__main__':
    main()
