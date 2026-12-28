import contextlib
import hashlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import w3c_suite  # noqa: E402

FONT = b'a font'
MARKUP = '<math><mi>x</mi></math>'


class PinnedFontTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.cache = self.root / 'cache'
        self.cache.mkdir()
        digest = hashlib.sha256(FONT).hexdigest()
        self.pins = {
            'tests': ['with', 'without'],
            'files': {f'{name}.mml': hashlib.sha256(MARKUP.encode()).hexdigest() for name in ('with', 'without')},
            'fonts': {'Font.ttf': {'url': 'https://example.com/Font.ttf', 'license': 'none', 'sha256': digest,
                                   'postScriptName': 'Font-Regular', 'tests': ['with']}}}
        for name in ('with', 'without'):
            (self.cache / f'{name}.mml').write_text(MARKUP)
        pins = self.root / 'pins.json'
        pins.write_text(json.dumps(self.pins))
        for patch in (mock.patch.object(w3c_suite, 'PINS', pins), contextlib.redirect_stdout(io.StringIO())):
            patch.__enter__()
            self.addCleanup(patch.__exit__, None, None, None)

    def manifest(self, output, only=None):
        w3c_suite.manifest(self.cache, output, only)
        return json.loads(output.read_text())

    def test_a_manifest_names_the_font_of_the_tests_it_is_pinned_for(self):
        for output, path in ((self.cache / 'cases.json', 'fonts/Font.ttf'), (self.root / 'cases.json', 'cache/fonts/Font.ttf')):
            document = self.manifest(output)
            self.assertEqual([case.get('font') for case in document['cases']], [path, None])
            self.assertEqual(document['fonts'], [{'path': path, 'postScriptName': 'Font-Regular',
                                                  'sha256': hashlib.sha256(FONT).hexdigest()}])
        self.assertNotIn('fonts', self.manifest(self.root / 'cases.json', only='without'))

    def test_fetch_downloads_the_font_once_and_checks_its_hash(self):
        with mock.patch.object(w3c_suite, 'download', return_value=FONT) as download:
            w3c_suite.fetch(self.cache)
            w3c_suite.fetch(self.cache)
        download.assert_called_once_with('fonts/Font.ttf', 'https://example.com/Font.ttf')
        self.assertEqual((self.cache / 'fonts/Font.ttf').read_bytes(), FONT)
        (self.cache / 'fonts/Font.ttf').unlink()
        with mock.patch.object(w3c_suite, 'download', return_value=b'another'), self.assertRaisesRegex(ValueError, 'differs from its pin'):
            w3c_suite.fetch(self.cache)
        self.assertFalse((self.cache / 'fonts/Font.ttf').exists())

    def test_the_markup_alone_needs_no_font(self):
        with mock.patch.object(w3c_suite, 'download') as download:
            w3c_suite.fetch(self.cache, markup_only=True)
        download.assert_not_called()

    def test_the_pinned_fonts_are_for_tests_of_the_suite(self):
        pins = json.loads((HERE / 'w3c-suite-pins.json').read_text())
        for name, font in pins['fonts'].items():
            self.assertRegex(font['sha256'], '^[0-9a-f]{64}$', name)
            self.assertLessEqual(set(font['tests']), set(pins['tests']), name)


if __name__ == '__main__':
    unittest.main()
