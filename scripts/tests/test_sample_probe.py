import importlib.util
from pathlib import Path
import sys
import unittest

TOOLS = Path(__file__).resolve().parents[2] / "tools/layoutperformance"
sys.path.insert(0, str(TOOLS))
spec = importlib.util.spec_from_file_location("sample_probe", TOOLS / "sample_probe.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)
sys.path.pop(0)

REPORT = """Analysis of sampling PackageProbe
Call graph:
    100 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)
    + 100 start  (in dyld) + 1  [0x1]
    +   100 loop(_:seconds:)  (in PackageProbe) + 4  [0x2]
    +     70 MathLayout.init(_:style:)  (in PackageProbe) + 4  [0x3]
    +     ! 50 math_motif::text::shape::h0123456789abcdef  (in PackageProbe) + 4  [0x4]
    +     ! : 30 _free  (in libsystem_malloc.dylib) + 4  [0x5]
    +     ! 20 math_motif::text::shape::hfedcba9876543210  (in PackageProbe) + 8  [0x6]
    +     20 MathLayout.draw(in:baselineOrigin:)  (in PackageProbe) + 4  [0x7]
    +     | 20 CTFontDrawGlyphs  (in CoreText) + 4  [0x8]
    +     10 clock_gettime  (in libsystem_c.dylib) + 4  [0x9]

Total number in stack (recursive counted multiple, when >=5):
"""


class SampleProbeTests(unittest.TestCase):
    def test_a_stack_has_the_samples_that_nothing_below_it_has(self):
        stacks = [(frames[-1][0], count) for frames, count in probe.stacks(REPORT)]
        self.assertEqual(stacks, [("_free", 30), ("math_motif::text::shape", 20), ("math_motif::text::shape", 20),
                                  ("CTFontDrawGlyphs", 20), ("clock_gettime", 10)])

    def test_the_ranking_leaves_out_what_is_in_no_stage(self):
        ranking = probe.rank(probe.stacks(REPORT), "PackageProbe")
        self.assertEqual(ranking["samples"], 90)
        self.assertEqual(ranking["stages"], {"layout": 70, "draw": 20})
        self.assertEqual(ranking["inclusive"]["math_motif::text::shape"], 70)
        self.assertEqual(ranking["innermost"], {"math_motif::text::shape > _free": 30, "math_motif::text::shape > itself": 40,
                                                "MathLayout.draw(in:baselineOrigin:) > CTFontDrawGlyphs": 20})
        self.assertEqual(ranking["leaves"]["_free (libsystem_malloc.dylib)"], 30)


if __name__ == "__main__":
    unittest.main()
