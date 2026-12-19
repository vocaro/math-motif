import CoreGraphics
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct RTLLayoutRegressionTests {
    private func space(_ width: Int, _ color: String = "red") -> String {
        "<mspace width='\(width)em' height='1em' mathbackground='\(color)'/>"
    }
    private func rectangles(_ box: MathBox, x: CGFloat = 0) -> [(CGRect, CGColor)] {
        box.items.flatMap { item -> [(CGRect, CGColor)] in
            switch item {
            case .rect(let r, let c): [(r.offsetBy(dx: x, dy: 0), c)]
            case .box(let b, let p): rectangles(b, x: x + p.x).map { ($0.0.offsetBy(dx: 0, dy: p.y), $0.1) }
            default: []
            }
        }
    }

    private func glyphOrigins(_ box: MathBox, at origin: CGPoint = .zero) -> [CGPoint] {
        box.items.flatMap { item -> [CGPoint] in
            switch item {
            case .glyphs(let run): run.positions.map { CGPoint(x: origin.x + $0.x, y: origin.y + $0.y) }
            case .box(let child, let p): glyphOrigins(child, at: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            default: []
            }
        }
    }

    @Test("testForcedBreakInRTLScriptBaseIsHonored") @MainActor func testForcedBreakInRTLScriptBaseIsHonored() throws {
        let base = "<mrow>" + space(1) + "<mspace linebreak='newline' indentalign='left' indentshift='0px'/>" + space(2, "blue") + "</mrow>"
        for name in ["msub", "msup", "msubsup", "mmultiscripts"] {
            let scripts = name == "msubsup" || name == "mmultiscripts" ? "<mn>2</mn><mn>3</mn>" : "<mn>2</mn>"
            let body = "<\(name)>\(base)\(scripts)</\(name)>"
            let style = MathStyle(fontSize: em, color: black)
            let ltr = try MathLayout(mathML(body), style: style)
            let rtl = try MathLayout(mathML(body, attributes: "dir='rtl'"), style: style)
            #expect(ltr.rows.count > 1)
            #expect(abs((rtl.ascent + rtl.descent) - (ltr.ascent + ltr.descent)) <= 0.001, Comment(rawValue: name))
            let drawn = try MathLayout(mathML(body, attributes: "dir='rtl'"), style: style)
            let rects = drawn.rows.flatMap { row in rectangles(row.box).map { $0.0.offsetBy(dx: row.origin.x, dy: row.origin.y) } }
            #expect(rects.count == 2)
            #expect(rects[0].minY > rects[1].minY + em, Comment(rawValue: name))
            let reference = try MathLayout(mathML(body), style: style)
            let oldRects = reference.rows.flatMap { row in rectangles(row.box).map { $0.0.offsetBy(dx: row.origin.x, dy: row.origin.y) } }
            let expected = reference.rows.flatMap { glyphOrigins($0.box, at: $0.origin) }
            let actual = drawn.rows.flatMap { glyphOrigins($0.box, at: $0.origin) }
            #expect(actual.count == expected.count)
            let scriptWidth = try innerBox("<mstyle scriptlevel='1'><mn>2</mn></mstyle>").width
            for (a, b) in zip(actual, expected) {
                #expect(abs((a.x - rects[1].minX) - (-scriptWidth)) <= 0.001, Comment(rawValue: name))
                #expect(abs((b.x - oldRects[1].minX) - oldRects[1].width) <= 0.001, Comment(rawValue: name))
                #expect(abs((a.y - rects[1].minY) - (b.y - oldRects[1].minY)) <= 0.001, Comment(rawValue: name))
            }
        }
    }

    @Test("testRTLIndentTargetTracksShrinkingFenceLeftEdge") @MainActor func testRTLIndentTargetTracksShrinkingFenceLeftEdge() throws {
        for first in ["<mo id='target' mathbackground='red'>(</mo>",
                      "<mrow id='target'><mo mathbackground='red'>(</mo></mrow>"] {
            let inner = first + "<mn>1</mn><mo>)</mo>"
            let body = inner + "<mspace linebreak='newline' indentalign='id' indenttarget='target'/>"
                + "<mfrac><mn>2</mn><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac>"
            let root = try mathML(body, attributes: "dir='rtl'")
            let lines = try MathLayout(root, style: MathStyle(fontSize: em, color: black)).rows
            let box = try innerBox(mathML(body.replacingOccurrences(of: "linebreak='newline'", with: ""), attributes: "dir='rtl'"))
            #expect(lines.count == 2)
            guard lines.count == 2 else { return }
            let rect = try #require(rectangles(lines[0].box).first)
            let before = try #require(rectangles(box).first)
            #expect(before.0.width > rect.0.width + 0.001, "the fence must actually shrink")
            #expect(abs(lines[1].origin.x - (lines[0].origin.x + rect.0.minX)) <= 0.001)
        }
    }
}
