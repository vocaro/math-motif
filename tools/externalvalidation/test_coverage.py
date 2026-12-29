#!/usr/bin/env python3
"""Tests of coverage.py's checks, comparison and scores; they start no renderer."""
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from PIL import Image, ImageDraw

import coverage


def picture(box, color='black'):
    image = Image.new('RGB', (200, 100), 'white')
    ImageDraw.Draw(image).rectangle(box, fill=color)
    return coverage.packed(image)['png']


def math(body):
    return coverage.normalized(f'<math>{body}</math>')


class CoverageTests(unittest.TestCase):
    def test_a_prefix_or_a_missing_namespace_makes_no_difference(self):
        prefixed = coverage.normalized(f'<m:math xmlns:m="{coverage.compare.MATHML}"><m:mi>x</m:mi></m:math>')
        self.assertEqual(coverage.serialized(prefixed), coverage.serialized(math('<mi>x</mi>')))

    def test_an_attribute_of_another_namespace_is_no_part_of_the_formula(self):
        root = coverage.normalized('<math xmlns:d="urn:d"><mi d:background="red" mathcolor="red">x</mi></math>')
        self.assertEqual(root[0].attrib, {'mathcolor': 'red'})

    def test_a_formula_cut_off_by_its_cell_does_not_fit(self):
        def cell(marker=True, bottom=True, ink=(110, 90, 140, 120)):
            image = Image.new('RGB', (400, 300), 'white')
            pen = ImageDraw.Draw(image)
            pen.rectangle(ink, fill='black')
            if marker:
                pen.rectangle((200, 100, 203, 103), fill=coverage.MARKER)
            if bottom:
                pen.rectangle((100, 200, 103, 203), fill=coverage.BOTTOM)
            return image
        whole = cell()
        self.assertTrue(coverage.fits(whole, 100))
        self.assertIsNone(coverage.marks(whole, coverage.BOTTOM))
        self.assertFalse(coverage.fits(cell(marker=False), 100))
        self.assertFalse(coverage.fits(cell(bottom=False), 100))
        self.assertFalse(coverage.fits(cell(ink=(110, 90, 399, 120)), 100))

    def test_a_check_takes_out_one_element_or_attribute(self):
        root = math('<mfrac linethickness="0"><mi id="a">x</mi><mn>2</mn></mfrac>')
        checks = {c['feature']: c for c in coverage.suite_checks('t', root)}
        self.assertEqual(set(checks), {('mfrac', ''), ('mfrac', 'linethickness'), ('mi', '')})
        self.assertNotIn('linethickness', checks['mfrac', 'linethickness']['second'])
        self.assertIn('<mrow><mi id="a">x</mi><mn>2</mn></mrow>', checks['mfrac', '']['second'])
        self.assertIn('<mtext id="a">x</mtext>', checks['mi', '']['second'])

    def test_what_belongs_to_a_layout_leaves_with_it(self):
        root = math('<mtable><mtr><mtd><mfrac><mi>x</mi><mi>y</mi></mfrac></mtd></mtr></mtable>')
        changed = coverage.serialized(coverage.without_element(root, 'mtable'))
        self.assertNotIn('mt', changed.replace('math', ''))
        self.assertIn('<mfrac>', changed)

    def test_a_pixel_of_rounding_is_alike_and_more_is_not(self):
        first = picture((20, 20, 60, 60))
        self.assertTrue(coverage.alike(first, picture((21, 20, 61, 60))))
        self.assertFalse(coverage.alike(first, picture((23, 20, 63, 60))))
        self.assertFalse(coverage.alike(first, picture((20, 20, 60, 60), 'red')))
        self.assertFalse(coverage.alike(first, picture((20, 20, 60, 90))))

    def test_a_shift_of_half_a_point_shows_at_the_scale_of_the_drawings(self):
        def bar(top):  # in points
            return picture(tuple(round(edge * coverage.ZOOM) for edge in (5, top, 25, top + 1)))
        self.assertTrue(coverage.alike(bar(5), bar(5.25)))
        self.assertFalse(coverage.alike(bar(5), bar(5.5)))

    def test_a_check_with_a_formula_too_large_leaves_the_scale(self):
        checks = [{'id': i, 'first': first, 'second': second, 'width': None} for i, first, second in [('a', 'x', 'y'), ('b', 'x', 'z')]]
        fitting, rest = coverage.split(checks, {coverage.key('z', None)})
        self.assertEqual(([c['id'] for c in fitting], [c['id'] for c in rest]), (['a'], ['b']))

    def test_the_font_of_the_arabic_letters_is_for_them_alone(self):
        with tempfile.NamedTemporaryFile() as font, mock.patch.object(coverage.compare, 'FONT', Path(font.name)):
            style = coverage.font_style.__wrapped__(Path(font.name))
        self.assertIn('unicode-range:U+1EE00-1EEFF', style)
        self.assertIn(f'font-family:Compared,Letters,"{coverage.compare.FALLBACK}"', style)

    def test_core_has_fewer_values_as_well_as_fewer_names(self):
        for element, attribute, value in [('mfrac', '', None), ('mfrac', 'linethickness', '2px'), ('mi', 'mathvariant', 'normal'),
                                          ('mspace', 'width', '0'), ('mspace', 'width', '-.5em'), ('mrow', 'mathcolor', 'red')]:
            self.assertTrue(coverage.in_core(element, attribute, [value]), (element, attribute, value))
        for element, attribute, value in [('mfenced', '', None), ('ms', '', None), ('mfrac', 'bevelled', 'true'),
                                          ('mfrac', 'linethickness', 'thick'), ('mi', 'mathvariant', 'bold'),
                                          ('mspace', 'width', '2'), ('mpadded', 'width', '+1em')]:
            self.assertFalse(coverage.in_core(element, attribute, [value]), (element, attribute, value))

    def test_what_shows_in_no_renderer_counts_for_none(self):
        checks = [{'id': i, 'test': 't', 'feature': ('mi', i), 'core': i == 'b'} for i in 'abcd']
        scores = coverage.suite_scores(checks, {
            'One': {'a': False, 'b': False, 'c': True, 'd': True}, 'Two': {'a': False, 'b': True, 'c': False, 'd': None},
            'Three': {'a': None, 'b': False, 'c': True, 'd': True}})
        counts = lambda key: [[scores[n][group][key] for group in ('all', 'shared', 'core')] for n in scores]
        self.assertEqual(counts('checks'), [[3, 2, 1]] * 3)
        self.assertEqual(counts('checksActedOn'), [[2, 2, 1], [2, 1, 0], [1, 1, 1]])
        self.assertEqual(counts('testsActedOnInFull'), [[0, 1, 1], [0, 0, 0], [0, 0, 1]])
        self.assertEqual(scores['Two']['alone'], ['c'])

    def test_a_page_converts_a_limited_length_of_markup(self):
        long = coverage.MATHJAX_MARKUP
        formulas = [{'key': n, 'markup': 'x' * size} for n, size in enumerate([1, long - 1, 1, 2 * long, 5])]
        self.assertEqual([[f['key'] for f in batch] for batch in coverage.batches(formulas)], [[0, 1], [2], [3], [4]])
        short = [{'key': n, 'markup': 'x'} for n in range(coverage.MATHJAX_BATCH + 1)]
        self.assertEqual([len(batch) for batch in coverage.batches(short)], [coverage.MATHJAX_BATCH, 1])
        self.assertEqual(list(coverage.batches([])), [])

    def test_a_token_turned_into_text_is_counted_apart(self):
        checks = [{'id': i, 'test': 't', 'feature': f, 'core': True} for i, f in [('a', ('mo', '')), ('b', ('mo', 'form')), ('c', ('mfrac', ''))]]
        seen = {'a': False, 'b': False, 'c': False}
        scores = coverage.suite_scores(checks, {'One': seen, 'Two': seen})
        self.assertEqual([scores['One'][g]['checks'] for g in ('shared', 'sharedWithoutSwaps', 'coreWithoutSwaps')], [3, 2, 2])


if __name__ == '__main__':
    unittest.main()
