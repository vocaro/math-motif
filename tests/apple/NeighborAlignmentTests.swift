import CoreGraphics
import CoreText
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct NeighborAlignmentTests {
    private let forced = "<mspace linebreak='newline' indentalign='left' indentshift='0px'/>"
    private func space(_ width: Int, _ color: String) -> String {
        "<mspace width='\(width)em' height='1em' mathbackground='\(color)'/>"
    }
    private func row(_ body: String) -> String { "<mtr><mtd>\(body)</mtd></mtr>" }
    private func table(_ a: String, _ b: String, direction: String) -> String {
        "<mtable dir='\(direction)' columnalign='left'>\(row(a))\(row(b))</mtable>"
    }
    private func rectangles(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .rect(let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let child, let p): rectangles(child, at: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            default: []
            }
        }
    }

    private func glyphs(_ box: MathBox, at origin: CGPoint = .zero) -> [(GlyphRun, CGPoint)] {
        box.items.flatMap { item -> [(GlyphRun, CGPoint)] in
            switch item {
            case .glyphs(let run): [(run, origin)]
            case .box(let child, let p): glyphs(child, at: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            default: []
            }
        }
    }

    @Test("testMarkFollowsANestedRowsDrawnEdgeAfterFenceShrinkage") @MainActor func testMarkFollowsANestedRowsDrawnEdgeAfterFenceShrinkage() throws {
        for direction in ["ltr", "rtl"] {
            for edge in ["left", "right"] {
                let mark = "<malignmark edge='\(edge)'/>"
                let opening = "<mrow><mrow><mo mathbackground='red'>(</mo><mspace width='0px'/></mrow></mrow>"
                let prefix = (edge == "left") == (direction == "ltr") ? mark + opening : opening + mark
                let a = "<maligngroup/>" + prefix + "<mn>1</mn><mo>)</mo>" + forced
                    + "<mfrac><mn>2</mn><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac>"
                let b = "<maligngroup/>" + space(3, "lime")
                    + "<malignmark edge='\(direction == "ltr" ? "right" : "left")'/>"
                let drawn = rectangles(try innerBox(table(a, b, direction: direction)))
                let fence = try #require(drawn.first), other = try #require(drawn.last)
                #expect(abs((edge == "right" ? fence.maxX : fence.minX) - (direction == "ltr" ? other.maxX : other.minX)) <= 0.001)
            }
        }
    }

    @Test("testMarkUsesTheFullRenderedBoundsOfANeighborBrokenAcrossLines") @MainActor func testMarkUsesTheFullRenderedBoundsOfANeighborBrokenAcrossLines() throws {
        for direction in ["ltr", "rtl"] {
            for edge in ["left", "right"] {
                let mark = "<malignmark edge='\(edge)'/>"
                let content = "<mrow>" + space(1, "red") + forced + space(2, "blue") + "</mrow>"
                let marked = (edge == "left") == (direction == "ltr") ? mark + content : content + mark
                let other = "<maligngroup/>" + space(3, "lime")
                    + "<malignmark edge='\(direction == "ltr" ? "right" : "left")'/>"
                let drawn = rectangles(try innerBox(table("<maligngroup/>" + marked, other, direction: direction)))
                #expect(drawn.count == 3)
                let actual = edge == "right" ? max(drawn[0].maxX, drawn[1].maxX) : min(drawn[0].minX, drawn[1].minX)
                #expect(abs(actual - (direction == "ltr" ? drawn[2].maxX : drawn[2].minX)) <= 0.001)
            }
        }
    }

    @Test("testRowMarksFollowAutomaticallyWrappedTextFragments") @MainActor func testRowMarksFollowAutomaticallyWrappedTextFragments() throws {
        let style = MathStyle(fontSize: em, color: black)
        for direction in ["ltr", "rtl"] {
            for text in ["a longest", "אב אבגדה", "بت بتبتبت"] {
                for edge in ["left", "right"] {
                    let token = "<mtext>\(text)</mtext>", mark = "<malignmark edge='\(edge)'/>"
                    let marked = (edge == "left") == (direction == "ltr") ? mark + token : token + mark
                    let peer = "<maligngroup/>" + space(1, "lime")
                        + "<malignmark edge='\(direction == "ltr" ? "right" : "left")'/>"
                    func layout(_ cell: String) throws -> MathLayout {
                        try MathLayout(mathML(table(cell, peer, direction: direction)), style: style, maximumWidth: 0)
                    }
                    let actual = try layout("<maligngroup/>" + marked)
                    let expected = try layout("<maligngroup groupalign='\(edge)'/>" + token)
                    let drawn = glyphs(try #require(actual.rows.first).box)
                    let reference = glyphs(try #require(expected.rows.first).box)
                    #expect(drawn.count == reference.count)
                    #expect(Set(drawn.map { $0.1.y + $0.0.positions[0].y }).count > 1, "text must actually wrap")
                    #expect(abs(actual.width - expected.width) <= 0.001, "\(direction) \(edge) \(text)")
                    for (run, other) in zip(drawn, reference) {
                        #expect(abs(run.1.x - other.1.x) <= 0.001, "\(direction) \(edge) \(text)")
                        #expect(run.0.positions == other.0.positions)
                    }
                    let minimum = try MathLayout(mathML(table("<maligngroup/>" + marked, peer, direction: direction)),
                                                 style: style, maximumWidth: actual.widestUnbreakableWidth)
                    #expect(minimum.width <= actual.widestUnbreakableWidth + 0.001)
                }
            }
        }
    }

    @Test("testNestedUnscopedTableExportsTheResolvedFragmentEdge") @MainActor func testNestedUnscopedTableExportsTheResolvedFragmentEdge() throws {
        for direction in ["ltr", "rtl"] {
            for edge in ["left", "right"] {
                let mark = "<malignmark edge='\(edge)'/>"
                let target = "<mrow>" + space(1, "red") + forced + space(2, "blue") + "</mrow>"
                let marked = (edge == "left") == (direction == "ltr") ? mark + target : target + mark
                let nested = "<mtable alignmentscope='false' columnalign='left'>" + row(marked) + "</mtable>"
                let peer = "<maligngroup/>" + space(3, "lime")
                    + "<malignmark edge='\(direction == "ltr" ? "right" : "left")'/>"
                let drawn = rectangles(try innerBox(table("<maligngroup/>" + nested, peer, direction: direction)))
                #expect(drawn.count == 3)
                let edgeX = edge == "right" ? max(drawn[0].maxX, drawn[1].maxX) : min(drawn[0].minX, drawn[1].minX)
                #expect(abs(edgeX - (direction == "ltr" ? drawn[2].maxX : drawn[2].minX)) <= 0.001)
            }
        }
    }
}
