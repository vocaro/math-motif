import CoreGraphics
import CoreText
import Foundation
import MathMotif
import Testing

// `MathLayout.elements(at:within:baselineOrigin:)`, with the cases that every package's tests share.

@Suite(.timeLimit(.minutes(10))) struct ElementsAtPointTests: MathTestCase {
    func ahem() throws -> String {
        let url = try #require(Bundle.module.url(forResource: "Ahem", withExtension: "ttf", subdirectory: "fixtures/fonts"))
        var error: Unmanaged<CFError>?
        if !CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error) {
            #expect(CFErrorGetCode(try #require(error).takeRetainedValue()) == CTFontManagerError.alreadyRegistered.rawValue)
        }
        return "Ahem"
    }

    /// What the file calls an element: its `id`, or its index.
    func name(_ element: MathLayout.Element) -> String { element.id ?? element.index.map { "#\($0)" } ?? "#" }

    @Test @MainActor func insertionLines() throws {
        let style = MathStyle(fontSize: 20, color: black, fontName: try ahem(), links: .characters)
        let layout = try MathLayout(MathMLNode.parse(xml: Data("<math><mn>123</mn></math>".utf8)), style: style)
        #expect(layout.carets.map { $0.offset } == [0, 1, 2, 3])
        #expect(layout.nearestCaret(at: CGPoint(x: 17, y: 90), preferRight: true, baselineOrigin: CGPoint(x: 7, y: 90)) == 1)
        #expect(layout.selectionRects(from: 3, to: 0).first?.width == 60)
    }

    @Test @MainActor func sharedCases() throws {
        let font = try ahem()
        let fixture = try #require(Bundle.module.url(forResource: "shared-elements-at-point", withExtension: "tsv", subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 42)
        // Where the formula is drawn: no result depends on it.
        let origin = CGPoint(x: 7, y: 90)
        for line in lines {
            let fields = line.split(separator: "\t").map(String.init)
            try #require(fields.count == 7)
            let label = Comment(rawValue: fields[0])
            let style = MathStyle(fontSize: 20, color: black, fontName: font, links: fields[1] == "off" ? .off : .elements)
            let layout = try MathLayout(MathMLNode.parse(xml: Data(fields[2].utf8)), style: style)
            let parts = try fields[4].split(separator: ",").map { CGFloat(try #require(Double($0))) }
            var point = CGPoint(x: origin.x + parts[0], y: origin.y - parts[1])
            if fields[3] != "-" {
                let anchor = fields[3].split(separator: ":").map(String.init), row = layout.rows[try #require(Int(anchor[0]))]
                let frame = try #require(row.elements.first { name($0) == anchor[1] }, label).frame
                point = CGPoint(x: origin.x + row.origin.x + frame.minX + parts[0] * frame.width,
                                y: origin.y + row.origin.y + frame.maxY - parts[1] * frame.height)
            }
            let found = layout.elements(at: point, within: CGFloat(try #require(Double(fields[5]))), baselineOrigin: origin)
            let expected = fields[6] == "-" ? [] : fields[6].split(separator: " ").map { $0.split(separator: ":").map(String.init) }
            #expect(found.map { "\($0.row):\(name($0.element))" } == expected.map { "\($0[0]):\($0[1])" }, label)
            for (element, reference) in zip(found, expected) { #expect(abs(element.distance - (try #require(Double(reference[2])))) <= 0.01, label) }
            #expect(found.allSatisfy { layout.rows[$0.row].elements.contains($0.element) }, label)
        }
    }

    /// The user guide's example: the link under a finger, in a view whose y axis points down.
    @Test @MainActor func aTouchFollowsTheClosestLink() throws {
        let style = MathStyle(fontSize: 20, color: black, fontName: try ahem())
        let layout = try MathLayout(node("<mn>1</mn><msup href='#power'><mn>2</mn><mn id='exponent'>3</mn></msup>"), style: style)
        let height = layout.ascent + layout.descent, baseline = CGPoint(x: 0, y: layout.descent)
        func link(at place: CGPoint) -> String? {
            let point = CGPoint(x: place.x, y: height - place.y)
            return layout.elements(at: point, within: 12, baselineOrigin: baseline).lazy.compactMap(\.element.href).first
        }
        #expect(link(at: CGPoint(x: layout.width - 1, y: 1)) == "#power")
        #expect(link(at: CGPoint(x: 10, y: height - 1)) == "#power", "10 points left of it")
        #expect(link(at: CGPoint(x: 4, y: height - 1)) == nil, "16 points left of it")
    }

    /// The layout lets go of the core's when it is made, and what is looked up among lasts as long as it does.
    @Test @MainActor func anyThreadLooksUp() async throws {
        let layout = try MathLayout(node("<mfrac><mn>1</mn><mn>2</mn></mfrac>"), style: MathStyle(fontSize: 20, color: black, fontName: ahem(), links: .elements))
        let point = CGPoint(x: layout.width / 2, y: layout.ascent - 1), expected = layout.elements(at: point)
        #expect(expected.map(\.element.index) == [2, 1, 0])
        await withTaskGroup(of: Bool.self) { group in
            for _ in 0..<8 { group.addTask { (0..<200).allSatisfy { _ in layout.elements(at: point) == expected } } }
            for await isSame in group { #expect(isSame) }
        }
    }
}
