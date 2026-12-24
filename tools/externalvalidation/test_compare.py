#!/usr/bin/env python3
"""Tests of compare.py's measurements and review rules; they start no browser and draw no formula."""
import unittest

from PIL import Image, ImageDraw

import compare


def box(left, right, top=-0.5, bottom=0.0):
    return {'left': left, 'right': right, 'top': top, 'bottom': bottom}


class ComparisonTests(unittest.TestCase):
    def test_a_moved_part_is_a_difference_and_noise_is_not(self):
        reference = {'sup': box(0.6, 0.9), 'base': box(0.0, 0.5)}
        native = {'sup': box(0.6, 0.9, -0.7, -0.2), 'base': box(0.025, 0.5)}
        self.assertEqual(compare.differences(native, reference), {'sup': [0.0, 0.0, -0.2, -0.2]})

    def test_a_part_only_one_side_draws_is_a_difference(self):
        self.assertEqual(compare.differences({}, {'line': box(0, 1)}), {'line': 'not drawn by Math Motif'})
        self.assertEqual(compare.differences({'line': box(0, 1)}, {}), {'line': 'not drawn by the reference'})

    def test_a_review_holds_only_for_what_was_reviewed(self):
        review = {'observed': [0, 0, -0.2, -0.2], 'verdict': 'fault', 'reason': 'Raised.'}
        self.assertEqual(compare.review_status([0, 0, -0.2, -0.2], None), 'unreviewed')
        self.assertEqual(compare.review_status([0, 0, -0.21, -0.19], review), 'fault')
        self.assertEqual(compare.review_status([0, 0, -0.4, -0.4], review), 'changed since review')
        self.assertEqual(compare.review_status('drawn with another shape', review), 'changed since review')
        self.assertEqual(compare.review_status([0, 0, -0.2, -0.2], {**review, 'reason': ''}), 'unreviewed')

    def test_parts_are_measured_from_the_baseline_and_the_leftmost_ink(self):
        image = Image.new('RGB', (400, 200), 'white')
        draw = ImageDraw.Draw(image)
        draw.rectangle((40, 60, 79, 99), fill='#e00000')
        draw.rectangle((120, 80, 159, 119), fill='#0000ff')
        case = {'colors': {'a': '#e00000', 'b': '#0000ff'}, 'marks': {'a': [], 'b': []}}
        boxes, _ = compare.measure({'image': image, 'baseline': 100}, case, 20)
        self.assertEqual(boxes['a'], box(0.0, 0.5, -0.5, 0.0))
        self.assertEqual(boxes['b'], box(1.0, 1.5, -0.25, 0.25))

    def test_a_mirrored_shape_differs_within_the_same_bounds(self):
        first = Image.new('L', (40, 40))
        ImageDraw.Draw(first).polygon([(0, 0), (39, 0), (0, 39)], fill=255)
        mirrored = first.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        self.assertEqual(compare.mismatch(first, first), 0)
        self.assertGreater(compare.mismatch(first, mirrored), compare.SHAPE_TOLERANCE)

    def test_displacing_wraps_one_part(self):
        root = compare.document({}, '<msup><mi id="base">x</mi><mn id="sup">2</mn></msup>')
        moved = compare.displaced(root, 'sup')
        self.assertEqual([child.tag.rsplit('}')[-1] for child in moved[0]], ['mi', 'mpadded'])
        with self.assertRaises(ValueError):
            compare.displaced(root, 'sub')


if __name__ == '__main__':
    unittest.main()
