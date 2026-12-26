"""Check release trigger and attachment contracts without contacting GitHub."""
import json
import os
import re
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SCRIPTS = ROOT / 'scripts'


def block(source, declaration):
    """Return the indented body of a declaration in our block-style workflows."""
    match = re.search(r'^([ ]*)' + re.escape(declaration) + r'[ ]*$', source, re.M)
    if match is None:
        raise AssertionError(f'Missing workflow declaration: {declaration}')
    indent = len(match[1])
    lines = []
    for line in source[match.end():].splitlines():
        if line.strip() and len(line) - len(line.lstrip(' ')) <= indent:
            break
        lines.append(line)
    return textwrap.dedent('\n'.join(lines)).strip()


class ReleaseWorkflowTests(unittest.TestCase):
    def setUp(self):
        self.release = (WORKFLOWS / 'release-artifacts.yml').read_text()

    def test_push_workflows_only_run_on_branches(self):
        for path in sorted([*WORKFLOWS.glob('*.yml'), *WORKFLOWS.glob('*.yaml')]):
            with self.subTest(workflow=path.name):
                events = block(path.read_text(), 'on:')
                if not re.search(r'^push:', events, re.M):
                    continue
                push = block(events, 'push:')
                # GitHub ignores path filters for tag pushes. A branch filter, without
                # a tag filter, excludes tag pushes while preserving the source filters.
                self.assertRegex(push, r'(?m)^branches: \S+')
                self.assertNotRegex(push, r'(?m)^tags(?:-ignore)?:')

    def test_workflows_that_check_main_can_be_run_by_hand(self):
        found = set()
        for path in WORKFLOWS.glob('*.yml'):
            events = block(path.read_text(), 'on:')
            if re.search(r'^push:', events, re.M) and 'branches: [main]' in block(events, 'push:'):
                found.add(path.stem)
                with self.subTest(workflow=path.name):
                    self.assertRegex(events, r'(?m)^workflow_dispatch:')
        self.assertEqual(found, {'android', 'linux', 'webassembly', 'windows'})

    def test_linux_and_webassembly_build_the_latex_parser(self):
        for name, count in (('linux', 1), ('webassembly', 3)):
            selections = re.findall(r'--no-default-features --features (\S+)', (WORKFLOWS / f'{name}.yml').read_text())
            with self.subTest(workflow=name):
                self.assertEqual(len(selections), count)
                for selection in selections:
                    self.assertIn('latex', selection.split(','))

    def test_source_filtered_workflows_keep_branch_and_path_filters(self):
        workflows = ('bidi-backends', 'combined-backends', 'encoding-backends',
                     'grapheme-backends', 'ink-backends', 'platform-baseline',
                     'release-artifacts', 'xml-backends')
        for name in workflows:
            with self.subTest(workflow=name):
                source = (WORKFLOWS / f'{name}.yml').read_text()
                push = block(block(source, 'on:'), 'push:')
                self.assertIn("branches: ['**']", push)
                self.assertTrue(block(push, 'paths:'))

    def test_the_emulator_setup_is_written_once(self):
        action = (ROOT / '.github/actions/android-emulator/action.yml').read_text()
        self.assertEqual(action.count('uses: reactivecircus/android-emulator-runner@'), 1)
        self.assertIn('sudo udevadm trigger --name-match=kvm', action)
        users = []
        for path in sorted(WORKFLOWS.glob('*.yml')):
            source = path.read_text()
            uses = list(re.finditer(r'^( +)uses: \./\.github/actions/android-emulator\n', source, re.M))
            users += [path.stem] * len(uses)
            with self.subTest(workflow=path.name):
                self.assertNotIn('android-emulator-runner', source)
                self.assertNotIn('kvm', source)
                for use in uses:
                    # The action is in the checkout. The runner does not refuse a use that leaves an input out.
                    self.assertIn('uses: actions/checkout@', source[:use.start()].rpartition('    steps:\n')[2])
                    step = source[use.end():].split(f'\n{use[1][:-2]}- ')[0]
                    self.assertIn(f'{use[1]}  api-level: ', step)
                    self.assertIn(f'{use[1]}  script: ', step)
                # A push that changes the action starts what a push that changes the workflow's own steps starts.
                events = block(source, 'on:')
                paths = block(events, 'paths:') if re.search(r'^ +paths:', events, re.M) else ''
                if paths and (uses or "'.github/workflows/grapheme-backends.yml'" in paths):
                    self.assertIn("- '.github/actions/android-emulator/**'", paths.splitlines())
        self.assertEqual(users, ['android', 'encoding-backends', 'grapheme-backends', 'maven-central',
                                 'platform-baseline', 'release-artifacts'])

    def test_the_artifact_workflow_assembles_each_package_with_its_script(self):
        jobs = block(self.release, 'jobs:')
        version = 'VERSION: ${{ needs.version.outputs.version }}'
        calls = {'android': ('package-android.sh', [version, 'scripts/package-android.sh "$VERSION"']),
                 'windows': ('package-windows-sdk.sh', [
                     'run: scripts/package-windows-sdk.sh "${{ matrix.target }}" "${{ matrix.rid }}"'
                     ' "${{ needs.version.outputs.version }}"']),
                 'nuget': ('package-nuget.sh', [version, 'run: scripts/package-nuget.sh "$VERSION" "$PWD/runtimes"'])}
        paths = block(block(block(self.release, 'on:'), 'push:'), 'paths:').splitlines()
        for job, (script, lines) in calls.items():
            with self.subTest(job=job):
                steps = [line.strip() for line in block(jobs, f'{job}:').splitlines()]
                for line in lines:
                    self.assertIn(line, steps)
                self.assertIn(f"- 'scripts/{script}'", paths)
        # The runner starts a script by its path.
        for script in ('package-android.sh', 'package-windows-sdk.sh', 'package-nuget.sh'):
            with self.subTest(script=script):
                self.assertTrue(os.access(SCRIPTS / script, os.X_OK))

    def test_push_and_versioned_runs_have_separate_concurrency_groups(self):
        concurrency = block(self.release, 'concurrency:')
        self.assertIn('group: ${{ github.workflow }}-${{ github.event_name }}-${{ github.ref }}',
                      concurrency.splitlines())
        self.assertIn('cancel-in-progress: false', concurrency.splitlines())

    def test_release_and_manual_dispatch_remain_versioned(self):
        events = block(self.release, 'on:')
        self.assertEqual(block(events, 'release:'), 'types: [published]')
        version_input = block(block(block(events, 'workflow_dispatch:'), 'inputs:'), 'version:')
        self.assertIn('required: true', version_input)
        self.assertIn('type: string', version_input)
        job = block(block(self.release, 'jobs:'), 'version:')
        self.assertIn("REQUESTED_VERSION: ${{ inputs.version || github.event.release.tag_name || '0.0.0' }}", job)
        script = block(job, 'run: |')
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / 'github-output'
            for requested, expected in [('v2.3.4', '2.3.4'), ('2.3.4', '2.3.4'), ('0.0.0', '0.0.0')]:
                with self.subTest(version=requested):
                    output.write_text('')
                    env = dict(os.environ, REQUESTED_VERSION=requested, GITHUB_OUTPUT=str(output))
                    subprocess.run(['bash', '-e', '-c', script], env=env, check=True, capture_output=True)
                    self.assertEqual(output.read_text(), f'version={expected}\n')
            output.write_text('')
            env = dict(os.environ, REQUESTED_VERSION='latest', GITHUB_OUTPUT=str(output))
            bad = subprocess.run(['bash', '-e', '-c', script], env=env, capture_output=True)
            self.assertNotEqual(bad.returncode, 0)
            self.assertEqual(output.read_text(), '')

    def test_release_preserves_existing_assets_and_uploads_only_missing_ones(self):
        publish = block(self.release, 'publish:')
        self.assertIn("if: github.event_name == 'release'", publish)
        self.assertIn('needs: [android, windows, nuget, nuget-consume]', publish)
        self.assertIn('contents: write', publish)
        script = block(publish, 'run: |')
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            assets = directory / 'assets'
            assets.mkdir()
            names = ('math-motif-android.zip', 'math-motif-win-x64.zip',
                     'math-motif-win-arm64.zip', 'MathMotif.2.3.4.nupkg')
            for name in names:
                (assets / name).touch()
            gh = directory / 'gh'
            gh.write_text('''#!/bin/bash
case "$1 $2" in
  'release view')
    [[ "$3" == "v2.3.4" && "$4" == "--repo" && "$5" == "test/math-motif" ]] || exit 1
    [[ "${FAIL_VIEW:-false}" != true ]] || exit 1
    printf '%s\\n' "$EXISTING" ;;
  'release upload') printf '%s\\n' "$*" >> "$UPLOAD_LOG" ;;
  *) exit 1 ;;
esac
''')
            gh.chmod(0o755)
            log = directory / 'uploads'
            env = dict(os.environ, PATH=f'{directory}:{os.environ["PATH"]}',
                       GITHUB_REPOSITORY='test/math-motif', TAG='v2.3.4', UPLOAD_LOG=str(log),
                       EXISTING='\n'.join(names[:2]))
            subprocess.run(['bash', '-e', '-c', script], cwd=directory, env=env, check=True, capture_output=True)
            self.assertEqual(log.read_text().splitlines(), [
                f'release upload v2.3.4 assets/{name} --repo test/math-motif' for name in names[2:]
            ])
            log.write_text('')
            env['EXISTING'] = '\n'.join(names)
            subprocess.run(['bash', '-e', '-c', script], cwd=directory, env=env, check=True, capture_output=True)
            self.assertEqual(log.read_text(), '')
            env['FAIL_VIEW'] = 'true'
            failed = subprocess.run(['bash', '-e', '-c', script], cwd=directory, env=env, capture_output=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertEqual(log.read_text(), '')

    def test_registry_dispatch_requires_a_successful_stable_release(self):
        source = (WORKFLOWS / 'publish-registries.yml').read_text()
        events = block(source, 'on:')
        self.assertIn('workflows: [Android and Windows release artifacts]', events)
        self.assertIn('types: [completed]', events)
        job = block(source, 'dispatch:')
        for requirement in ("github.event.workflow_run.event == 'release'",
                            "github.event.workflow_run.conclusion == 'success'",
                            'github.event.workflow_run.head_repository.full_name == github.repository'):
            self.assertIn(requirement, job)
        script = block(job, 'run: |')
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            gh = directory / 'gh'
            gh.write_text('''#!/bin/bash
case "$1 $2" in
  'api repos/test/math-motif/releases/tags/v2.3.4') printf '%s\\n' "$RELEASE" ;;
  'api repos/test/math-motif/commits/v2.3.4') printf '%s\\n' "$TAG_SHA" ;;
  'api repos/test/math-motif/compare/expected...main') printf '{"status":"ahead"}\\n' ;;
  'run list') printf '%s\\n' "$RUNS" ;;
  'workflow run') printf '%s\\n' "$*" >> "$DISPATCH_LOG" ;;
  *) exit 1 ;;
esac
''')
            gh.chmod(0o755)
            log = directory / 'dispatches'
            assets = ['CMathMotif.xcframework.zip', 'math-motif-android.zip',
                      'math-motif-win-x64.zip', 'math-motif-win-arm64.zip', 'MathMotif.2.3.4.nupkg']
            release = dict(tag_name='v2.3.4', draft=False, prerelease=False, published_at='today',
                           assets=[dict(name=name, state='uploaded') for name in assets])
            env = dict(os.environ, PATH=f'{directory}:{os.environ["PATH"]}', TAG='v2.3.4',
                       SHA='expected', RUN_ID='123', TAG_SHA='expected', GITHUB_REPOSITORY='test/math-motif',
                       RELEASE=json.dumps(release), RUNS='[]', DISPATCH_LOG=str(log))
            def run(**updates):
                log.write_text('')
                return subprocess.run(['bash', '-e', '-o', 'pipefail', '-c', script], cwd=directory,
                                      env=dict(env, **updates), capture_output=True)

            self.assertEqual(run().returncode, 0)
            self.assertEqual(log.read_text().splitlines(), [
                'workflow run maven-central.yml --repo test/math-motif --ref main -f tag=v2.3.4 -f run_id=123',
                'workflow run nuget-publish.yml --repo test/math-motif --ref main -f version=2.3.4',
                'workflow run crates-publish.yml --repo test/math-motif --ref main -f version=2.3.4',
            ])
            self.assertEqual(run(RUNS=json.dumps([{'displayTitle': 'Maven Central v2.3.4'},
                                                 {'displayTitle': 'NuGet 2.3.4'},
                                                 {'displayTitle': 'crates.io 2.3.4'}])).returncode, 0)
            self.assertEqual(log.read_text(), '')
            for updates, success in [({'TAG': 'v2.3.4-rc.1'}, True),
                                     ({'TAG_SHA': 'other'}, False),
                                     ({'RELEASE': json.dumps(dict(release, prerelease=True))}, True),
                                     ({'RELEASE': json.dumps(dict(release, assets=[]))}, False)]:
                with self.subTest(updates=updates):
                    self.assertEqual(run(**updates).returncode == 0, success)
                    self.assertEqual(log.read_text(), '')

    def test_publishers_remain_versioned_and_main_only(self):
        for filename, title, environment in [('maven-central.yml', 'Maven Central ${{ inputs.tag }}', 'maven-central'),
                                             ('nuget-publish.yml', 'NuGet ${{ inputs.version }}', 'nuget-release'),
                                             ('crates-publish.yml', 'crates.io ${{ inputs.version }}', 'crates-release')]:
            with self.subTest(workflow=filename):
                source = (WORKFLOWS / filename).read_text()
                self.assertIn(f'run-name: {title}', source)
                self.assertIn("github.ref == 'refs/heads/main' && github.repository == 'vocaro/math-motif'", source)
                self.assertIn(f'environment: {environment}', source)
                self.assertIn('workflow_dispatch:', block(source, 'on:'))
                self.assertNotIn('workflow_run:', block(source, 'on:'))
        maven = (WORKFLOWS / 'maven-central.yml').read_text()
        self.assertIn('publishingType=AUTOMATIC', maven)
        self.assertIn('PUBLISHED) break', maven)
        self.assertIn('FAILED) jq', maven)
        self.assertIn('cmp "repository/$file" public-artifact', maven)
        crates = (WORKFLOWS / 'crates-publish.yml').read_text()
        self.assertIn('id-token: write', crates)
        self.assertIn('rust-lang/crates-io-auth-action@v1', crates)
        self.assertIn('git checkout --detach "$tag^{commit}"', crates)
        self.assertIn('cargo publish --manifest-path src/core/Cargo.toml --dry-run --locked', crates)


if __name__ == '__main__':
    unittest.main()
