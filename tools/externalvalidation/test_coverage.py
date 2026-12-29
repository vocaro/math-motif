#!/usr/bin/env python3
"""Tests of coverage.py's checks, comparison and scores; they start no renderer."""
import unittest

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
                pen.rectangle((coverage.LEFT, 200, coverage.LEFT + 3, 203), fill=coverage.BOTTOM)
            return image
        whole = cell()
        self.assertTrue(coverage.fits(whole))
        self.assertIsNone(coverage.marks(whole, coverage.BOTTOM))
        self.assertFalse(coverage.fits(cell(marker=False)))
        self.assertFalse(coverage.fits(cell(bottom=False)))
        self.assertFalse(coverage.fits(cell(ink=(110, 90, 399, 120))))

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
