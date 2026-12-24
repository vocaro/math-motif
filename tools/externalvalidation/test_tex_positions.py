#!/usr/bin/env python3
"""Tests of tex_positions.py's reading of formulas and measurements; they start no TeX."""
import unittest

import tex_positions


class PositionTests(unittest.TestCase):
    def test_parts_set_the_attribute_and_set_it_back(self):
        latex, names = tex_positions.marked(r'\P{bar}{\frac{\P{a}{a}}{b}}+c')
        self.assertEqual(names, ['bar', 'a'])
        self.assertEqual(latex, r'\mmpart=1 \frac{\mmpart=2 a\mmpart=1 }{b}\mmpart=0 +c')

    def test_escaped_braces_are_not_groups(self):
        self.assertEqual(tex_positions.marked(r'\P{open}{\left\{}x')[0], r'\mmpart=1 \left\{\mmpart=0 x')

    def test_a_bad_part_is_refused(self):
        for latex in (r'\P{a}{x}\P{a}{y}', r'\P{a}{x', r'\P{unmarked}{x}', r'\P{a}x{}'):
            with self.assertRaises(ValueError):
                tex_positions.marked(latex)

    def test_bounds_are_from_the_leftmost_ink_and_the_baseline(self):
        formulas = [{'id': 'pair', 'latex': r'\P{a}{a}\P{b}{b}+'}]
        table = 'formula\t0\nglyph\t1\t0.1\t-0.2\t0.5\t0.4\nglyph\t2\t0.6\t0\t0.9\t0.7\nrule\t2\t0.6\t0.8\t1.0\t0.9\nglyph\t0\t1.2\t0\t1.5\t0.5\n'
        self.assertEqual(tex_positions.positions(formulas, table), {'pair': {
            'unmarked': [1.1, 0.0, 1.4, 0.5], 'a': [0.0, -0.2, 0.4, 0.4], 'b': [0.5, 0.0, 0.9, 0.9]}})

    def test_a_part_that_tex_does_not_draw_is_an_error(self):
        with self.assertRaises(ValueError):
            tex_positions.positions([{'id': 'a', 'latex': r'\P{a}{a}'}], 'formula\t0\n')


if __name__ == '__main__':
    unittest.main()
