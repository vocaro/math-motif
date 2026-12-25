#!/usr/bin/env python3
"""Tests of peers.py and browser_page.py; they fetch nothing and start no browser."""
import base64
import hashlib
import io
import json
import tarfile
import tempfile
import unittest
import urllib.error
import urllib.request
from pathlib import Path
from unittest import mock

import browser_page
import peers


def archive(files):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode='w:gz') as target:
        for name, text in files.items():
            entry = tarfile.TarInfo(name)
            entry.size = len(text)
            target.addfile(entry, io.BytesIO(text))
    return data.getvalue()


class PeerTests(unittest.TestCase):
    def setUp(self):
        self.data = archive({'package/package.json': b'{}'})
        digest = base64.b64encode(hashlib.sha512(self.data).digest()).decode()
        pins = {'@scope/name': {'version': '1.0', 'source': 'https://registry.npmjs.org/', 'integrity': f'sha512-{digest}'}}
        self.enterContext(mock.patch.object(peers, 'PINS', pins))
        self.cache = Path(self.enterContext(tempfile.TemporaryDirectory()))

    def test_a_package_is_unpacked_in_a_folder_of_its_version(self):
        self.assertIn('not fetched', peers.missing(['@scope/name'], self.cache))
        self.assertEqual(peers.unpack('@scope/name', self.data, self.cache), self.cache / 'scope-name-1.0')
        self.assertIsNone(peers.missing(['@scope/name'], self.cache))
        self.assertEqual([path.name for path in self.cache.iterdir()], ['scope-name-1.0'])

    def test_a_package_with_another_hash_is_not_unpacked(self):
        with self.assertRaisesRegex(ValueError, 'hash'):
            peers.unpack('@scope/name', self.data + b'x', self.cache)
        self.assertEqual(list(self.cache.iterdir()), [])

    def test_the_pins_name_the_npm_registry(self):
        for pin in json.loads(Path(peers.__file__).with_name('peer-pins.json').read_text()).values():
            self.assertTrue(pin['source'].startswith('https://registry.npmjs.org/'))
            self.assertTrue(pin['source'].endswith(f'-{pin["version"]}.tgz'))


class ServerTests(unittest.TestCase):
    def setUp(self):
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        (folder / 'served').mkdir()
        (folder / 'served/a.js').write_text('a')
        (folder / 'secret').write_text('b')
        self.server, self.done, self.result = browser_page.serve('page', {'files': folder / 'served'})
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.root = f'http://127.0.0.1:{self.server.server_port}/'

    def test_only_the_named_folders_are_served(self):
        with urllib.request.urlopen(self.root) as page, urllib.request.urlopen(self.root + 'files/a.js') as file:
            self.assertEqual((page.read(), file.read()), (b'page', b'a'))
        for path in ('files/../secret', 'files/%2e%2e/secret', 'secret', 'files/'):
            with self.assertRaises(urllib.error.HTTPError) as raised:
                urllib.request.urlopen(self.root + path)
            self.assertEqual(raised.exception.code, 404)
            raised.exception.close()

    def test_the_first_report_is_kept(self):
        for value in (b'[1]', b'[2]'):
            urllib.request.urlopen(self.root + 'result', value).close()
        self.assertTrue(self.done.is_set())
        self.assertEqual(self.result, [[1]])


if __name__ == '__main__':
    unittest.main()
