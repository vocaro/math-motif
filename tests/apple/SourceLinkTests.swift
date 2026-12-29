import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

// `MathStyle.links`, `MathLayout.Row.links` and `MathSource`: from what is drawn to the element that it is
// drawn for, and from there to the markup.

@Suite(.timeLimit(.minutes(10))) struct SourceLinkTests: MathTestCase {
    /// The core is not handed the `annotation`, and the second `mi` keeps its place all the same.
    let markup = "<math><semantics><mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac><annotation>t</annotation></semantics>"
        + "<mi>é𝔸x</mi><mphantom><mi>y</mi></mphantom></math>"

    func style(_ links: MathLinks) -> MathStyle { MathStyle(fontSize: 20, color: black, links: links) }

    func part(_ markup: String, _ range: Range<Int>?) -> String? {
        range.map { String(decoding: Array(markup.utf16)[$0], as: UTF16.self) }
    }

    /// What each link's element or text is in the markup, in the order drawn.
    func drawn(_ source: MathSource, _ markup: String, _ links: MathLinks) throws -> [String] {
        let row = try #require(try MathLayout(source.node, style: style(links)).rows.first)
        return row.links.map { link in
            let range = link.text.map { source.range(ofText: $0, inElement: link.element) } ?? source.range(ofElement: link.element)
            return "\(link.element):" + (part(markup, range) ?? "none")
        }
    }

    @Test @MainActor func aGlyphLeadsToItsCharactersInTheMarkup() throws {
        let source = try MathSource(xml: Data(markup.utf8))
        let fraction = "<mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac>"
        #expect(try Set(drawn(source, markup, .characters)) == ["3:&#xE9;", "3:&amp;", "4:2", "2:\(fraction)", "6:é", "6:𝔸", "6:x"])
        #expect(try Set(drawn(source, markup, .elements)) == ["3:<mi>&#xE9;&amp;</mi>", "4:<mn>2</mn>", "2:\(fraction)", "6:<mi>é𝔸x</mi>"])
        #expect(try drawn(source, markup, .off).isEmpty)
        #expect(source.node == (try MathMLNode.parse(xml: Data(markup.utf8))))
    }

    @Test @MainActor func latexLeadsToItsCommands() throws {
        let latex = "\\frac{é𝔸}{\\alpha}+\\sqrt{x}"
        let source = try MathSource(latex: latex)
        let links = try drawn(source, latex, .characters).map { String($0.drop { $0 != ":" }.dropFirst()) }
        #expect(Set(links) == ["é", "𝔸", "\\alpha", "\\frac{é𝔸}{\\alpha}", "+", "x", "\\sqrt{x}"])
        #expect(source.node == (try MathMLNode.parse(latex: latex)))
    }

    @Test @MainActor func everyElementHasItsBox() throws {
        let root = try MathMLNode.parse(xml: Data(markup.utf8))
        let row = try #require(try MathLayout(root, style: style(.elements)).rows.first)
        // The annotation is not drawn, and nor is what the phantom holds.
        #expect(row.elements.map(\.index) == [0, 1, 2, 3, 4, 6, 7])
        #expect(row.elements.allSatisfy { $0.frame.width > 0 && $0.id == nil })
        for link in row.links {
            let boxes = row.elements.filter { $0.index == link.element }.map { $0.frame.insetBy(dx: -0.01, dy: -0.01) }
            #expect(boxes.contains { $0.contains(link.frame) }, "\(link)")
        }
        #expect(try MathLayout(root, style: style(.off)).rows[0].elements.isEmpty)
        let marked = try node("<mi id='a'>x</mi>")
        let element = try #require(try MathLayout(marked, style: style(.off)).rows[0].elements.first)
        #expect(element.id == "a" && element.index == nil)
    }

    @Test @MainActor func aDrawingIsTheSameWithEachSetting() throws {
        for body in ["<mfrac><mi>a</mi><msqrt><mi>b</mi></msqrt></mfrac><mo>(</mo><mtext>fi é</mtext>", "<mtable><mtr><mtd><mi>a</mi></mtd></mtr></mtable>"] {
            let root = try node(body)
            func pixels(_ links: MathLinks) throws -> [UInt8] {
                let layout = try MathLayout(root, style: style(links))
                let width = Int(layout.width * 2) + 40, height = Int((layout.ascent + layout.descent) * 2) + 40
                let context = try #require(CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                                     space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
                context.scaleBy(x: 2, y: 2)
                layout.draw(in: context, baselineOrigin: CGPoint(x: 10, y: 10 + layout.descent))
                return Array(UnsafeRawBufferPointer(start: context.data, count: width * height * 4))
            }
            let off = try pixels(.off)
            #expect(off.contains { $0 != 0 })
            #expect(try pixels(.elements) == off)
            #expect(try pixels(.characters) == off)
        }
    }

    @Test @MainActor func aFaultHasItsPlace() throws {
        func fault(_ parse: () throws(MathSourceError) -> MathSource) -> MathSourceError? {
            do { _ = try parse() } catch { return error }
            return nil
        }
        let unknown = try #require(fault { () throws(MathSourceError) in try MathSource(latex: "é𝔸\\nothing") })
        #expect(unknown == MathSourceError(error: .unsupported("\\nothing"), offset: 3))
        #expect(fault { () throws(MathSourceError) in try MathSource(xml: Data("<?xml version='1.0' encoding='none-such'?><math/>".utf8)) }
            == MathSourceError(error: .invalidMarkup("encoding"), offset: nil))
    }

    @Test @MainActor func whatIsNoElementHasNoRange() throws {
        let source = try MathSource(xml: Data(markup.utf8))
        #expect(source.range(ofElement: -1) == nil && source.range(ofElement: 9) == nil)
        #expect(source.range(ofText: 0..<1, inElement: 0) == nil && source.range(ofText: -1..<1, inElement: 6) == nil)
        #expect(source.range(ofElement: 0) == 0..<markup.utf16.count)
    }

    /// More than the core counts of what is not offered: the layout says so, and does not walk it all.
    @Test @MainActor func aTreeWithTooMuchThatIsNotDrawnIsPastABound() throws {
        var wide = MathMLNode(name: "p")
        for _ in 0..<40 { wide = MathMLNode(name: "p", children: [wide, wide]) }
        let root = MathMLNode(name: "math", children: [
            MathMLNode(name: "semantics", children: [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "annotation-xml", children: [wide])]),
        ])
        #expect(try MathLayout(root, style: style(.off)).rows.count == 1)
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(root, style: style(.elements)) }
    }
}
