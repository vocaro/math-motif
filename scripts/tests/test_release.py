"""Exercise release preparation and publication without GitHub, Queuekeeper, or a Rust build."""

import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from scripts import release


class ReleaseTests(unittest.TestCase):
    def test_version_and_changelog(self):
        for invalid in ('0.0.0', '1.02.3', 'v1.2.3', '1.2.3-rc.1', '1.2'):
            with self.subTest(invalid=invalid):
                with self.assertRaises(ValueError):
                    release.version_tuple(invalid)
        self.assertEqual(release.version_tuple('1.2.3'), (1, 2, 3))
        self.assertEqual(release.release_notes('# Release notes\n\n## 1.2.3\n\n- Fixed.\n\n## 1.2.2\n- Earlier.\n', '1.2.3'), '- Fixed.')

    def test_a_major_release_allows_breaking_changes(self):
        with patch.object(release, 'run') as run:
            release.check_api('2.0.1', '3.0.0')
            run.assert_not_called()

    def test_archive_mismatch_blocks_publication(self):
        with tempfile.TemporaryDirectory() as temporary:
            archive = Path(temporary) / 'CMathMotif.xcframework.zip'
            archive.write_bytes(b'incorrect archive')
            manifest = ('url: "https://github.com/vocaro/math-motif/releases/download/v9.0.0/CMathMotif.xcframework.zip"\n'
                        'checksum: "' + '0' * 64 + '"')
            with patch.object(release, 'git', return_value=manifest):
                with self.assertRaisesRegex(ValueError, 'does not match'):
                    release.verify_archive('landed', '9.0.0', archive)

    def test_release_refreshes_after_concurrent_landing_and_publishes_once(self):
        previous = release.current_version(release.ROOT)
        major, minor, patch = release.version_tuple(previous)
        version = f'{major}.{minor}.{patch + 1}'
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / 'checkout'
            root.mkdir()
            bare = root.parent / 'origin.git'
            bin_dir = root.parent / 'bin'
            bin_dir.mkdir()
            (bin_dir / 'python3').symlink_to(sys.executable)
            publication = root.parent / 'publication.json'
            integrated = root.parent / 'integrated'
            build_log = root.parent / 'builds'
            env = dict(os.environ, PATH=f'{bin_dir}:{os.environ["PATH"]}',
                       PREVIOUS=previous, VERSION=version, PUBLICATION=str(publication),
                       INTEGRATED=str(integrated), BUILD_LOG=str(build_log))

            def command(*args):
                return subprocess.run(args, cwd=root, env=env, text=True, check=True, capture_output=True).stdout.strip()

            for name in [*release.VERSION_FILES, 'Package.swift', 'scripts/release.py',
                         'scripts/tests/test_rust_crate_licenses.py', 'doc/licenses/RUST-CRATES.txt',
                         'src/core/licenses/RUST-CRATES.txt', 'LICENSE', 'src/core/LICENSE', '.gitignore']:
                target = root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(release.ROOT / name, target)
            (root / 'src/core/src').mkdir()
            (root / 'src/core/src/lib.rs').write_text('original source\n')
            (root / 'tools/rust').mkdir(parents=True)
            (root / 'tools/rust/crate_licenses.py').write_text('# license report already current\n')

            def executable(path, source):
                path.write_text(source)
                path.chmod(0o755)

            executable(root / 'scripts/package-release.sh', '''#!/bin/bash
set -e
python3 - "$1" <<'PY'
import hashlib, os, re, sys
from pathlib import Path
version = sys.argv[1]
archive = Path('src/target/release/CMathMotif.xcframework.zip')
archive.parent.mkdir(parents=True, exist_ok=True)
archive.write_bytes(Path('src/core/src/lib.rs').read_bytes() + version.encode())
manifest = Path('Package.swift')
text = manifest.read_text()
text = re.sub(r'/releases/download/v[^/]+/', '/releases/download/v' + version + '/', text)
text = re.sub(r'checksum: "[0-9a-f]{64}"', 'checksum: "' + hashlib.sha256(archive.read_bytes()).hexdigest() + '"', text)
manifest.write_text(text)
with open(os.environ['BUILD_LOG'], 'a') as f:
    f.write('build\\n')
PY
''')
            executable(bin_dir / 'qk', '''#!/usr/bin/env python3
import json, os, subprocess, sys
from pathlib import Path

def run(*args):
    subprocess.run(args, check=True, stdout=sys.stderr)

def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()

if sys.argv[1] == 'admit':
    args = sys.argv[4:]
    if args[0] in ('env', 'swift'):
        assert 'v' + os.environ['PREVIOUS'] in args
        with Path(os.environ['BUILD_LOG']).open('a') as log:
            print('semver-checks' if 'semver-checks' in args else 'diagnose-api-breaking-changes', file=log)
        if os.environ.get('REJECT') in args:
            sys.exit(1)
    else:
        run(*args)
elif sys.argv[1] == 'run':
    assert sys.argv[2:] == ['fuzz']
    assert not git('status', '--porcelain')
    with Path(os.environ['BUILD_LOG']).open('a') as log:
        print('fuzz', file=log)
    if os.environ.get('REJECT') == 'fuzz':
        sys.exit(1)
else:
    assert sys.argv[1] == 'land' and sys.argv[3:] == ['--wait', '--json']
    original = git('rev-parse', 'HEAD')
    branch = git('branch', '--show-current')
    marker = Path(os.environ['INTEGRATED'])
    if not marker.exists():
        run('git', 'switch', '-c', 'queue-integration')
        Path('src/core/src/lib.rs').write_text('concurrent source change\\n')
        run('git', 'add', 'src/core/src/lib.rs')
        run('git', 'commit', '-m', 'Concurrent rendering fix')
        marker.touch()
    landed = git('rev-parse', 'HEAD')
    run('git', 'push', 'origin', f'{landed}:refs/heads/main')
    run('git', 'update-ref', f'refs/queuekeeper/landed/{original}', landed)
    run('git', 'switch', branch)
    print(json.dumps({'state': 'landed', 'landedAs': landed}))
''')
            executable(bin_dir / 'gh', '''#!/usr/bin/env python3
import hashlib, json, os, subprocess, sys
from pathlib import Path
args = sys.argv[1:]
publication = Path(os.environ['PUBLICATION'])
hosted = publication.with_name('hosted-commit')
if args[:2] == ['release', 'view']:
    if publication.exists():
        print(publication.read_text())
    else:
        print(json.dumps({'tagName': 'v' + os.environ['PREVIOUS'], 'url': 'https://example.com/previous'}))
elif args[:2] == ['run', 'list']:
    hosted.write_text(args[args.index('--commit') + 1])
    names = ['Android', 'Linux', 'Windows', 'WebAssembly', 'Android and Windows release artifacts']
    print(json.dumps([{'databaseId': number, 'workflowName': name, 'event': 'push', 'status': 'completed',
                       'conclusion': 'success', 'url': ''} for number, name in enumerate(names)]))
elif args[:2] == ['release', 'create']:
    assert not publication.exists()
    assert hosted.read_text() == args[args.index('--target') + 1]
    tag, archive = args[2:4]
    target = args[args.index('--target') + 1]
    raw = Path(archive).read_bytes()
    assert raw == b'concurrent source change\\n' + os.environ['VERSION'].encode()
    digest = hashlib.sha256(raw).hexdigest()
    manifest = subprocess.check_output(['git', 'show', f'{target}:Package.swift'], text=True)
    assert digest in manifest and tag in manifest
    subprocess.run(['git', 'merge-base', '--is-ancestor', target, 'origin/main'], check=True)
    subprocess.run(['git', 'tag', tag, target], check=True)
    subprocess.run(['git', 'push', 'origin', tag], check=True)
    publication.write_text(json.dumps({'tagName': tag, 'isDraft': False, 'isPrerelease': False,
        'url': 'https://example.com/release', 'assets': [{'name': 'CMathMotif.xcframework.zip',
        'state': 'uploaded', 'digest': 'sha256:' + digest}]}))
else:
    raise RuntimeError(args)
''')
            command('git', 'init', '--initial-branch=main')
            command('git', 'config', 'user.email', 'test@example.com')
            command('git', 'config', 'user.name', 'Test')
            command('git', 'config', 'core.hooksPath', '/dev/null')
            command('git', 'add', '.')
            command('git', 'commit', '-m', 'Previous release')
            command('git', 'tag', f'v{previous}')
            (root / 'src/core/src/lib.rs').write_text('latest source\n')
            command('git', 'add', 'src/core/src/lib.rs')
            command('git', 'commit', '-m', 'Improve rendering')
            command('git', 'init', '--bare', str(bare))
            command('git', 'remote', 'add', 'origin', str(bare))
            command('git', 'push', 'origin', 'main', '--tags')

            def exercise_rejection(check):
                env['REJECT'] = check
                with self.assertRaises(subprocess.CalledProcessError):
                    command('python3', 'scripts/release.py', version)
                self.assertFalse(integrated.exists())
                self.assertFalse(publication.exists())
                del env['REJECT']

            exercise_rejection('semver-checks')
            exercise_rejection('diagnose-api-breaking-changes')
            exercise_rejection('fuzz')
            checks = ['semver-checks', 'diagnose-api-breaking-changes']
            expected_builds = ['build', 'semver-checks', *checks, *checks, 'fuzz', *checks, 'fuzz', 'build', *checks, 'fuzz']
            try:
                command('python3', 'scripts/release.py', version)
            except subprocess.CalledProcessError as error:
                self.fail(f'{error.stdout}\n{error.stderr}')
            self.assertEqual(build_log.read_text().splitlines(), expected_builds)
            self.assertEqual(json.loads(publication.read_text())['tagName'], f'v{version}')
            self.assertEqual(command('git', 'branch', '--show-current'), 'main')
            self.assertEqual(command('git', 'status', '--porcelain'), '')
            self.assertEqual(release.current_version(root), version)
            self.assertIn('- Improve rendering', release.release_notes((root / 'CHANGELOG.md').read_text(), version))
            original_lock = (release.ROOT / 'src/Cargo.lock').read_text()
            changed_lock = (root / 'src/Cargo.lock').read_text()
            for name in release.CRATES:
                self.assertIn(f'name = "{name}"\nversion = "{version}"', changed_lock)
                changed_lock = changed_lock.replace(f'name = "{name}"\nversion = "{version}"',
                                                    f'name = "{name}"\nversion = "{previous}"')
            self.assertEqual(changed_lock, original_lock)
            command('python3', 'scripts/release.py', version)
            self.assertEqual(build_log.read_text().splitlines(), expected_builds)


