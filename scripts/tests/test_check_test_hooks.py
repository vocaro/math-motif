"""Run the check that no shipped library has the hook of the panic tests on stand-ins for libraries."""
import contextlib
import io
from pathlib import Path
import re
import sys
import tempfile
import unittest
import zipfile

SCRIPTS = Path(__file__).resolve().parents[1]
ROOT = SCRIPTS.parent
sys.path.insert(0, str(SCRIPTS))
import check_test_hooks as hooks  # noqa: E402

SHIPPED = b'\0repeated-nodes\0'
HOOKED = SHIPPED + b'_math_motif_test_panic\0a test asked for this panic\0'


class HookCheckTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)

    def check(self, *arguments):
        errors = io.StringIO()
        with contextlib.redirect_stderr(errors), contextlib.redirect_stdout(io.StringIO()):
            return hooks.main([str(argument) for argument in arguments]), errors.getvalue()

    def file(self, name, data):
        path = self.folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def archive(self, **files):
        data = io.BytesIO()
        with zipfile.ZipFile(data, 'w', zipfile.ZIP_DEFLATED) as archive:
            for name, content in files.items():
                archive.writestr(name, content)
        return data.getvalue()

    def test_either_mark_fails_a_library(self):
        self.assertEqual(self.check(self.file('shipped', SHIPPED)), (0, ''))
        for mark in hooks.MARKS.values():
            status, errors = self.check(self.file('hooked', SHIPPED + mark))
            self.assertEqual((status, len(errors.splitlines())), (1, 1))

    def test_a_library_is_found_in_a_folder_and_in_an_archive_in_an_archive(self):
        self.file('dist/notes', b'notes')
        package = self.file('dist/package.zip', self.archive(aar=self.archive(so=SHIPPED), license=b'license'))
        self.assertEqual(self.check(self.folder / 'dist')[0], 0)
        package.write_bytes(self.archive(aar=self.archive(so=HOOKED)))
        status, errors = self.check(self.folder / 'dist')
        self.assertEqual(status, 1)
        self.assertIn('package.zip: aar: so has the function', errors)

    def test_what_holds_no_library_proves_nothing(self):
        self.assertEqual(self.check(self.file('empty', b''))[0], 1)
        self.assertEqual(self.check(self.file('header.h', b'// "repeated-nodes"'))[0], 1)
        # Each path needs a library of its own.
        self.assertEqual(self.check(self.file('shipped', SHIPPED), self.file('other', b'other'))[0], 1)
        with self.assertRaises(SystemExit):
            self.check(self.folder / 'missing')

    def test_the_library_of_the_panic_tests_must_have_every_mark(self):
        self.assertEqual(self.check('--present', self.file('hooked', HOOKED))[0], 0)
        for mark in hooks.MARKS.values():
            self.assertEqual(self.check('--present', self.file('partly', HOOKED.replace(mark, b'')))[0], 1)

    def test_the_marks_are_those_of_the_source_and_no_release_build_can_have_them(self):
        source = (ROOT / 'src/capi/src/hooks.rs').read_text()
        self.assertIn('fn math_motif_test_panic(', source)
        self.assertRegex(source, r'#\[cfg\(not\(debug_assertions\)\)\]\ncompile_error!')
        self.assertIn('panic!("a test asked for this panic")', (ROOT / 'src/capi/src/common.rs').read_text())
        # The feature is in no default, no other script turns it on, and no header has the function.
        for manifest in ('src/capi/Cargo.toml', 'src/bindings/windows/native/Cargo.toml'):
            default = re.search(r'^default = .*$', (ROOT / manifest).read_text(), re.M)[0]
            self.assertNotIn('test-hooks', default)
        users = [path.name for path in SCRIPTS.iterdir() if path.is_file() and 'test-hooks' in path.read_text()]
        self.assertEqual(users, ['build-panic-tests.sh'])
        for header in ROOT.glob('src/**/include/*.h*'):
            self.assertNotIn('math_motif_test_panic', header.read_text(), header)


if __name__ == '__main__':
    unittest.main()
