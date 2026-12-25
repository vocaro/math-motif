"""Tests of peer_chart.py's workload, statistics and chart; they time nothing."""
import re
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/layoutperformance'))
import peer_chart

NAMES = ['Math Motif', 'Math Motif, MathML', 'SwiftMath', *peer_chart.BROWSERS.values(),
         *(f'{library} in {browser}' for library in peer_chart.LIBRARIES for browser in peer_chart.BROWSERS.values())]


def record(times):
    """A record of two formulas, in which every renderer takes 1000 µs for each unless `times` says otherwise."""
    formulas = [{'id': name, 'title': name} for name in 'ab']
    results = {name: {f['id']: {'medianMicroseconds': times.get(name, 1000), 'p95Microseconds': 2000} for f in formulas} for name in NAMES}
    return {'host': {'chip': 'Chip <1>', 'macOS': '27.0 (A)'}, 'workload': {'formulas': formulas}, 'results': results}


class PeerChartTests(unittest.TestCase):
    def test_the_workload_has_both_forms_of_each_formula(self):
        formulas = peer_chart.workload()
        self.assertEqual(len({f['id'] for f in formulas}), len(formulas))
        for formula in formulas:
            root = ET.fromstring(formula['mathml'])
            self.assertEqual(root.tag, '{http://www.w3.org/1998/Math/MathML}math')
            self.assertEqual(root.get('display') == 'block', formula['display'])
            self.assertTrue(formula['latex'])

    def test_the_batches_of_all_processes_are_pooled(self):
        samples = [{'renderer': 'R', 'formula': 'f', 'width': 1, 'callsPerBatch': 2, 'microseconds': values}
                   for values in ([1, 2, 3], [5, 6, 100])]
        result = peer_chart.summarize(samples)['R']['f']
        self.assertEqual((result['medianMicroseconds'], result['p95Microseconds'], result['mostMicroseconds']), (4, 100, 100))
        self.assertEqual((result['runMedians'], result['batches']), ([2, 6], 6))

    def test_a_library_has_the_bar_of_its_fastest_browser(self):
        bars = dict(peer_chart.charted(record({'KaTeX in Safari': 10, 'MathJax CHTML in Firefox': 20})))
        self.assertEqual((bars['KaTeX in Safari'], bars['MathJax CHTML in Firefox']), (20, 40))
        self.assertEqual(len(bars), 7)

    def test_a_faster_peer_comes_first(self):
        self.assertEqual(peer_chart.charted(record({'Chrome': 1}))[0], ('Chrome, MathML', 2))

    def test_the_axis_starts_at_zero_and_holds_the_longest_bar(self):
        for greatest in (.7, 1, 2.48, 9.9, 130):
            step, end = peer_chart.scale(greatest)
            self.assertGreaterEqual(end, greatest)
            self.assertLessEqual(end / step, 5)
        drawing = peer_chart.chart(record({'SwiftMath': 2000}))
        ET.fromstring(drawing)
        ticks = re.findall(r'text-anchor="middle">([^<]*)<', drawing)
        self.assertEqual((ticks[0], ticks[-1]), ('0', 'milliseconds'))

    def test_bars_are_in_proportion_to_their_values(self):
        drawing = peer_chart.chart(record({'SwiftMath': 4000, 'Math Motif': 1000}))
        lengths = sorted(float(straight) + float(radius) for straight, radius in re.findall(r'<path d="M\d+ [\d.]+h([\d.]+)a([\d.]+)', drawing))
        self.assertAlmostEqual(lengths[-1] / lengths[0], 4, places=2)


if __name__ == '__main__':
    unittest.main()
