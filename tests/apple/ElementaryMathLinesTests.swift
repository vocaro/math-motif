import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    @Test("testLines") @MainActor func testLines() throws {
        func stack(_ line: String, _ attributes: String = "") throws -> Drawing {
            try drawing("<mstack\(attributes)><mn>12345</mn><msline\(line)/><mn>67890</mn></mstack>")
        }
        let plain = try stack("")
        let digits = plain.row(0), rule = plain.rules[0].rect
        let standard = constants.fractionRuleThickness * em
        // Length 0 spans the stack, whatever the position, between the two rows.
        equal(rule.minX, 0); equal(rule.width, plain.box.width); equal(rule.height, standard)
        #expect(rule.maxY < digits[0].ink.minY)
        #expect(rule.minY > plain.row(1)[0].ink.maxY)
        equal(try stack(" length='0' position='3'").rules[0].rect.width, plain.box.width)
        // A length is a number of that many digits: under the last two columns, then moved by position.
        var short = try stack(" length='2'").rules[0].rect
        equal(short.minX, digits[3].origin.x); equal(short.maxX, digits[4].right)
        equal(short.minY, rule.minY)
        short = try stack(" length='2' position='2'").rules[0].rect
        equal(short.minX, digits[1].origin.x); equal(short.maxX, digits[2].right)
        short = try stack(" length='2'", " stackalign='left'").rules[0].rect
        equal(short.minX, digits[0].origin.x); equal(short.maxX, digits[1].right)
        short = try stack(" length='3'", " stackalign='center'").rules[0].rect
        equal(short.minX, digits[1].origin.x); equal(short.maxX, digits[3].right)
        // Past the last column it makes the stack one empty column wider, as a digit there would.
        let past = try stack(" length='1' position='-1'")
        equal(past.rules[0].rect.minX, digits[4].right + (digits[1].origin.x - digits[0].right))
        equal(past.rules[0].rect.width, digits[0].advance)
        equal(past.box.width, plain.box.width + digits[1].origin.x - digits[0].origin.x)
        // Overhangs lengthen it on each side, and the box grows to cover them.
        short = try stack(" length='2' leftoverhang='0.5em' rightoverhang='3px'").rules[0].rect
        equal(short.minX, digits[3].origin.x - 0.5 * em); equal(short.maxX, digits[4].right + 3)
        let hanging = try stack(" leftoverhang='0.5em' rightoverhang='1em'")
        equal(hanging.rules[0].rect.width, plain.box.width + 1.5 * em)
        equal(hanging.box.width, plain.box.width + 1.5 * em)
        equal(try hanging.glyph("one").origin.x, 0.5 * em)
        equal(try stack(" length='2' leftoverhang='-0.2em'").rules[0].rect.minX, digits[3].origin.x + 0.2 * em)
        #expect(try stack(" length='1' leftoverhang='-5em'").rules.isEmpty, "a line has no negative length")
        // Thickness, with mfrac's keywords, grows downwards from the same top.
        let top = try stack("", " align='top'").rules[0].rect.maxY
        for (value, thickness) in [("thin", standard / 2), ("medium", standard), ("thick", standard * 2), ("3px", 3),
                                   ("0.2em", 0.2 * em), ("999em", em), ("nonsense", standard)] {
            let thick = try stack(" mslinethickness='\(value)'", " align='top'").rules[0].rect
            equal(thick.height, thickness, value); equal(thick.maxY, top, value)
        }
        #expect(try stack(" mslinethickness='0'").rules.isEmpty)
        equal(try stack(" mslinethickness='thick'").box.height, plain.box.height + standard, "rows move by the thickness alone")
        #expect(try stack(" mathcolor='red'").rules[0].color == namedColor("red"))
        // Two lines in a row stay apart.
        let double = try drawing("<mstack><mn>12</mn><msline/><msline/></mstack>")
        #expect(double.rules.count == 2)
        #expect(double.rules[0].rect.minY - double.rules[1].rect.maxY > standard)
    }

    /// A line with no length spans the stack (3.6.7.2). The stack is as wide as its rows, so the
    /// line goes on under a sign that overflows the first or the last column, as the line under
    /// a sum does on paper. Its overhangs are measured from those columns all the same.
    @Test("testALineAcrossTheStackReachesASignThatOverflows") @MainActor func testALineAcrossTheStackReachesASignThatOverflows() throws {
        func stack(_ line: String = "", sign: String = "<mo>+</mo>") throws -> Drawing {
            let body = "<mstack><mn>99</mn><msrow>\(sign)<mn>11</mn></msrow><msline\(line)/><mn>110</mn></mstack>"
            try assertCoversInk(body)
            return try drawing(body)
        }
        // "+11" over "110": the plus shares the hundreds with a digit, and overflows them to the left.
        let sum = try stack()
        let plus = try sum.glyph("plus"), total = sum.row(2)
        #expect(plus.origin.x < total[0].origin.x - 1, "the sign does overflow")
        equal(sum.rules[0].rect.minX, plus.origin.x); equal(sum.rules[0].rect.maxX, total[2].right)
        equal(sum.rules[0].rect.minX, 0); equal(sum.rules[0].rect.width, sum.box.width)
        // A trailing sign overflows to the right.
        func ending(_ line: String = "") throws -> Drawing {
            try drawing("<mstack stackalign='right'><mn>123</mn><msrow><mn>456</mn><mo>+</mo></msrow><msline\(line)/><mn>579</mn></mstack>")
        }
        let trailing = try ending()
        #expect(try trailing.glyph("plus").right > trailing.glyph("nine").right + 1)
        equal(trailing.rules[0].rect.minX, try trailing.glyph("four").origin.x)
        equal(trailing.rules[0].rect.maxX, try trailing.glyph("plus").right)
        // Every such line of a stack is the same, wherever the sign is.
        let lines = try drawing("<mstack><msline/><mn>99</mn><msrow><mo>+</mo><mn>11</mn></msrow><msline/><mn>110</mn><msline/></mstack>")
        #expect(lines.rules.count == 3)
        for rule in lines.rules { equal(rule.rect.minX, try lines.glyph("plus").origin.x); equal(rule.rect.width, sum.rules[0].rect.width) }
        // An overhang is past the column the line spans, not past the sign (3.6.7.2), and the line ends at
        // whichever is further out. So one no longer than the sign overflows changes nothing, nor does a negative one.
        let overflow = total[0].origin.x - plus.origin.x
        #expect(overflow > 0.2 * em); #expect(overflow < 0.5 * em - 1)
        for overhang in ["1px", "0.2em", "-0.2em"] {
            let under = try stack(" leftoverhang='\(overhang)'")
            equal(under.rules[0].rect.minX, try under.glyph("plus").origin.x, overhang)
            equal(under.rules[0].rect.maxX, under.row(2)[2].right, overhang)
        }
        equal(try ending(" rightoverhang='1px'").rules[0].rect.maxX, try trailing.glyph("plus").right)
        // A longer one is as long as it says: half an em left of the hundreds, which is past the sign.
        let hanging = try stack(" leftoverhang='0.5em' rightoverhang='3px'")
        equal(hanging.rules[0].rect.minX, hanging.row(2)[0].origin.x - 0.5 * em)
        #expect(try hanging.rules[0].rect.minX < hanging.glyph("plus").origin.x - 1)
        equal(hanging.rules[0].rect.maxX, hanging.row(2)[2].right + 3)
        equal(try ending(" rightoverhang='0.5em'").rules[0].rect.maxX, try trailing.glyph("nine").right + 0.5 * em)
        // With no sign to reach, a negative one shortens the line.
        let bare = try drawing("<mstack><mn>99</mn><msline leftoverhang='-0.2em'/><mn>11</mn></mstack>")
        equal(bare.rules[0].rect.minX, bare.row(1)[0].origin.x + 0.2 * em); equal(bare.rules[0].rect.maxX, bare.box.width)
        // A line with a length is a number of that many digits, and keeps to their columns and its overhangs.
        let counted = try stack(" length='3'")
        equal(counted.rules[0].rect.minX, counted.row(2)[0].origin.x); equal(counted.rules[0].rect.maxX, counted.row(2)[2].right)
        #expect(try counted.rules[0].rect.minX > counted.glyph("plus").origin.x + 1)
        let short = try stack(" length='3' leftoverhang='1px'")
        equal(short.rules[0].rect.minX, short.row(2)[0].origin.x - 1)
        // A sign with a column of its own overflows nothing, and carries have no width (3.6.1.1).
        let fitting = try stack(sign: "<mo>+</mo><none/>")
        equal(fitting.rules[0].rect.minX, try fitting.glyph("plus").origin.x); equal(fitting.rules[0].rect.width, fitting.box.width)
        let carried = try drawing("<mstack><mscarries location='w'><mn>1</mn><none/></mscarries><mn>34</mn><msline/></mstack>")
        #expect(try carried.glyph("one").origin.x < carried.glyph("three").origin.x - 1)
        equal(carried.rules[0].rect.minX, try carried.glyph("three").origin.x)
        equal(carried.rules[0].rect.maxX, try carried.glyph("four").right)

        // In a division the bar is part of the frame, which meets it where the columns end. A sign
        // in the work that overflows them moves a line of the work, not the bar.
        let rule = constants.fractionRuleThickness * em
        let us = try drawing("<mlongdiv><mn>7</mn><mn>58</mn><mn>406</mn><msrow><mo>-</mo><mn>35</mn></msrow><msline/></mlongdiv>")
        let minus = try us.glyph("uni2212"), hook = try #require(us.segments.first)
        #expect(try minus.origin.x < us.glyph("four").origin.x - 1)
        let bar = try #require(us.horizontals.max { $0.minY < $1.minY }), under = try #require(us.horizontals.min { $0.minY < $1.minY })
        equal(bar.minX, hook.from.x - rule / 2); equal(bar.maxX, try us.glyph("six").right)
        equal(under.minX, minus.origin.x); equal(under.maxX, bar.maxX)
        let chinese = try drawing("<mlongdiv longdivstyle='righttop' stackalign='right'><mn>7</mn><mn>58</mn><mn>406</mn>"
            + "<msrow><mn>35</mn><mo>-</mo></msrow><msline/></mlongdiv>")
        let corner = chinese.horizontals.sorted { $0.minY > $1.minY }
        #expect(corner.count == 3)
        equal(corner[0].maxX, corner[1].maxX, "the bar still ends where the line under the divisor does")
        equal(corner[0].minX, try chinese.glyph("four").origin.x)
        #expect(try chinese.glyph("uni2212").right > chinese.glyph("six").right + 1)
        equal(corner[2].minX, corner[0].minX); equal(corner[2].maxX, try chinese.glyph("uni2212").right)
    }

    /// The specification's repeating decimals (3.6.8.4): a line over or under some digits.
    @Test("testRepeatingDecimals") @MainActor func testRepeatingDecimals() throws {
        let last = try drawing("<mstack stackalign='right'><msline length='1'/><mn> 0.3333 </mn></mstack>")
        #expect(last.glyphs.count == 6)
        equal(last.rules[0].rect.minX, last.glyphs[5].origin.x); equal(last.rules[0].rect.maxX, last.glyphs[5].right)
        #expect(last.rules[0].rect.minY > last.glyphs[5].ink.maxY)
        let over = try drawing("<mstack stackalign='right'><msline length='6'/><mn> 0.142857 </mn></mstack>")
        equal(over.rules[0].rect.minX, try over.glyph("one").origin.x); equal(over.rules[0].rect.maxX, try over.glyph("seven").right)
        #expect(try over.rules[0].rect.minY > over.glyph("one").ink.maxY)
        let under = try drawing("<mstack stackalign='right'><mn> 0.142857 </mn><msline length='6'/></mstack>")
        equal(under.rules[0].rect.minX, try under.glyph("one").origin.x)
        #expect(try under.rules[0].rect.maxY < under.glyph("one").ink.minY)
    }
}
