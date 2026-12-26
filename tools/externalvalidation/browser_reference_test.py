"""The reference adapter's test with a real browser. It runs on request, as after a change to
references.cjs or to its pinned Playwright, and no gate lane runs it:

    python3 tools/externalvalidation/browser_reference_test.py

It needs Node 20+ and the pinned Playwright with its Chromium, which the developer guide's
"Batch rendering and reference gallery" says how to install."""
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path


class BrowserReferenceTests(unittest.TestCase):
    def testBrowserReportsUnsupportedMarkupInsteadOfChangingIt(self):
        node = shutil.which('node')
        self.assertTrue(node, 'Install Node 20+ and the pinned Playwright, then run this test again')
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            cases = [dict(id=name, markup=markup, fontSize=10) for name, markup in [
                ('valid', '<math><mi>x</mi></math>'),
                ('element', '<math><unknown><mi>x</mi></unknown></math>'),
                ('attribute', '<math><mpadded voffset="2em"><mi>x</mi></mpadded></math>'),
                ('namespace', '<math xmlns="urn:foreign"><mi>x</mi></math>'),
                ('budget', '<math><mspace width="2000px" height="2000px"/></math>')]]
            cases.append({'id':'width', 'markup':'<math><mi>x</mi></math>', 'maximumWidth':20})
            manifest = root/'manifest.json'; manifest.write_text(json.dumps({'cases':cases}))
            run = subprocess.run([node, str(Path(__file__).with_name('references.cjs')),
                                  str(manifest), str(root), 'chromium'], capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            valid, *errors = json.loads((root/'chromium.json').read_text())['cases']
            self.assertNotIn('error', valid)
            self.assertTrue(valid['fontLoaded'])
            self.assertTrue(all('error' in case for case in errors))
            self.assertGreater(valid['imageOrigin']['y'], 0)
            self.assertLess(valid['imageOrigin']['y'], valid['clip']['height']*4)

if __name__ == '__main__': unittest.main()
