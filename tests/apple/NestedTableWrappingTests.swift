import CoreGraphics
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct NestedTableWrappingTests: MathTestCase {
    private let text = "<mtext>alpha beta gamma delta epsilon zeta eta theta</mtext>"

    private func table(_ content: String, neighbor: String = "", attributes: String = "") -> String {
        let second = neighbor.isEmpty ? "" : "<mtd>\(neighbor)</mtd>"
        return "<mtable \(attributes)><mtr><mtd>\(content)</mtd>\(second)</mtr></mtable>"
    }

    private func broken(_ body: String, width: CGFloat) throws -> MathLayout {
        try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black), maximumWidth: width)
    }

    private func assertInk(_ layout: MathLayout, _ message: String) throws {
        let bounds = try #require(ink(layout), Comment(rawValue: message))
        #expect(bounds.minX >= -0.5, Comment(rawValue: message))
        #expect(bounds.maxX <= layout.width + 0.5, Comment(rawValue: message))
        #expect(bounds.minY >= -layout.descent - 0.5, Comment(rawValue: message))
        #expect(bounds.maxY <= layout.ascent + 0.5, Comment(rawValue: message))
    }

    @Test("testNestedTablesNarrowAtAssignedCellWidth") @MainActor func testNestedTablesNarrowAtAssignedCellWidth() throws {
        let inner = table(text, attributes: "frame=\"solid\"")
        let bodies = [table(inner, neighbor: text),
                      table(table(inner, neighbor: "<mi>x</mi>"), neighbor: text),
                      table(inner + "<mo>+</mo>" + inner, neighbor: text),
                      table(inner, neighbor: table(text)),
                      table(inner + "<mspace linebreak=\"newline\"/>" + text, neighbor: text)]
        for body in bodies {
            let natural = try broken(body, width: .infinity)
            let minimum = try broken(body, width: 0)
            #expect(minimum.width < natural.width * 0.8, Comment(rawValue: body))
            #expect(height(minimum) > height(natural), Comment(rawValue: body))
            let intermediate = (natural.width + minimum.width) / 2
            for width in [natural.width, intermediate, minimum.widestUnbreakableWidth] {
                let fitted = try broken(body, width: width)
                #expect(fitted.width <= width + 0.001, Comment(rawValue: body))
                if width == intermediate { #expect(height(fitted) > height(natural), Comment(rawValue: body)) }
                try assertInk(fitted, body)
            }
        }
    }

    @Test("testNestedFramesLabelsAndForcedBreaksRecomputeOuterRows") @MainActor func testNestedFramesLabelsAndForcedBreaksRecomputeOuterRows() throws {
        let forced = "<mi>alpha</mi><mspace linebreak=\"newline\"/><mtext>beta gamma delta epsilon</mtext>"
        let labeled = "<mtable frame=\"dashed\" side=\"left\"><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd>\(text)</mtd><mtd>\(forced)</mtd></mlabeledtr></mtable>"
        let body = "<mtable frame=\"solid\" rowlines=\"solid\"><mtr><mtd>\(labeled)</mtd><mtd>\(text)</mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>"
        let natural = try broken(body, width: .infinity)
        let tiny = try broken(body, width: 0)
        for width in [natural.width, (natural.width + tiny.width) / 2, tiny.widestUnbreakableWidth] {
            let fitted = try broken(body, width: width)
            #expect(fitted.width <= width + 0.001)
            try assertInk(fitted, body)
        }
        #expect(height(tiny) > height(natural))
    }

    @Test("testGenuinelyUnbreakableNestedTableKeepsItsWidth") @MainActor func testGenuinelyUnbreakableNestedTableKeepsItsWidth() throws {
        let fixed = "<mspace width=\"120px\" height=\"20px\" mathbackground=\"red\"/>"
        let body = table(table(fixed, attributes: "frame=\"solid\""), neighbor: text)
        let fitted = try broken(body, width: 40)
        #expect(fitted.width > 120)
        #expect(fitted.widestUnbreakableWidth > 120)
        let exact = try broken(body, width: fitted.widestUnbreakableWidth)
        #expect(exact.width <= fitted.widestUnbreakableWidth + 0.001)
        try assertInk(fitted, body)
        try assertInk(exact, body)
    }

    @Test("testSharedTableChildrenRetainInputAndContextChecks") @MainActor func testSharedTableChildrenRetainInputAndContextChecks() throws {
        let shared = MathMLNode(name: "mtable", children: [
            MathMLNode(name: "mtr", children: [MathMLNode(name: "mtd", children: [
                MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mi", text: "y")])])])
        let oversized = MathMLNode(name: "math", children: Array(repeating: shared, count: 4_001))
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(oversized, style: MathStyle(fontSize: 20, color: black)) }
        let small = MathMLNode(name: "mstyle", attributes: ["mathsize": "10px"], children: [shared])
        let large = MathMLNode(name: "mstyle", attributes: ["mathsize": "30px"], children: [shared])
        // One table in two sizes of one formula is measured in each.
        func width(_ children: MathMLNode...) throws -> CGFloat {
            try innerBox(MathMLNode(name: "math", children: children), size: 20).width
        }
        #expect(try abs(width(large) - 3 * width(small)) <= 0.001)
        #expect(try abs(width(small, large) - 4 * width(small)) <= 0.001)
    }

    @Test("testNestedWrappingRetainsCompletePassBound") @MainActor func testNestedWrappingRetainsCompletePassBound() throws {
        var body = text
        for _ in 0..<5 { body = table(body, neighbor: text) }
        let root = try node(body)
        let fitted = try MathLayout(root, style: MathStyle(fontSize: 20, color: black), maximumWidth: 120)
        #expect(fitted.width <= max(120, fitted.widestUnbreakableWidth) + 0.001)
    }
}
