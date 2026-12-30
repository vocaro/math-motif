import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    /// The specification's first example (3.6): 424 over + 33 over a line.
    @Test("testDigitsShareColumnsAndAlignRight") @MainActor func testDigitsShareColumnsAndAlignRight() throws {
        let sum = try drawing("<mstack><mn>424</mn><msrow><mo>+</mo><none/><mn>33</mn></msrow><msline/></mstack>")
        #expect(sum.row(0).map(\.name) == ["four", "two", "four"], "an mn gives a column to each digit")
        #expect(sum.row(1).map(\.name) == ["plus", "three", "three"])
        let top = sum.row(0), bottom = sum.row(1)
        // Tens and ones stand over each other, and both rows end at the right edge.
        equal(bottom[1].origin.x, top[1].origin.x)
        equal(bottom[2].origin.x, top[2].origin.x)
        equal(top[2].right, sum.box.width)
        equal(bottom[2].right, sum.box.width)
        // The sign is a column of its own, left of the hundreds that `none` leaves empty under the 4.
        equal(bottom[0].origin.x, 0)
        let gap = top[1].origin.x - top[0].right
        #expect(gap > 0)
        equal(top[0].origin.x - bottom[0].right, gap, "the same space between every two columns")
        equal(top[2].origin.x - top[1].origin.x, top[1].origin.x - top[0].origin.x)
        // Rows are a line apart, and the rule runs under all four columns below the last row.
        #expect(top[0].origin.y - bottom[0].origin.y > top[0].ink.height * 1.2)
        #expect(sum.rules.count == 1)
        equal(sum.rules[0].rect.minX, 0)
        equal(sum.rules[0].rect.width, sum.box.width)
        #expect(sum.rules[0].rect.maxY < bottom[1].ink.minY)
        // Without the none, the sign takes the hundreds column.
        let tight = try drawing("<mstack><mn>424</mn><msrow><mo>+</mo><mn>33</mn></msrow></mstack>")
        #expect(tight.box.width < sum.box.width)
        equal(try tight.glyph("plus").right, try tight.glyph("four").right)
        // Rows of digits are one pitch apart, whatever their digits.
        let rows = try drawing("<mstack><mn>111</mn><mn>1,000</mn><mn>888</mn></mstack>")
        equal(rows.row(0)[0].origin.y - rows.row(1)[0].origin.y, rows.row(1)[0].origin.y - rows.row(2)[0].origin.y)
    }

    @Test("testNumbersSplitIntoCharacters") @MainActor func testNumbersSplitIntoCharacters() throws {
        // Space around a number is no column, nor is the marker that stands for an mglyph in it.
        let marked = try drawing(MathMLNode(name: "mstack", children: [
            MathMLNode(name: "mn", text: " \n1\u{FFFC}2\t "), MathMLNode(name: "mn", text: "34"),
        ]))
        #expect(marked.glyphs.map(\.name) == ["one", "two", "three", "four"])
        equal(try marked.glyph("two").right, try marked.glyph("four").right)
        // A space inside one is a column, as narrow as a space unless a digit shares it.
        let grouped = try drawing("<mstack><mn>1 234</mn><mn>5 678</mn></mstack>")
        let pitch = try grouped.glyph("three").origin.x - grouped.glyph("two").origin.x
        let digit = try grouped.glyph("one").advance
        #expect(grouped.row(0).map(\.name) == ["one", "two", "three", "four"])
        let space = try grouped.glyph("two").origin.x - grouped.glyph("one").right - 2 * (pitch - digit)
        #expect(space > 2)
        #expect(space < digit - 2)
        let shared = try drawing("<mstack><mn>1 234</mn><mn>56789</mn></mstack>")
        equal(try shared.glyph("two").origin.x - shared.glyph("one").origin.x, 2 * pitch)
        // Every character is a column: signs, separators and letters too.
        let odd = try drawing("<mstack><mn>-1,5e3</mn></mstack>")
        #expect(odd.glyphs.count == 6)
        #expect(Set(odd.glyphs.map { ($0.origin.y * 100).rounded() }).count == 1)
        #expect(try drawing("<mstack><mn></mn><mn>  </mn></mstack>").glyphs.isEmpty)
    }

    @Test("testStackAlign") @MainActor func testStackAlign() throws {
        func rows(_ align: String?, _ numbers: [String] = ["1.25", "346", "78.9"]) throws -> Drawing {
            let attribute = align.map { " stackalign='\($0)'" } ?? ""
            return try drawing("<mstack\(attribute)>\(numbers.map { "<mn>\($0)</mn>" }.joined())</mstack>")
        }
        // On the decimal point, by default: the points, and the ones before them, share columns.
        // A number without one has it implied on its right.
        for align in [nil, "decimalpoint", "nonsense"] {
            let stack = try rows(align)
            equal(try stack.glyph("period", 0).origin.x, try stack.glyph("period", 1).origin.x)
            equal(try stack.glyph("one").origin.x, try stack.glyph("six").origin.x)
            equal(try stack.glyph("eight").origin.x, try stack.glyph("six").origin.x)
            equal(try stack.glyph("five").right, stack.box.width)
            equal(try stack.glyph("three").origin.x, 0)
        }
        let left = try rows("left")
        for name in ["one", "three", "seven"] { equal(try left.glyph(name).origin.x, 0, name) }
        let right = try rows("right")
        for name in ["five", "six", "nine"] { equal(try right.glyph(name).right, right.box.width, name) }
        #expect(try right.glyph("period", 0).origin.x < right.glyph("period", 1).origin.x)
        // Centered on the middle column, or the one right of the middle of an even count.
        let center = try rows("center", ["1", "234", "56", "7890"])
        for name in ["one", "six", "nine"] { equal(try center.glyph(name).origin.x, try center.glyph("three").origin.x, name) }
        // The specification's example with the operator on the right: no row needs padding.
        let dutch = try drawing("<mstack><mn>123</mn><msrow><mn>456</mn><mo>+</mo></msrow><msline/><mn>579</mn></mstack>")
        equal(try dutch.glyph("three").origin.x, try dutch.glyph("six").origin.x)
        equal(try dutch.glyph("nine").origin.x, try dutch.glyph("six").origin.x)
        #expect(try dutch.glyph("plus").origin.x >= dutch.glyph("six").right)
        equal(try dutch.glyph("plus").right, dutch.box.width)
        // The implied point follows the first number, even one written as an mn a digit.
        let digits = try drawing("<mstack><msrow><mn>4</mn><mn>2</mn><mn>5</mn></msrow>"
            + "<msrow><mo>+</mo><mstyle><mn>3</mn></mstyle><mn>6</mn><mo>=</mo><mn>9</mn></msrow></mstack>")
        equal(try digits.glyph("six").origin.x, try digits.glyph("five").origin.x)
        equal(try digits.glyph("three").origin.x, try digits.glyph("two").origin.x)
    }

    @Test("testDecimalPointCharacter") @MainActor func testDecimalPointCharacter() throws {
        // A comma is a column like any other until `decimalpoint` names it.
        let plain = try drawing("<mstack><mn>1,5</mn><mn>22</mn></mstack>")
        equal(try plain.glyph("five").origin.x, try plain.glyph("two", 1).origin.x)
        let comma = try drawing("<mstack decimalpoint=','><mn>1,5</mn><mn>22</mn></mstack>")
        equal(try comma.glyph("one").origin.x, try comma.glyph("two", 1).origin.x)
        equal(try comma.glyph("five").right, comma.box.width)
        let styled = try drawing("<mstack><msrow><mstyle decimalpoint=','><mn>1,5</mn></mstyle></msrow><mn>22</mn></mstack>")
        equal(try styled.glyph("one").origin.x, try styled.glyph("two", 1).origin.x)
        // With one named, the full stop is a column like any other.
        let stop = try drawing("<mstack decimalpoint=','><mn>1.5</mn><mn>22</mn></mstack>")
        equal(try stop.glyph("five").origin.x, try stop.glyph("two", 1).origin.x)
        // The specification's last example writes its numbers with the Arabic decimal separator.
        let arabic = try drawing("<mstack><mn>&#x664;&#x663;&#x665;&#x66B;&#x663;</mn><mn>&#x661;&#x663;&#x660;&#x666;</mn></mstack>")
        #expect(arabic.row(0).count == 5)
        #expect(arabic.row(1).count == 4)
        equal(arabic.row(0)[2].origin.x, arabic.row(1)[3].origin.x, "the ones share a column")
        // A point in an operator counts too, which is why the dotted repeating decimal is right-aligned.
        let dots = "<msrow><mo>.</mo><none/><none/><none/><none/><mo>.</mo></msrow><mn> 0.142857 </mn>"
        let repeating = try drawing("<mstack stackalign='right'>\(dots)</mstack>")
        equal(try repeating.glyph("period", 0).right, try repeating.glyph("one").right)
        equal(try repeating.glyph("period", 1).right, try repeating.glyph("seven").right)
        let pointed = try drawing("<mstack>\(dots)</mstack>")
        equal(try pointed.glyph("period", 0).origin.x, try pointed.glyph("period", 2).origin.x)
    }

    @Test("testCharAlign") @MainActor func testCharAlign() throws {
        // The comma is narrower than the 4 it shares a column with.
        func stack(_ align: String?) throws -> (comma: Glyph, four: Glyph) {
            let attribute = align.map { " charalign='\($0)'" } ?? ""
            let stack = try drawing("<mstack\(attribute)><mn>1,5</mn><mn>345</mn></mstack>")
            return (try stack.glyph("comma"), try stack.glyph("four"))
        }
        for align in [nil, "right", "nonsense"] {
            let (comma, four) = try stack(align)
            #expect(comma.advance < four.advance - 1)
            equal(comma.right, four.right)
        }
        let left = try stack("left")
        equal(left.comma.origin.x, left.four.origin.x)
        let center = try stack("center")
        equal(center.comma.middle, center.four.middle)
    }

    /// A sign is wider than a digit. It sizes a column of its own, but in a column of digits it
    /// overflows instead, away from its row, so the digits of the other rows keep their pitch.
    @Test("testWideSignsOverflowDigitColumns") @MainActor func testWideSignsOverflowDigitColumns() throws {
        let body = "<mstack><mn>99</mn><msrow><mo>+</mo><mn>11</mn></msrow><msline/><mn>110</mn></mstack>"
        let sum = try drawing(body)
        let total = sum.row(2), plus = try sum.glyph("plus")
        #expect(plus.advance > total[0].advance + 1)
        equal(total[2].origin.x - total[1].origin.x, total[1].origin.x - total[0].origin.x, "no gap after the hundreds")
        equal(plus.right, total[0].right, "a leading sign overflows to the left")
        equal(sum.rules[0].rect.minX, plus.origin.x, "and the line under the sum starts under it")
        equal(sum.rules[0].rect.maxX, total[2].right)
        #expect(sum.box.width > total[2].right - total[0].origin.x, "the box still covers the sign")
        try assertCoversInk(body)
        let trailing = try drawing("<mstack stackalign='right'><mn>123</mn><msrow><mn>456</mn><mo>+</mo></msrow></mstack>")
        let gap = try trailing.glyph("three").origin.x - trailing.glyph("two").right
        equal(try trailing.glyph("plus").origin.x, try trailing.glyph("three").origin.x, "a trailing sign, to the right")
        equal(try trailing.glyph("six").right + gap, try trailing.glyph("plus").origin.x)
        // Between cells, or alone in its row, it goes where charalign says.
        let alone = try drawing("<mstack charalign='left'><mn>1</mn><mo>+</mo></mstack>")
        equal(try alone.glyph("plus").origin.x, try alone.glyph("one").origin.x)
        let between = try drawing("<mstack stackalign='right'><mn>123</mn><msrow><mn>4</mn><mo>+</mo><mn>5</mn></msrow></mstack>")
        equal(try between.glyph("plus").right, try between.glyph("two").right)
    }

    @Test("testCharSpacing") @MainActor func testCharSpacing() throws {
        func stack(_ spacing: String?, carries: String = "") throws -> (gap: CGFloat, drawing: Drawing) {
            let attribute = spacing.map { " charspacing='\($0)'" } ?? ""
            let stack = try drawing("<mstack\(attribute)>\(carries)<mn>345</mn><mn>678</mn></mstack>")
            let three = try stack.glyph("three"), four = try stack.glyph("four")
            if carries.isEmpty { equal(stack.box.width, 3 * three.advance + 2 * (four.origin.x - three.right)) }
            return (four.origin.x - three.right, stack)
        }
        equal(try stack("tight").gap, 0)
        equal(try stack(nil).gap, 0.1 * em)
        equal(try stack("medium").gap, 0.1 * em)
        equal(try stack("loose").gap, 0.25 * em)
        equal(try stack("1em").gap, em)
        equal(try stack("7px").gap, 7)
        equal(try stack("-1em").gap, 0, "columns never overlap")
        equal(try stack("nonsense").gap, 0.1 * em)
        // A keyword makes room for a carry wider than its column; a length is what it says.
        let wide = "<mscarries><mn>12</mn><mn>12</mn><none/></mscarries>"
        let digit = try stack(nil).drawing.glyph("three").advance
        let carries = try stack(nil, carries: wide).drawing, one = try carries.glyph("one").advance
        let carry = try one + carries.glyph("two").advance
        #expect(carry > digit)
        equal(try stack("tight", carries: wide).gap, carry - digit)
        equal(try stack(nil, carries: wide).gap, 0.1 * em + carry - digit)
        equal(try stack("loose", carries: wide).gap, 0.25 * em + carry - digit)
        equal(try stack("0.1em", carries: wide).gap, 0.1 * em)
        // A carry beside a digit needs the whole gap.
        equal(try stack("tight", carries: "<mscarries location='w'><mn>1</mn><mn>1</mn><none/></mscarries>").gap, one)
    }

    @Test("testPositionAndShift") @MainActor func testPositionAndShift() throws {
        func stack(_ rows: String) throws -> Drawing { try drawing("<mstack>\(rows)</mstack>") }
        // Positive positions move a row towards the tens, by whole columns; negative ones away.
        let up = try stack("<mn>123</mn><msrow position='1'><mn>456</mn></msrow>")
        let pitch = try up.glyph("two").origin.x - up.glyph("one").origin.x
        equal(try up.glyph("six").origin.x, try up.glyph("two").origin.x)
        equal(try up.glyph("four").origin.x, try up.glyph("one").origin.x - pitch)
        equal(up.box.width, 3 * pitch + (try up.glyph("one").advance))
        let down = try stack("<mn>123</mn><msrow position='-2'><mn>456</mn></msrow>")
        equal(try down.glyph("four").origin.x, try down.glyph("three").origin.x)
        // A group moves all its rows, and `shift` moves each one further than the one before.
        let group = try stack("<mn>123</mn><msgroup position='1'><mn>456</mn><mn>789</mn></msgroup>")
        equal(try group.glyph("six").origin.x, try group.glyph("two").origin.x)
        equal(try group.glyph("nine").origin.x, try group.glyph("two").origin.x)
        let shifted = try stack("<msgroup shift='1'><mn>123</mn><mn>456</mn><mn>789</mn></msgroup>")
        equal(try shifted.glyph("six").origin.x, try shifted.glyph("two").origin.x)
        equal(try shifted.glyph("nine").origin.x, try shifted.glyph("one").origin.x)
        // Nested groups add up, as in the specification's long division: 2 − 1 − 1 = 0.
        let nested = try stack("<mn>123</mn><msgroup position='2' shift='-1'><mn>4</mn>"
            + "<msgroup position='-1'><mn>5</mn></msgroup></msgroup>")
        equal(try nested.glyph("four").origin.x, try nested.glyph("one").origin.x)
        equal(try nested.glyph("five").origin.x, try nested.glyph("three").origin.x)
        // The decimal point is a column to count when moving past it.
        let point = try stack("<mn>1.0</mn><msrow position='-2'><mn>9</mn></msrow>")
        equal(try point.glyph("nine").origin.x, try point.glyph("zero").origin.x)
    }

    /// The specification's multiplications (3.6.8.2).
    @Test("testMultiplication") @MainActor func testMultiplication() throws {
        let simple = "<mstack><msgroup><mn>123</mn><msrow><mo>&#xD7;</mo><mn>321</mn></msrow></msgroup><msline/>"
            + "<msgroup shift='1'><mn>123</mn><mn>246</mn><mn>369</mn></msgroup><msline/></mstack>"
        let product = try drawing(simple)
        #expect((0..<5).map { product.row($0).map(\.name).joined(separator: " ") } == ["one two three", "multiply three two one", "one two three", "two four six", "three six nine"])
        let pitch = product.row(0)[1].origin.x - product.row(0)[0].origin.x
        equal(product.row(2)[2].right, product.box.width)
        equal(product.row(3)[2].right, product.box.width - pitch)
        equal(product.row(4)[2].right, product.box.width - 2 * pitch)
        equal(product.row(4)[0].origin.x, 0)
        equal(product.row(4)[2].origin.x - product.row(4)[1].origin.x, pitch, "the sign above leaves no gap in 369")
        #expect(product.rules.count == 2)
        for rule in product.rules { equal(rule.rect.width, product.box.width) }
        try assertCoversInk(simple)

        let carried = "<mstack><mscarries><mn>1</mn><mn>1</mn><none/></mscarries>"
            + "<mscarries><mn>1</mn><mn>1</mn><none/></mscarries>"
            + "<mn>1,234</mn><msrow><mo>&#xD7;</mo><mn>4,321</mn></msrow><msline/>"
            + "<mscarries position='2'><mn>1</mn><none/><mn>1</mn><mn>1</mn><mn>1</mn><none/><mn>1</mn></mscarries>"
            + "<msgroup shift='1'><mn>1,234</mn><mn>24,68</mn><mn>370,2</mn><msrow position='1'><mn>4,936</mn></msrow></msgroup>"
            + "<msline/><mn>5,332,114</mn></mstack>"
        let long = try drawing(carried)
        // The author's commas fall in the same two columns in every row, which stay comma-wide.
        let commas = long.all("comma")
        #expect(commas.count == 8)
        #expect(Set(commas.map { ($0.origin.x * 100).rounded() }).count == 2)
        let total = long.glyphs.filter { $0.origin.y == long.glyphs.map(\.origin.y).min() }
        #expect(total.map(\.name).joined() == "fivecommathreethreetwocommaoneonefour")
        equal(total[2].origin.x - total[1].right, total[4].origin.x - total[3].right)
        #expect(total[2].origin.x - total[0].origin.x < 2 * (total[3].origin.x - total[2].origin.x) - 1)
        // Two rows of carries over the first factor, and a row of five over the partial products.
        let carries = long.glyphs.filter { $0.size < em }
        #expect(carries.count == 9)
        #expect(Set(carries.map { ($0.origin.y * 100).rounded() }).count == 3)
        equal(carries[0].middle, try long.glyph("two").middle, "over the hundreds of 1,234")
        equal(carries[2].middle, carries[0].middle)
        #expect(carries[0].origin.y > carries[2].ink.maxY)
        equal(carries[8].middle, total[6].middle, "with position 2, the last carry is over the hundreds")
        equal(carries[4].middle, total[0].middle, "and the first over the millions")
        try assertCoversInk(carried)
    }
}