class HostedRunTests(unittest.TestCase):
    """The wait for the hosted runs on the landed commit, with GitHub, Git and the clock replaced."""

    def setUp(self):
        self.now = 0
        self.commands = []
        for target, name, value in ((release.time, 'monotonic', lambda: self.now), (release.time, 'sleep', self.sleep),
                                    (release, 'run', lambda *args, **_: self.commands.append(args)),
                                    (release, 'git', lambda *args: self.main), (release, 'print', lambda *_, **__: None)):
            replaced = patch.object(target, name, value, create=name == 'print')
            replaced.start()
            self.addCleanup(replaced.stop)
        self.main = 'landed'

    def sleep(self, seconds):
        self.now += seconds

    @staticmethod
    def hosted(name, conclusion='success', number=1, event='push'):
        """A run as `gh run list` reports it; one without a conclusion is in progress."""
        return {'databaseId': number, 'workflowName': name, 'event': event, 'url': f'https://example.com/{number}',
                'status': 'completed' if conclusion else 'in_progress', 'conclusion': conclusion}

    def runs(self, **conclusions):
        return [self.hosted(name, conclusions.get(name, 'success')) for name in release.HOSTED_WORKFLOWS]

    def wait(self, listed):
        """Wait while GitHub lists what `listed` returns for the time since the start."""
        def output(*args):
            self.assertEqual(args[:3], ('gh', 'run', 'list'))
            self.assertEqual(args[args.index('--commit') + 1], 'landed')
            return json.dumps(listed(self.now))
        with patch.object(release, 'output', output):
            release.wait_for_hosted_runs('landed', '9.0.0')

    def test_it_returns_when_every_run_has_passed(self):
        self.wait(lambda now: [] if now < 60 else self.runs(Android='' if now < 600 else 'success'))
        self.assertEqual(self.now, 600)
        self.assertEqual(self.commands, [])

    def test_a_run_that_does_not_pass_stops_the_release_at_once(self):
        for conclusion in ('failure', 'cancelled', 'timed_out', 'skipped'):
            with self.subTest(conclusion=conclusion):
                self.now = 0
                with self.assertRaisesRegex(ValueError, f'Nothing was published(?s:.*)Windows: {conclusion}, https://example.com/1'):
                    self.wait(lambda now: self.runs(Windows=conclusion, Android=''))
                self.assertEqual(self.now, 0)

    def test_a_run_that_does_not_finish_stops_the_release_at_the_limit(self):
        with self.assertRaisesRegex(ValueError, 'after 60 minutes .* had not finished: Android[.]'):
            self.wait(lambda now: self.runs(Android=''))
        self.assertEqual(self.now, release.HOSTED_LIMIT)

    def test_a_run_that_does_not_start_stops_the_release(self):
        with self.assertRaisesRegex(ValueError, 'no hosted run started on landed for Linux[.]'):
            self.wait(lambda now: [run for run in self.runs() if run['workflowName'] != 'Linux'])
        self.assertEqual((self.now, self.commands), (release.HOSTED_START_LIMIT, []))

    def test_the_newest_run_of_the_commit_counts(self):
        rerun = [self.hosted('Windows', 'success', 3, 'workflow_dispatch'), self.hosted('Windows', 'failure', 2)]
        self.wait(lambda now: [*rerun, *self.runs()])
        with self.assertRaisesRegex(ValueError, 'Windows: failure'):
            self.wait(lambda now: [self.hosted('Windows', 'success', 4, 'pull_request'), *rerun[1:], *self.runs()])

    def test_packages_that_the_push_did_not_build_are_built_without_publishing(self):
        others = [run for run in self.runs() if run['workflowName'] != release.ARTIFACT_WORKFLOW]
        built = self.hosted(release.ARTIFACT_WORKFLOW, event='workflow_dispatch')
        self.wait(lambda now: [*others, built] if self.commands and now > 600 else others if now < 200 else
                  [*others, {**built, 'status': 'queued', 'conclusion': ''}])
        self.assertEqual([command for command in self.commands if command[0] == 'gh'],
                         [('gh', 'workflow', 'run', 'release-artifacts.yml', '--repo', release.REPOSITORY,
                           '--ref', 'main', '-f', 'version=9.0.0')])

        self.now, self.commands = 0, []
        with self.assertRaisesRegex(ValueError, 'no hosted run started'):
            self.wait(lambda now: others)
        self.assertEqual(len([command for command in self.commands if command[0] == 'gh']), 1)

        self.now, self.commands, self.main = 0, [], 'later'
        with self.assertRaisesRegex(ValueError, 'main has moved on'):
            self.wait(lambda now: others)
        self.assertEqual([command for command in self.commands if command[0] == 'gh'], [])

    def test_the_names_are_those_of_workflows_that_run_on_main(self):
        workflows = {}
        for path in (release.ROOT / '.github/workflows').glob('*.yml'):
            source = path.read_text()
            workflows[re.search(r'^name: (.+)$', source, re.M)[1]] = path.name, source
        for name in release.HOSTED_WORKFLOWS:
            with self.subTest(workflow=name):
                self.assertRegex(workflows[name][1], r"(?m)^  push:\n    branches: \[(?:main|'\*\*')\]$")
        self.assertEqual(workflows[release.ARTIFACT_WORKFLOW][0], 'release-artifacts.yml')
