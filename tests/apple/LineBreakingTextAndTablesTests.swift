import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension LineBreakingTests {
    @Test("testLongTextWrapsAtItsSpaces") @MainActor func testLongTextWrapsAtItsSpaces() throws {
        let sentence = "the future value of the account after ten years of compound interest"
        let body = "<mtext>\(sentence)</mtext>"
        let whole = try width(body)
        let space = try width("<mtext>a b</mtext>") - (try width("<mtext>a</mtext>")) - (try width("<mtext>b</mtext>"))
        #expect(space > 2)
        for limit in [whole * 0.7, 200, 120] {
            let layout = try broken(body, width: limit)
            #expect(layout.rows.count > 1)
            for row in layout.rows { #expect(row.origin.x + row.width <= limit + 0.001) }
            // The rows hold all of the text but the space each break replaced.
            // (and a hair where a row's last letter leans past its advance).
            #expect(abs((layout.rows.reduce(0) { $0 + $1.width } + CGFloat(layout.rows.count - 1) * space) - whole) <= 1.5)
        }
        // Each row is the words it holds, measured as text.
        let two = try broken("<mtext>alpha beta gamma delta</mtext>", width: try width("<mtext>alpha beta gamma</mtext>") + 1)
        assertWidths(two, [try width("<mtext>alpha beta gamma</mtext>"), try width("<mtext>delta</mtext>")])
        // A word wider than the line overflows alone, and is what cannot break.
        let narrow = try broken(body, width: 30)
        #expect(narrow.rows.count == sentence.split(separator: " ").count)
        #expect(try abs(narrow.widestUnbreakableWidth - width("<mtext>compound</mtext>")) <= 0.6)
        #expect(try abs(broken(body).widestUnbreakableWidth - narrow.widestUnbreakableWidth) <= 0.001, "whatever the width")
        // Text among operators: the relation is the better place, the text's spaces the next.
        let mixed = "<mtext>the future value</mtext>" + red("=") + "<mtext>the principal and its growth</mtext>"
        var layout = try broken(mixed, width: try width(mixed) - 1)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red), "an operator that is first after an mtext is still the relation it is")
        layout = try broken(mixed, width: try width("<mtext>the future</mtext>") + 1)
        #expect(layout.rows.count > 4)
        for row in layout.rows { #expect(try row.origin.x + row.width <= width("<mtext>the future</mtext>") + 1.001) }
        // A no-break space keeps its words together, and so does `linebreak="nobreak"` above the text.
        #expect(try broken("<mtext>alpha\u{A0}beta gamma</mtext>", width: 0).rows.count == 2)
        #expect(try broken("<mstyle linebreak=\"nobreak\"><mtext>alpha beta gamma</mtext></mstyle>", width: 0).rows.count == 1)
        // RTL breaks consume logical words in order; each selected line resolves its visual order.
        #expect(try broken("<mtext>שלום עולם טוב</mtext>", width: 0).rows.count == 3)
        // Other tokens do not break at spaces.
        #expect(try broken("<mi>alpha beta</mi><mn>1 000 000</mn><ms>a b</ms>", width: 0).rows.count == 1)
    }

    @Test("testTableCellsWrap") @MainActor func testTableCellsWrap() throws {
        let cases = "<mtable columnalign=\"left left\"><mtr><mtd><msup><mi>x</mi><mn>2</mn></msup></mtd>"
            + "<mtd><mtext>if x is greater than or equal to zero</mtext></mtd></mtr>"
            + "<mtr><mtd><mrow><mo>−</mo><mi>x</mi></mrow></mtd><mtd><mtext>otherwise, when it is negative</mtext></mtd></mtr></mtable>"
        let natural = try broken(cases, display: true)
        #expect(natural.rows.count == 1)
        for limit in [natural.width - 1, natural.width * 0.75, natural.width * 0.5] {
            let layout = try broken(cases, width: limit, display: true)
            #expect(layout.rows.count == 1, "a table is one unit: it narrows, its cells wrap")
            #expect(layout.width <= limit + 0.001)
            #expect(layout.widestUnbreakableWidth <= limit + 0.001)
            #expect(height(layout) > height(natural) + em * 0.8, "wrapped cells are taller")
            let ink = try #require(ink(layout))
            #expect(ink.maxX <= limit + 0.5)
            #expect(ink.maxX > limit * 0.6, "the columns take the room there is")
        }
        // Narrower than its words allow, it is as narrow as they do, and says so.
        let least = try broken(cases, width: 20, display: true)
        #expect(least.rows.count == 1)
        #expect(least.width > 20)
        #expect(abs(least.widestUnbreakableWidth - least.width) <= 0.001)
        #expect(least.width < natural.width / 2)
        #expect(try abs(broken(cases, width: least.width, display: true).width - least.width) <= 0.01)
        // Beside its brace, the table narrows to leave room for it rather than move to a row of its own.
        let function = "<mi>f</mi><mo>\u{2061}</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mo>=</mo><mrow><mo>{</mo>\(cases)</mrow>"
        let unbroken = try broken(function, display: true)
        for limit in [unbroken.width - 1, unbroken.width * 0.8] {
            let layout = try broken(function, width: limit, display: true)
            #expect(layout.rows.count == 1, "\(limit)")
            #expect(layout.width <= limit + 0.001)
        }
        // When even that is too little, the row breaks before the relation and the table fills the line.
        let narrow = try broken(function, width: least.width + 45, display: true)
        #expect(narrow.rows.count == 2)
        for row in narrow.rows { #expect(row.origin.x + row.width <= least.width + 45.001) }
        // Cells of operators wrap at their operators, each column to its own width.
        let aligned = "<mtable columnalign=\"right left\"><mtr><mtd><mi>y</mi></mtd><mtd>" + mo("=") + sum(names) + "</mtd></mtr>"
            + "<mtr><mtd><mi>z</mi></mtd><mtd><mo>=</mo><mn>1</mn></mtd></mtr></mtable>"
        let wide = try broken(aligned, display: true)
        let wrapped = try broken(aligned, width: wide.width / 2, display: true)
        #expect(wrapped.rows.count == 1)
        #expect(wrapped.width <= wide.width / 2 + 0.001)
        #expect(height(wrapped) > height(wide) + em)
        // A table that fits is untouched, and so is one laid out with no width.
        #expect(try broken(cases, width: natural.width, display: true).width == natural.width)
        #expect(try broken(cases, width: natural.width + 50, display: true).descent == natural.descent)
        // A forced break in a cell stacks it, whatever the width.
        let stacked = try broken("<mtable><mtr><mtd><mi>alpha</mi><mspace linebreak=\"newline\"/><mi>beta</mi></mtd><mtd><mi>x</mi></mtd></mtr></mtable>")
        let flat = try broken("<mtable><mtr><mtd><mi>alpha</mi><mi>beta</mi></mtd><mtd><mi>x</mi></mtd></mtr></mtable>")
        #expect(height(stacked) > height(flat) + em * 0.8)
        #expect(stacked.width < flat.width - 10)
    }

    @Test("testFractionsRadicalsAndEnclosuresWrapTheirContent") @MainActor func testFractionsRadicalsAndEnclosuresWrapTheirContent() throws {
        let long = sum(names)
        for (body, name) in [
            ("<mfrac><mrow>\(long)</mrow><mn>2</mn></mfrac>", "numerator"),
            ("<mfrac><mn>1</mn><mrow>\(long)</mrow></mfrac>", "denominator"),
            ("<msqrt>\(long)</msqrt>", "radicand"),
            ("<mroot><mrow>\(long)</mrow><mn>3</mn></mroot>", "root"),
            ("<menclose notation=\"box\">\(long)</menclose>", "enclosure"),
        ] {
            let natural = try broken(body, display: true)
            for limit in [natural.width - 1, natural.width / 2] {
                let layout = try broken(body, width: limit, display: true)
                #expect(layout.rows.count == 1, Comment(rawValue: name))
                #expect(layout.width <= limit + 0.001, Comment(rawValue: name))
                #expect(height(layout) > height(natural) + em * 0.8, Comment(rawValue: name))
                let ink = try #require(ink(layout))
                #expect(ink.maxX <= layout.width + 0.5, Comment(rawValue: name))
                #expect(ink.maxY <= layout.ascent + 0.5, Comment(rawValue: name))
                #expect(ink.minY >= -layout.descent - 0.5, Comment(rawValue: name))
            }
            #expect(try broken(body, width: natural.width, display: true).descent == natural.descent, Comment(rawValue: name))
        }
        // Beside other terms the fraction narrows as far as its row needs.
        let body = "<mi>y</mi><mo>=</mo><mfrac><mrow>\(long)</mrow><mn>2</mn></mfrac><mo>+</mo><mn>1</mn>"
        let layout = try broken(body, width: 200, display: true)
        for row in layout.rows { #expect(row.origin.x + row.width <= 200.001) }
        #expect(layout.widestUnbreakableWidth <= 200.001)
        // Where the row can break instead, it does: the fraction is whole on the row after the relation.
        let fraction = "<mfrac><mrow>\(sum(Array(names.prefix(4))))</mrow><mn>2</mn></mfrac>"
        let unbroken = try broken(mi("y") + mo("=") + fraction, display: true)
        let equation = try broken(mi("y") + mo("=") + fraction, width: unbroken.width - 5, display: true)
        #expect(equation.rows.count == 2)
        #expect(try abs(equation.rows[1].ascent - broken(fraction, display: true).ascent) <= 0.01)
        // A forced break inside one stacks its lines whatever the width.
        let forced = try broken("<mfrac><mrow><mi>alpha</mi><mo linebreak=\"newline\">+</mo><mi>beta</mi></mrow><mn>2</mn></mfrac>", display: true)
        let whole = try broken("<mfrac><mrow><mi>alpha</mi><mo>+</mo><mi>beta</mi></mrow><mn>2</mn></mfrac>", display: true)
        #expect(forced.rows.count == 1)
        #expect(forced.ascent > whole.ascent + em * 0.8)
        #expect(forced.width < whole.width - 20)
    }

    @Test("testWhatIsNotARowIsOneUnit") @MainActor func testWhatIsNotARowIsOneUnit() throws {
        let inner = sum(Array(names.prefix(4)))
        let natural = try width(inner)
        // Fractions, radicals and tables retain their own internal layout as one host unit.
        for body in [
            "<mfrac><mi>a</mi><mi>b</mi></mfrac>",
            "<msqrt>\(inner)</msqrt>",
            "<mtable><mtr><mtd><mi>a</mi></mtd></mtr></mtable>",
        ] {
            #expect(try broken(body, width: 0).rows.count == 1, Comment(rawValue: body))
        }
        let phantom = try broken("<mphantom>\(inner)</mphantom>", width: 0)
        #expect(phantom.rows.count == 4)
        #expect(phantom.width < natural)
        #expect(ink(phantom) == nil, "and a phantom still draws nothing")
        // The same row bare breaks at every operator.
        #expect(try broken(mi("x") + mo("=") + "<mrow>\(inner)</mrow>" + mo("+") + mi("y"), width: 0).rows.count == 6)
    }
}
