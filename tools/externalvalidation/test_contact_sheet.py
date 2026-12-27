#!/usr/bin/env python3
"""Tests of contact_sheet.py's formulas and sheet; they start no renderer."""
import re
import unittest
from unittest import mock

from PIL import Image, ImageDraw

import compare
import contact_sheet
from contact_sheet_formulas import FORMULAS, PAIRS, formula


def picture(box, baseline, color='#777777'):
    image = Image.new('RGB', (400, 300), 'white')
    ImageDraw.Draw(image).rectangle(box, fill=color)
    return {'image': image, 'baseline': baseline}


class ContactSheetTests(unittest.TestCase):
    def test_formulas_have_unique_ids_and_parse(self):
        self.assertEqual(len({c['id'] for c in FORMULAS}), len(FORMULAS))
        for case in FORMULAS:
            compare.document(case, case['markup'])

    def test_the_readme_pairs_a_known_renderer_with_a_known_formula(self):
        self.assertEqual(len(set(PAIRS)), len(PAIRS))
        for renderer, identifier in PAIRS:
            self.assertIn(renderer, contact_sheet.RENDERERS[1:])
            self.assertIn(identifier, {c['id'] for c in FORMULAS})

    def test_a_formula_has_tex_or_a_reason_that_it_has_none(self):
        with self.assertRaises(ValueError):
            formula('x', 'X', '<mi>x</mi>')

    def test_an_unsupported_element_is_named(self):
        case = formula('x', 'X', '<menclose notation="box"><mi>x</mi></menclose>', no_tex='none')
        self.assertEqual(contact_sheet.unsupported('Chrome', case), 'no menclose')
        self.assertIsNone(contact_sheet.unsupported('Firefox', case))
        self.assertEqual(contact_sheet.unsupported('LuaTeX', case), 'none')
        beveled = formula('y', 'Y', '<mfrac bevelled="true"><mi>x</mi><mi>y</mi></mfrac>', 'x')
        self.assertEqual(contact_sheet.unsupported('Safari', beveled), 'no bevelled')
        self.assertIsNone(contact_sheet.unsupported('Math Motif', beveled))

    def test_mathjax_draws_what_has_no_latex(self):
        rtl = formula('x', 'X', '<mi>x</mi>', no_tex='none', dir='rtl')
        self.assertEqual([contact_sheet.unsupported(r, rtl) for r in ('MathJax', 'KaTeX', 'SwiftMath')],
                         [None, 'no right-to-left math', 'no right-to-left math'])
        self.assertTrue(contact_sheet.experimental(rtl))
        self.assertTrue(contact_sheet.experimental(formula('y', 'Y', '<mstack><mn>1</mn></mstack>', no_tex='none')))
        self.assertFalse(contact_sheet.experimental(formula('z', 'Z', '<mi>x</mi>', 'x')))

    def test_an_unknown_command_is_unsupported_and_other_failures_are_errors(self):
        self.assertIn('unsupported', contact_sheet.failure(r'Undefined control sequence \foo'))
        self.assertIn('unsupported', contact_sheet.failure(r'Invalid command \foo'))
        self.assertIn('error', contact_sheet.failure('Missing close brace'))

    def test_markup_cannot_end_the_script_that_holds_it(self):
        self.assertNotIn('</script>', contact_sheet.embedded(['</script>']))

    def test_an_unreleased_build_is_not_labeled_as_a_release(self):
        self.assertEqual(contact_sheet.revision('v2.0.1-0-g458f7fc'), '2.0.1')
        self.assertEqual(contact_sheet.revision('v2.0.1-21-g458f7fc'), '2.0.1 + 21 commits (458f7fc)')

    def test_a_missing_renderer_is_reported(self):
        with mock.patch.object(contact_sheet.shutil, 'which', return_value=None):
            self.assertEqual(contact_sheet.missing('LuaTeX'), 'lualatex and pdftoppm not found')
        self.assertIsNone(contact_sheet.missing('Math Motif'))
        with mock.patch.object(contact_sheet, 'swiftmath_revision', return_value=None):
            self.assertIn('not fetched', contact_sheet.missing('SwiftMath'))

    def test_drawings_share_a_baseline_and_keep_their_pixels(self):
        case = formula('x', 'X', '<menclose><mi>x</mi></menclose>', 'x')
        drawn = {'Math Motif': {'x': picture((50, 60, 89, 99), 100)}, 'Firefox': {'x': picture((10, 170, 49, 219), 200)},
                 'Chrome': {}}
        names = list(drawn)
        result = contact_sheet.sheet([case], names, drawn, {n: {'version': '1'} for n in names}, [])
        column = result.width // 3
        rows = lambda index: [y for y in range(result.height)
                              if result.getpixel((index * column + contact_sheet.PAD + 20, y)) == (0x77, 0x77, 0x77)]
        first, second = rows(0), rows(1)
        self.assertEqual((len(first), len(second)), (40, 50))
        self.assertEqual(first[-1] + 20, second[-1])
        self.assertTrue(result.crop((2 * column, 140, 3 * column, result.height)).getcolors(1 << 20)[1:])

    def test_the_pictures_of_a_pair_share_a_width_and_a_baseline(self):
        case = formula('x', 'X', '<menclose><mi>x</mi></menclose>', 'x')
        other = formula('y', 'Y', '<menclose><mi>y</mi></menclose>', 'y')
        drawn = {'Math Motif': {'x': picture((50, 60, 89, 99), 100), 'y': picture((50, 60, 249, 99), 100)},
                 'Firefox': {'x': picture((10, 170, 49, 219), 200)}, 'Chrome': {}}
        result = contact_sheet.pair_pictures([('Firefox', case), ('Chrome', other)], drawn)
        self.assertEqual(set(result), {'x-firefox.png', 'x-math-motif.png', 'y-math-motif.png'})   # Chrome has no drawing
        self.assertEqual({p.width for p in result.values()}, {200 + 2 * contact_sheet.MARGIN})
        peer, native = result['x-firefox.png'], result['x-math-motif.png']
        self.assertEqual(peer.size, native.size)
        rows = lambda image: [y for y in range(image.height) if image.getpixel((contact_sheet.MARGIN, y)) == (0x77, 0x77, 0x77)]
        self.assertEqual((len(rows(peer)), len(rows(native))), (50, 40))
        self.assertEqual(rows(native)[-1] + 20, rows(peer)[-1])

    def test_the_readme_shows_every_picture_in_the_order_of_the_pairs(self):
        folder = contact_sheet.README_PICTURES
        shown = re.findall(rf'src="{folder.relative_to(contact_sheet.ROOT)}/([^"]+)"', (contact_sheet.ROOT / 'README.md').read_text())
        self.assertEqual(set(shown), {path.name for path in folder.glob('*.png')})
        cases = {c['id']: c for c in FORMULAS}
        expected = [contact_sheet.picture_name(name, cases[f]) for r, f in PAIRS for name in (r, 'Math Motif')
                    if not contact_sheet.unsupported(name, cases[f])]
        self.assertEqual(shown, expected)


if __name__ == '__main__':
    unittest.main()
