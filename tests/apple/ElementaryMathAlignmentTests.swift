import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    @Test("testAlignSetsTheBaseline") @MainActor func testAlignSetsTheBaseline() throws {
        func stack(_ align: String?) throws -> Drawing {
            try drawing("<mstack\(align.map { " align='\($0)'" } ?? "")><mn>12</mn><mn>34</mn><msline/><mn>56</mn></mstack>")
        }
        let plain = try stack(nil), tall = plain.box.height
        // As mtable's: the middle on the baseline by default and for center, or on the axis.
        for align in [nil, "baseline", "center", "nonsense"] {
            equal(try stack(align).box.ascent, tall / 2, align ?? "default")
            equal(try stack(align).box.descent, tall / 2, align ?? "default")
        }
        equal(try stack("axis").box.ascent, tall / 2 + constants.axisHeight * em); equal(try stack("axis").box.height, tall)
        equal(try stack("top").box.ascent, 0); equal(try stack("top").box.descent, tall)
        equal(try stack("bottom").box.ascent, tall); equal(try stack("bottom").box.descent, 0)
        // With a row number, that row: its baseline, top, bottom or middle. The line is row 3.
        for (align, row) in [("baseline 1", 0), ("baseline 2", 1), ("baseline 4", 2), ("baseline -1", 2),
                             ("baseline -4", 0), ("axis 2", 1), ("BASELINE 2", 1)] {
            equal(try stack(align).row(row)[0].origin.y, 0, align)
            equal(try stack(align).box.height, tall, align)
        }
        // A number that names no row is ignored, as mtable ignores one: the stack is aligned whole.
        for align in ["baseline 0", "baseline 5", "baseline 9", "baseline -5", "baseline -9", "axis 9", "center -9",
                      "baseline -9223372036854775808", "baseline 99999999999999999999"] {
            equal(try stack(align).box.ascent, try stack(String(align.split(separator: " ")[0])).box.ascent, align)
        }
        equal(try stack("top 9").box.ascent, 0); equal(try stack("bottom -9").box.ascent, tall)
        let pitch = plain.row(0)[0].origin.y - plain.row(1)[0].origin.y
        equal(try stack("top 2").box.ascent, pitch); equal(try stack("bottom 1").box.ascent, pitch)
        equal(try stack("center 1").box.ascent, pitch / 2)
        equal(try stack("top 1").box.ascent, 0)
        // In a formula, the row named shares the baseline of what is beside it.
        let beside = try layout("<mi>x</mi><mo>=</mo><mstack align='baseline 1'><mn>12</mn><mn>34</mn></mstack>")
        let centered = try layout("<mi>x</mi><mo>=</mo><mstack><mn>12</mn><mn>34</mn></mstack>")
        equal(height(beside), height(centered))
        #expect(beside.descent > centered.descent + 1)
        equal(beside.ascent, try stackBox("<mstack align='baseline 1'><mn>12</mn><mn>34</mn></mstack>").ascent)
        // A long division counts the rows of its stack, the result first where it is on top.
        let division = try drawing("<mlongdiv align='baseline 2'><mn>7</mn><mn>58</mn><mn>406</mn></mlongdiv>")
        equal(try division.glyph("four").origin.y, 0); equal(try division.glyph("seven").origin.y, 0)
        #expect(try division.glyph("eight").origin.y > 0)
        let german = try drawing("<mlongdiv align='baseline 1' longdivstyle=':right=right'><mn>7</mn><mn>58</mn><mn>406</mn>"
            + "<mn>35</mn></mlongdiv>")
        equal(try german.glyph("four").origin.y, 0); equal(try german.glyph("eight").origin.y, 0)
    }

    @Test("testStyleIsInherited") @MainActor func testStyleIsInherited() throws {
        let red = namedColor("red"), blue = namedColor("blue")
        let body = "<mstack mathcolor='red'><mscarries crossout='horizontalstrike'><mn>1</mn></mscarries><mn>23</mn>"
            + "<msrow mathcolor='blue'><mo>+</mo><mn>4</mn></msrow><msline/><msgroup mathsize='2em'><mn>5</mn></msgroup></mstack>"
        let colored = try drawing(body)
        for name in ["one", "two", "three", "five"] { #expect(try colored.glyph(name).color == red, Comment(rawValue: name)) }
        for name in ["plus", "four"] { #expect(try colored.glyph(name).color == blue, Comment(rawValue: name)) }
        #expect(colored.rules[0].color == red); #expect(colored.segments[0].color == red)
        equal(try colored.glyph("five").size, 2 * em); equal(try colored.glyph("four").size, em)
        let rows = (1...3).map { colored.row($0)[0].origin.y }
        #expect(rows[1] - rows[2] > rows[0] - rows[1], "a larger row takes more room")
        equal(try colored.glyph("five").right, try colored.glyph("four").right, "and still ends in the ones column")
        try assertCoversInk(body)
        // A number's own attributes reach each of its digits.
        let number = try drawing("<mstack><mn mathvariant='bold' mathcolor='blue'>12</mn><mn>12</mn></mstack>")
        #expect(number.row(0)[0].name != number.row(1)[0].name)
        #expect(number.row(0).map(\.color) == [blue, blue])
        let styled = try drawing("<mstack><msrow><mstyle mathcolor='blue'><mn>1</mn><mo>+</mo></mstyle><mn>2</mn></msrow></mstack>")
        #expect(styled.glyphs.map(\.color) == [blue, blue, black])
        #expect(styled.glyphs.map(\.name) == ["one", "plus", "two"], "an mstyle's children are the row's cells")
        // Division frames are drawn in the element's color.
        for style in Self.styles {
            let division = try drawing("<mlongdiv mathcolor='red' longdivstyle=\"\(style)\"><mn>7</mn><mn>58</mn><mn>406</mn></mlongdiv>")
            #expect(division.glyphs.allSatisfy { $0.color == red } && division.rules.allSatisfy { $0.color == red }
                && division.segments.allSatisfy { $0.color == red }, Comment(rawValue: style))
        }
    }

    @Test("testBackgrounds") @MainActor func testBackgrounds() throws {
        let yellow = namedColor("yellow"), red = namedColor("red")
        // The stack's own is the whole box, painted first by the engine like any element's.
        let whole = try drawing("<mstack mathbackground='yellow'><mn>12</mn><mn>345</mn></mstack>")
        #expect(whole.rules.count == 1)
        #expect(whole.rules[0].color == yellow)
        #expect(whole.rules[0].rect == CGRect(x: 0, y: -whole.box.descent, width: whole.box.width, height: whole.box.height))
        guard case .rect = whole.box.items[0] else { Issue.record("the background is behind the digits"); return }
        // A row's covers its cells for the height of the row; a number's, its digits.
        let rows = try drawing("<mstack><msrow mathbackground='yellow'><mn>6</mn><mo>+</mo><mn>12</mn></msrow>"
            + "<msrow><mn mathbackground='red'>34</mn><mn>5</mn></msrow></mstack>")
        #expect(rows.rules.map(\.color) == [yellow, red])
        let row = rows.rules[0].rect, number = rows.rules[1].rect
        equal(row.minX, try rows.glyph("six").origin.x); equal(row.maxX, try rows.glyph("two").right)
        equal(row.maxY, rows.box.ascent); equal(row.minY, number.maxY)
        equal(number.minX, try rows.glyph("three").origin.x); equal(number.maxX, try rows.glyph("four").right)
        equal(number.minY, -rows.box.descent)
        let carry = try drawing("<mstack><mscarries><mscarry mathbackground='red'><mn>1</mn></mscarry></mscarries><mn>5</mn></mstack>")
        #expect(carry.rules.map(\.color) == [red])
        #expect(carry.rules[0].rect.contains(try carry.glyph("one").ink))
    }

    /// `mathbackground` fills the box of the element it is on (3.1.10), and a group, a row of
    /// carries and a line have one each: the group's lines, the row's line, the line itself.
    @Test("testGroupsCarriesAndLinesHaveBackgrounds") @MainActor func testGroupsCarriesAndLinesHaveBackgrounds() throws {
        let yellow = namedColor("yellow"), red = namedColor("red")
        let blue = namedColor("blue")
        // A group's is behind its rows' own, from the top of its first row to the bottom of its last
        // and from the leftmost column of any of them to the rightmost: here the 3's and the 4's.
        let group = try drawing("<mstack><mn>12345</mn><msgroup mathbackground='yellow' position='1' shift='1'>"
            + "<msrow mathbackground='red'><mn>67</mn></msrow><msrow mathbackground='blue'><mn>8</mn></msrow></msgroup>"
            + "<mn>9</mn></mstack>")
        #expect(group.rules.map(\.color) == [yellow, red, blue])
        #expect(Array(order(group.box).prefix(3)) == ["rect", "rect", "rect"], "all behind the digits")
        var rect = group.rules[0].rect
        equal(rect.maxY, group.rules[1].rect.maxY); equal(rect.minY, group.rules[2].rect.minY)
        equal(rect.minX, try group.glyph("three").origin.x); equal(rect.maxX, try group.glyph("four").right)
        equal(group.rules[2].rect.maxX, try group.glyph("three").right)
        #expect(try rect.maxY < group.glyph("one").ink.minY)
        #expect(try rect.minY > group.glyph("nine").ink.maxY)
        // A group in a group is over it, and a line of the group counts with its overhangs.
        let nested = try drawing("<mstack><mn>12345</mn><msgroup mathbackground='yellow'><msgroup mathbackground='red'>"
            + "<mn>6</mn></msgroup><msline length='2' position='2' leftoverhang='0.5em'/></msgroup></mstack>")
        #expect(nested.rules.map(\.color) == [yellow, red, black])
        rect = nested.rules[0].rect
        equal(rect.minX, try nested.glyph("two").origin.x - 0.5 * em); equal(rect.minX, nested.rules[2].rect.minX)
        equal(rect.maxX, try nested.glyph("five").right)
        equal(rect.maxY, nested.rules[1].rect.maxY); equal(rect.minY, nested.rules[2].rect.minY)
        equal(nested.rules[1].rect.minX, try nested.glyph("six").origin.x)
        // So does a carry of the group that stands beside the first digit of a row.
        let borrowed = try drawing("<mstack><msgroup mathbackground='yellow'><mscarries location='w'><mn>1</mn><none/></mscarries>"
            + "<mn>34</mn></msgroup></mstack>")
        #expect(borrowed.rules.map(\.color) == [yellow])
        equal(borrowed.rules[0].rect.minX, try borrowed.glyph("one").origin.x)
        equal(borrowed.rules[0].rect.maxX, try borrowed.glyph("four").right)
        equal(borrowed.rules[0].rect.height, borrowed.box.height)
        // A group with nothing in it, or with rows of nothing, has no box to fill.
        #expect(try drawing("<mstack><mn>1</mn><msgroup mathbackground='yellow'/><msgroup mathbackground='yellow'><msrow/>"
            + "</msgroup></mstack>").rules.isEmpty)

        // A row of carries': its columns, an empty one too, for the height of its line above the digits.
        let above = try drawing("<mstack><mscarries mathbackground='yellow'><mn>1</mn><mn>1</mn><none/></mscarries><mn>678</mn></mstack>")
        #expect(above.rules.map(\.color) == [yellow])
        #expect(order(above.box).first == "rect")
        rect = above.rules[0].rect
        equal(rect.minX, try above.glyph("six").origin.x); equal(rect.maxX, try above.glyph("eight").right)
        equal(rect.maxY, above.box.ascent)
        #expect(try rect.minY > above.glyph("six").ink.maxY)
        for carry in above.all("one") { #expect(rect.contains(carry.ink)) }
        // Carries beside the digits have no line of their own. Each takes it along, behind its own.
        let beside = try drawing("<mstack><mscarries location='w' mathbackground='yellow'><mn>1</mn><none/>"
            + "<mscarry mathbackground='red'><mn>2</mn></mscarry></mscarries><mn>345</mn></mstack>")
        #expect(beside.rules.map(\.color) == [yellow, yellow, red])
        #expect(order(beside.box) == ["glyphs", "glyphs", "glyphs", "rect", "glyphs", "rect", "rect", "glyphs"])
        for (index, name) in ["one", "two"].enumerated() {
            let carry = try beside.glyph(name)
            equal(beside.rules[index].rect.minX, carry.origin.x, name); equal(beside.rules[index].rect.width, carry.advance, name)
            #expect(beside.rules[index].rect.insetBy(dx: -0.01, dy: -0.01).contains(carry.ink), Comment(rawValue: name))
        }
        #expect(beside.rules[1].rect == beside.rules[2].rect)
        equal(beside.rules[0].rect.maxX, try beside.glyph("three").origin.x)

        // A line's is the line, overhangs and all: behind it, for a color that lets it show.
        let line = try drawing("<mstack><mn>123</mn><msline length='2' leftoverhang='0.5em' mslinethickness='3px' mathbackground='yellow'/>"
            + "<mn>456</mn></mstack>")
        #expect(line.rules.map(\.color) == [yellow, black])
        #expect(line.rules[0].rect == line.rules[1].rect)
        equal(line.rules[0].rect.minX, try line.glyph("two").origin.x - 0.5 * em); equal(line.rules[0].rect.maxX, line.box.width)
        equal(line.rules[0].rect.height, 3)
        let clear = "<mstack><mn>123</mn><msline mathcolor='transparent' mathbackground='red' mslinethickness='3px'/><mn>456</mn></mstack>"
        let seen = try #require(inks(clear)[.red])
        #expect(try abs(seen.width - stackBox(clear).width) <= 0.5); #expect(abs(seen.height - 3) <= 0.5)
        #expect(try drawing("<mstack><mn>1</mn><msline mslinethickness='0' mathbackground='yellow'/></mstack>").rules.isEmpty)

        // In a division too, whether the result is a row of the dividend's stack or a stack of its own.
        for style in Self.styles {
            let division = try drawing("<mlongdiv longdivstyle=\"\(style)\"><mn>7</mn><msgroup mathbackground='yellow'><mn>58</mn>"
                + "</msgroup><mn>406</mn><msgroup position='1' mathbackground='red'><mn>35</mn><msline length='2'/></msgroup></mlongdiv>")
            let result = try #require(division.rules.first { $0.color == yellow }, Comment(rawValue: style)).rect
            let work = try #require(division.rules.first { $0.color == red }, Comment(rawValue: style)).rect
            #expect(result.contains(try division.glyph("eight").ink), Comment(rawValue: style))
            equal(result.maxX, try division.glyph("eight").right, style)
            #expect(work.contains(try division.glyph("three").ink), Comment(rawValue: style))
            equal(work.minX, try division.glyph("three").origin.x, style); equal(work.maxX, try division.glyph("zero").right, style)
        }
        // Outside a stack each is a stack of its own, whose box the engine fills once.
        for body in ["<msgroup mathbackground='yellow'><mn>1</mn></msgroup>", "<mscarries mathbackground='yellow'><mn>1</mn></mscarries>"] {
            #expect(try drawing(body).rules.map(\.color) == [yellow], Comment(rawValue: body))
        }
        #expect(try drawing("<msline length='2' mathbackground='yellow'/>").rules.map(\.color) == [yellow, black])
    }

    /// A sign wider than the digits it shares a column with overflows the column (3.6.1.2). The
    /// background of what it is in goes as far as it does, not to the edge of the column.
    @Test("testBackgroundsCoverWhatOverflowsAColumn") @MainActor func testBackgroundsCoverWhatOverflowsAColumn() throws {
        let yellow = namedColor("yellow")
        func background(_ body: String, sourceLocation: SourceLocation = #_sourceLocation) throws -> (rect: CGRect, drawn: Drawing) {
            let drawn = try drawing(body)
            #expect(drawn.rules.map(\.color) == [yellow], Comment(rawValue: body), sourceLocation: sourceLocation)
            try assertCoversInk(body, sourceLocation: sourceLocation)
            return (try #require(drawn.rules.first, Comment(rawValue: body), sourceLocation: sourceLocation).rect, drawn)
        }
        // A leading sign overflows the hundreds to the left, and its row's background with it.
        var (rect, sum) = try background("<mstack><mn>99</mn><msrow mathbackground='yellow'><mo>+</mo><mn>11</mn></msrow><mn>110</mn></mstack>")
        var plus = try sum.glyph("plus")
        #expect(plus.origin.x < sum.row(2)[0].origin.x - 1, "the sign does overflow")
        equal(rect.minX, plus.origin.x); equal(rect.maxX, sum.row(1)[2].right)
        #expect(rect.contains(plus.ink))
        // A trailing one, to the right.
        (rect, sum) = try background("<mstack stackalign='right'><mn>123</mn><msrow mathbackground='yellow'><mn>456</mn><mo>+</mo></msrow></mstack>")
        plus = try sum.glyph("plus")
        #expect(try plus.right > sum.glyph("three").right + 1)
        equal(rect.minX, try sum.glyph("four").origin.x); equal(rect.maxX, plus.right)
        #expect(rect.contains(plus.ink))
        // An mstyle's around the sign alone is the sign's box, and a number's beside it is still its digits'.
        (rect, sum) = try background("<mstack><mn>99</mn><msrow><mstyle mathbackground='yellow'><mo>+</mo></mstyle><mn>11</mn></msrow>"
            + "<mn>110</mn></mstack>")
        equal(rect.minX, try sum.glyph("plus").origin.x); equal(rect.maxX, try sum.glyph("plus").right)
        (rect, sum) = try background("<mstack><mn>99</mn><msrow><mo>+</mo><mn mathbackground='yellow'>11</mn></msrow><mn>110</mn></mstack>")
        equal(rect.minX, sum.row(1)[1].origin.x); equal(rect.maxX, sum.row(1)[2].right)
        // A group's follows its rows.
        (rect, sum) = try background("<mstack><msgroup mathbackground='yellow'><mn>99</mn><msrow><mo>+</mo><mn>11</mn></msrow></msgroup>"
            + "<mn>110</mn></mstack>")
        equal(rect.minX, try sum.glyph("plus").origin.x); equal(rect.maxX, sum.row(1)[2].right)
        // Carries wider than their column, where the spacing is a length and makes no room for them.
        (rect, sum) = try background("<mstack charspacing='0'><mscarries mathbackground='yellow'><mn>123</mn></mscarries><mn>4</mn></mstack>")
        #expect(try sum.glyph("one").origin.x < sum.glyph("four").origin.x - 1)
        equal(rect.minX, try sum.glyph("one").origin.x); equal(rect.maxX, try sum.glyph("three").right)
        // What is narrower than its column changes nothing: the column is still covered.
        (rect, sum) = try background("<mstack><msrow mathbackground='yellow'><mn>1,5</mn></msrow><mn>345</mn></mstack>")
        equal(rect.minX, try sum.glyph("three").origin.x); equal(rect.maxX, sum.box.width)
    }
}
