"""Exercise release preparation and publication without GitHub, Queuekeeper, or a Rust build."""

import json
import os
from pathlib import Path
import shutil
import subprocess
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
    run(*sys.argv[4:])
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
if args[:2] == ['release', 'view']:
    if publication.exists():
        print(publication.read_text())
    else:
        print(json.dumps({'tagName': 'v' + os.environ['PREVIOUS'], 'url': 'https://example.com/previous'}))
elif args[:2] == ['release', 'create']:
    assert not publication.exists()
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

            try:
                command('python3', 'scripts/release.py', version)
            except subprocess.CalledProcessError as error:
                self.fail(f'{error.stdout}\n{error.stderr}')
            self.assertEqual(build_log.read_text().splitlines(), ['build', 'build'])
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
            self.assertEqual(build_log.read_text().splitlines(), ['build', 'build'])
