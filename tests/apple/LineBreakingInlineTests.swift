import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension LineBreakingTests {
    @Test("testFirstRowMaximumWidth") @MainActor func testFirstRowMaximumWidth() throws {
        let body = mi("y") + mo("=") + sum(names)
        let whole = try width(body)
        // The first row fits what is left of the text line, the rest fit the full width.
        let layout = try broken(body, width: 200, first: 80)
        #expect(layout.rows.count > 2)
        #expect(layout.rows[0].width <= 80.001)
        for row in layout.rows.dropFirst() { #expect(row.width <= 200.001) }
        #expect(layout.rows.dropFirst().map(\.width).max()! > 100, "later rows use the full line")
        #expect(layout.rows.map(\.origin.x) == [CGFloat](repeating: 0, count: layout.rows.count), "inline rows do not indent")
        let even = try broken(body, width: 200)
        #expect(even.rows[0].width > 100)
        // It bounds only the first row, even when the formula would fit one full line.
        let short = try broken(body, width: whole + 10, first: 60)
        #expect(short.rows.count == 2)
        #expect(short.rows[0].width <= 60.001)
        // With room for everything it changes nothing.
        #expect(try broken(body, width: whole + 10, first: whole + 5).rows.count == 1)
        // Too little for even the first unit: that unit overflows the first row, for the host to see.
        let none = try broken(mi("alpha") + mo("+") + mi("beta"), width: 200, first: 5)
        #expect(none.rows.count == 2)
        assertWidths(none, [try width(mi("alpha")), try width(mo("+")) + medium + (try width(mi("beta")))])
        #expect(none.rows[0].width > 5)
        // The rows are fragments a host draws where it likes: each alone draws what the layout draws there.
        for row in layout.rows {
            let alone = try #require(ink(row))
            #expect(alone.width > row.width * 0.8)
        }
    }

    @Test("testAxisHeightAndWidestUnbreakableWidth") @MainActor func testAxisHeightAndWidestUnbreakableWidth() throws {
        let constants = FontConstants.named(nil)
        for size in [10, 17, 24] as [CGFloat] {
            let layout = try MathLayout(node(mi("x")), style: MathStyle(fontSize: size, color: black))
            #expect(layout.axisHeight == constants.axisHeight * size)
        }
        // A fraction's rule is on the axis the layout reports.
        let fraction = try broken("<mfrac><mi>a</mi><mi>b</mi></mfrac>", display: true)
        #expect(abs(((fraction.ascent - fraction.descent) / 2) - fraction.axisHeight) <= 3)
        // The widest unit that cannot break: here the fraction, with the operator it starts a row with.
        let body = mi("y") + mo("=") + mi("alpha") + mo("+") + "<mfrac><mrow>" + sum(Array(names.prefix(3))) + "</mrow><mn>2</mn></mfrac>"
            + mo("+") + mi("beta")
        let unit = try width(mo("+")) + medium + (try width("<mfrac><mrow>" + sum(Array(names.prefix(3))) + "</mrow><mn>2</mn></mfrac>"))
        let free = try broken(body)
        #expect(free.rows.count == 1)
        #expect(abs(free.widestUnbreakableWidth - unit) <= 0.01)
        #expect(free.widestUnbreakableWidth < free.width)
        // At exactly that width no row overflows; any narrower, one does, and the layout says so without throwing.
        let exact = try broken(body, width: unit)
        for row in exact.rows { #expect(row.origin.x + row.width <= unit + 0.001) }
        #expect(abs(exact.widestUnbreakableWidth - unit) <= 0.01)
        let over = try broken(body, width: 30)
        #expect(over.widestUnbreakableWidth > 30)
        #expect(over.rows.count == 4)
        #expect(over.rows.filter { $0.origin.x + $0.width > 30.001 }.count == 3, "every unit wider than the line overflows alone")
        #expect(abs(over.width - over.rows.map(\.width).max()!) <= 0.001)
        for row in over.rows { #expect(row.origin.x == 0, "a row that overflows starts at the edge") }
        // A formula that is one unit is as wide as itself.
        let single = try broken("<mfrac><mi>a</mi><mi>b</mi></mfrac>", width: 1)
        #expect(single.rows.count == 1)
        #expect(single.widestUnbreakableWidth == single.width)
        // Odd widths are widths: nothing, less than nothing, not a number.
        for odd in [0, -50, CGFloat.nan, -CGFloat.infinity] {
            let layout = try broken(body, width: odd, first: odd)
            #expect(layout.rows.count == (odd.isNaN ? 1 : 4), "\(odd)")
        }
    }

    @Test("testBreakingIsDeterministicAndThreadSafe") @MainActor func testBreakingIsDeterministicAndThreadSafe() throws {
        let body = mi("y") + mo("=") + sum(names) + mo("=") + "<mfenced><mrow>" + sum(names) + "</mrow></mfenced>" + mo("×") + "<mtext>some words of text</mtext>"
        let parsed = try node(body, display: true)
        let style = MathStyle(fontSize: 17, color: black)
        let reference = try MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90)
        #expect(reference.rows.count > 4)
        func geometry(_ layout: MathLayout) -> [CGFloat] {
            [layout.width, layout.ascent, layout.descent, layout.widestUnbreakableWidth]
                + layout.rows.flatMap { [$0.origin.x, $0.origin.y, $0.width, $0.ascent, $0.descent] }
        }
        let expected = geometry(reference)
        let results = UnsafeMutableBufferPointer<Bool>.allocate(capacity: 64)
        defer { results.deallocate() }
        results.initialize(repeating: false)
        let sendable = SendableResults(buffer: results)
        DispatchQueue.concurrentPerform(iterations: 64) { index in
            let style = MathStyle(fontSize: 17, color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
            guard let layout = try? MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90) else { return }
            let geometry = [layout.width, layout.ascent, layout.descent, layout.widestUnbreakableWidth]
                + layout.rows.flatMap { [$0.origin.x, $0.origin.y, $0.width, $0.ascent, $0.descent] }
            sendable.buffer[index] = geometry == expected
        }
        #expect(results.allSatisfy { $0 })
        #expect(ink(try MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90)) == ink(reference))
    }

    @Test("testUntrustedInputStaysBounded") @MainActor func testUntrustedInputStaysBounded() throws {
        let style = MathStyle(fontSize: 17, color: black)
        // The limits on depth, nodes and text hold with a width as without.
        let deep = String(repeating: "<mrow>", count: 100) + "<mi>x</mi>" + String(repeating: "</mrow>", count: 100)
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try broken(deep, width: 100) }
        let many = MathMLNode(name: "math", children: Array(repeating: MathMLNode(name: "mi", text: "x"), count: 30_000))
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(many, style: style, maximumWidth: 100) }
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try broken("<mtext>\(String(repeating: "a ", count: 30_000))</mtext>", width: 100) }
        // A formula whose rows stack past the size limit is refused; unbroken it is too wide, and refused too.
        let tall = MathMLNode(name: "math", children: (0..<6_000).flatMap { _ in
            [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mo", attributes: ["linebreak": "newline"], text: "+")]
        } + [MathMLNode(name: "mi", text: "x")])
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try MathLayout(tall, style: style) }
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try broken("<mspace width=\"999em\"/><mspace width=\"999em\"/><mspace width=\"999em\"/>", width: 100) }
        // The largest formula allowed breaks in time near linear in its size, however wide the line:
        // the search looks a bounded way back from each row's end.
        let terms = (0..<9_900).flatMap { _ in [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mo", text: "+")] }
        let large = MathMLNode(name: "math", children: terms + [MathMLNode(name: "mi", text: "x")])
        let small = MathStyle(fontSize: 2, color: black)
        let whole = try MathLayout(large, style: small)
        #expect(whole.rows.count == 1)
        let shorter = MathMLNode(name: "math", children: Array(terms.prefix(terms.count / 4)) + [MathMLNode(name: "mi", text: "x")])
        let shorterWhole = try MathLayout(shorter, style: small)
        func exercise(_ root: MathMLNode, width: CGFloat) throws {
            for limit in [width - 1, width / 2, width / 40, 50, 0] {
                let layout = try MathLayout(root, style: small, maximumWidth: limit)
                #expect(layout.rows.count > 1)
                #expect(layout.width <= max(limit, layout.widestUnbreakableWidth) + 0.001)
                if limit == width / 2 { #expect(layout.rows.count == 3) }
            }
        }
        // Four times as many terms should require near-linear work for the same five
        // line-width shapes. Quadratic search grows sixteenfold, beyond this allowance.
        try assertCPUScaling(factor: 12, "bounded row search", baseline: {
            try exercise(shorter, width: shorterWhole.width)
        }, larger: {
            try exercise(large, width: whole.width)
        })
        // Ids and targets everywhere, with different distant targets and a forced break at
        // every operator: lookup stays bounded rather than walking thousands of earlier lines.
        let targeted = MathMLNode(name: "math", attributes: ["indentalign": "id", "indenttarget": "t0"], children: (0..<3_000).flatMap {
            [MathMLNode(name: "mi", attributes: ["id": "t\($0)"], text: "x"),
             MathMLNode(name: "mo", attributes: ["linebreak": "newline", "indenttarget": "t\($0 / 2)"], text: "+")]
        } + [MathMLNode(name: "mi", text: "x")])
        let rows = try MathLayout(targeted, style: MathStyle(fontSize: 1, color: black), maximumWidth: 40)
        #expect(rows.rows.count == 3_001)
    }
}

private struct SendableResults: @unchecked Sendable {
    let buffer: UnsafeMutableBufferPointer<Bool>
}
