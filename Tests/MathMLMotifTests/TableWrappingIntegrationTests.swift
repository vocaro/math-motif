import CoreGraphics
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableWrappingIntegrationTests: MathTestCase {
    private let text = "<mtext>alpha beta gamma delta epsilon zeta eta theta</mtext>"

    private func fitted(_ body: String, width: CGFloat = .infinity) throws -> MathLayout {
        try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black), maximumWidth: width)
    }

    private func assertContainsInk(_ layout: MathLayout) throws {
        let bounds = try #require(ink(layout))
        #expect(bounds.minX >= -0.5)
        #expect(bounds.maxX <= layout.width + 0.5)
        #expect(bounds.minY >= -layout.descent - 0.5)
        #expect(bounds.maxY <= layout.ascent + 0.5)
    }

    @Test("testGroupedPhantomsKeepGeometryWithoutRevealingTheirInk") @MainActor func testGroupedPhantomsKeepGeometryWithoutRevealingTheirInk() throws {
        let number = "<maligngroup/><mn mathcolor='red'>1.25</mn>"
        func table(_ first: String) -> String {
            "<mtable frame='solid' groupalign='{decimalpoint}'><mtr><mtd>\(first)</mtd></mtr>"
                + "<mtr><mtd><maligngroup/><mn mathcolor='lime'>12.5</mn></mtd></mtr></mtable>"
        }
        let visible = try fitted(table(number))
        let hidden = try fitted(table("<mphantom>\(number)</mphantom>"))
        #expect(abs(hidden.width - visible.width) <= 0.001)
        #expect(abs(hidden.ascent - visible.ascent) <= 0.001)
        #expect(abs(hidden.descent - visible.descent) <= 0.001)
        #expect(Rendering(visible).bounds(.red) != nil)
        #expect(Rendering(hidden).bounds(.red) == nil, "aligning groups must preserve phantom visibility")
        #expect(Rendering(hidden).bounds(.green) != nil)
    }

    @Test("testNestedTablesNarrowThroughDefaultPaddingAndPhantomRows") @MainActor func testNestedTablesNarrowThroughDefaultPaddingAndPhantomRows() throws {
        let inner = "<mtable frame='solid'><mtr><mtd>\(text)</mtd></mtr></mtable>"
        func table(_ content: String) -> String {
            "<mtable frame='dashed' rowalign='top'><mtr><mtd columnspan='2'>\(content)</mtd><mtd>\(text)</mtd></mtr>"
                + "<mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd><mtd><mi>z</mi></mtd></mtr></mtable>"
        }
        let natural = try fitted(table(inner))
        let minimum = try fitted(table(inner), width: 0)
        for width in [(natural.width + minimum.width) / 2, minimum.widestUnbreakableWidth] {
            let visible = try fitted(table(inner), width: width)
            for wrapper in ["mpadded", "mphantom"] {
                let result = try fitted(table("<\(wrapper)>\(inner)</\(wrapper)>"), width: width)
                #expect(result.width <= width + 0.001)
                #expect(abs(result.width - visible.width) <= 0.001)
                #expect(abs(height(result) - height(visible)) <= 0.001)
                try assertContainsInk(result)
            }
        }
    }

    @Test("testDecoratedCellsReproduceTheirFeasibleWidthAfterWrapping") @MainActor func testDecoratedCellsReproduceTheirFeasibleWidthAfterWrapping() throws {
        let content = text + "<mspace linebreak='newline'/>" + text
        for (opening, closing) in [("merror", "merror"), ("mrow mathbackground='blue'", "mrow")] {
            let body = "<mtable frame='solid' rowalign='bottom'><mtr><mtd><\(opening)>\(content)</\(closing)></mtd>"
                + "<mtd>\(text)</mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>"
            let natural = try fitted(body)
            let minimum = try fitted(body, width: 0)
            #expect(minimum.width < natural.width)
            let exact = try fitted(body, width: minimum.widestUnbreakableWidth)
            #expect(exact.width <= minimum.widestUnbreakableWidth + 0.001)
            #expect(height(exact) > height(natural))
            #expect(exact.rows.count == 1, "the table remains one outer row")
            try assertContainsInk(exact)
            let drawn = Rendering(exact)
            #expect(drawn.bounds(closing == "merror" ? .red : .blue) != nil, "decoration remains intact")
        }
    }
}
