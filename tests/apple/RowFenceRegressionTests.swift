import CoreGraphics
import Foundation
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct RowFenceRegressionTests: MathTestCase {
    private let tall = "<mspace width=\"1em\" height=\"4em\" depth=\"2em\"/>"
    private let newline = "<mo form=\"infix\" linebreak=\"newline\">=</mo>"
    private let pair = "<mo mathcolor=\"red\">(</mo><mi>x</mi><mo mathcolor=\"red\">)</mo>"

    private func lines(_ body: String, width: CGFloat = .infinity) throws -> MathLayout {
        try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black), maximumWidth: width)
    }

    private func coloredInk(_ box: MathBox, _ color: String, at origin: CGPoint = .zero) -> CGRect? {
        let tint = namedColor(color)
        var ink: CGRect?
        func merge(_ rect: CGRect) {
            let rect = rect.offsetBy(dx: origin.x, dy: origin.y)
            ink = ink.map { $0.union(rect) } ?? rect
        }
        for item in box.items {
            switch item {
            case .glyphs(let run): if run.color == tint, !run.ink.isNull { merge(run.ink) }
            case .rect(let rect, let color): if color == tint { merge(rect) }
            case .path(let path, let width, let color, _), .dashes(let path, let width, let color, _):
                if color == tint { merge(path.boundingBoxOfPath.insetBy(dx: -width / 2, dy: -width / 2)) }
            case .box(let child, let point):
                if let part = coloredInk(child, color, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y)) {
                    ink = ink.map { $0.union(part) } ?? part
                }
            case .image: break
            }
        }
        return ink
    }

    private func assertInk(_ actual: CGRect?, _ expected: CGRect?, _ message: String = "",
                           sourceLocation: SourceLocation = #_sourceLocation) {
        guard let actual, let expected else {
            #expect(actual == expected, Comment(rawValue: message), sourceLocation: sourceLocation)
            return
        }
        for (a, b) in zip([actual.minX, actual.minY, actual.width, actual.height],
                          [expected.minX, expected.minY, expected.width, expected.height]) {
            #expect(abs(a - b) <= 0.001, Comment(rawValue: message), sourceLocation: sourceLocation)
        }
    }

    @Test("testWholePairShrinksAndCompactsFollowingText") @MainActor func testWholePairShrinksAndCompactsFollowingText() throws {
        let tail = "<mi mathcolor=\"blue\">tail</mi>"
        let whole = try lines(tall + "<mo form=\"infix\">=</mo>" + pair + tail)
        let broken = try lines(tall + newline + pair + tail)
        let plain = try lines("<mo form=\"infix\" lspace=\"0\">=</mo>" + pair + tail)
        #expect(broken.rows.count == 2)
        let large = try #require(coloredInk(whole.rows[0].box, "red"))
        let small = try #require(coloredInk(broken.rows[1].box, "red"))
        #expect(large.height > small.height * 2)
        let plainRed: CGRect = try #require(coloredInk(plain.rows[0].box, "red"))
        assertInk(small, plainRed)
        #expect(abs(broken.rows[1].box.width - plain.rows[0].box.width) <= 0.001)
        assertInk(coloredInk(broken.rows[1].box, "blue"), coloredInk(plain.rows[0].box, "blue"))
    }

    @Test("testSplitPairKeepsOriginalSize") @MainActor func testSplitPairKeepsOriginalSize() throws {
        let body = "<mo mathcolor=\"red\">(</mo>" + tall + newline
            + "<mi>x</mi><mo mathcolor=\"blue\">)</mo>"
        let broken = try lines(body)
        let whole = try lines(body.replacingOccurrences(of: "linebreak=\"newline\"", with: ""))
        #expect(broken.rows.count == 2)
        for (index, tint) in [(0, "red"), (1, "blue")] {
            let original = try #require(coloredInk(whole.rows[0].box, tint))
            let actual = try #require(coloredInk(broken.rows[index].box, tint))
            #expect(abs(actual.height - original.height) <= 0.001)
            #expect(abs(actual.midY - original.midY) <= 0.001)
        }
    }

    @Test("testNestedFencedRowsAndInheritedRelativeStyle") @MainActor func testNestedFencedRowsAndInheritedRelativeStyle() throws {
        let forms = [pair, "<mrow>\(pair)</mrow>",
                     "<mstyle mathcolor=\"red\"><mfenced><mi mathcolor=\"black\">x</mi></mfenced></mstyle>",
                     "<mstyle mathsize=\"150%\"><mrow>\(pair)</mrow></mstyle>",
                     "<mo mathcolor=\"red\">[</mo><mrow>\(pair)</mrow><mo mathcolor=\"red\">]</mo>"]
        for form in forms {
            let broken = try lines(tall + newline + form)
            let plain = try lines("<mo form=\"infix\" lspace=\"0\">=</mo>" + form)
            assertInk(coloredInk(broken.rows[1].box, "red"), coloredInk(plain.rows[0].box, "red"), form)
            #expect(abs(broken.rows[1].box.width - plain.rows[0].box.width) <= 0.001, Comment(rawValue: form))
        }
    }

    @Test("testSplitOuterPairDoesNotKeepWholeInnerPairTall") @MainActor func testSplitOuterPairDoesNotKeepWholeInnerPairTall() throws {
        let inner = pair.replacingOccurrences(of: "red", with: "blue")
        let body = "<mo mathcolor=\"red\">(</mo>" + tall + newline + inner
            + "<mo mathcolor=\"red\">)</mo>"
        let broken = try lines(body)
        let whole = try lines(body.replacingOccurrences(of: "linebreak=\"newline\"", with: ""))
        let local = try lines("<mo form=\"infix\" lspace=\"0\">=</mo>" + inner)
        #expect(broken.rows.count == 2)
        let original = try #require(coloredInk(whole.rows[0].box, "red"))
        for row in broken.rows {
            let outer = try #require(coloredInk(row.box, "red"))
            #expect(abs(outer.height - original.height) <= 0.001)
            #expect(abs(outer.midY - original.midY) <= 0.001)
        }
        assertInk(coloredInk(broken.rows[1].box, "blue"), coloredInk(local.rows[0].box, "blue"))
    }

    @Test("testEmbellishedRowsKeepBreaksInsideSpaceLikeContent") @MainActor func testEmbellishedRowsKeepBreaksInsideSpaceLikeContent() throws {
        let opening = "<mo mathcolor=\"red\">(</mo>"
        let closing = "<mo mathcolor=\"red\">)</mo>"
        let forced = "<mi>a</mi><mrow>" + opening + "<mspace linebreak=\"newline\"/>"
            + "<mtext>label</mtext></mrow>" + closing
        let broken = try lines(forced)
        #expect(broken.rows.count == 2)
        #expect(coloredInk(broken.rows[0].box, "red") != nil)
        #expect(coloredInk(broken.rows[1].box, "red") != nil)

        let automatic = "<mi>a</mi><mrow>" + opening
            + "<mtext>alpha beta gamma delta epsilon</mtext></mrow>" + closing
        let wrapped = try lines(automatic, width: 80)
        #expect(wrapped.rows.count > 2)
        for row in wrapped.rows { #expect(row.origin.x + row.box.width <= 80.001) }
        // The labels remain ordinary units and keep every glyph when their row is broken into words.
        let before = try LineBreakingFuzzTests.marks(lines(automatic).rows.map(\.box))
        let after = LineBreakingFuzzTests.marks(wrapped.rows.map(\.box))
        #expect(before == after)
    }

    @Test("testEmbellishedFencesReattachTheirScripts") @MainActor func testEmbellishedFencesReattachTheirScripts() throws {
        let decorated = "<msup><mo mathcolor=\"red\">(</mo><mi mathcolor=\"blue\">a</mi></msup>"
            + "<mi>x</mi><msub><mo mathcolor=\"red\">)</mo><mi mathcolor=\"blue\">b</mi></msub>"
        let broken = try lines(tall + newline + decorated)
        let plain = try lines("<mo form=\"infix\" lspace=\"0\">=</mo>" + decorated)
        assertInk(coloredInk(broken.rows[1].box, "red"), coloredInk(plain.rows[0].box, "red"))
        assertInk(coloredInk(broken.rows[1].box, "blue"), coloredInk(plain.rows[0].box, "blue"))
        #expect(abs(broken.rows[1].box.width - plain.rows[0].box.width) <= 0.001)
    }

    @Test("testCompactionUpdatesIndentTargetAndCenterAlignment") @MainActor func testCompactionUpdatesIndentTargetAndCenterAlignment() throws {
        let target = "<mi id=\"target\" mathcolor=\"blue\">tail</mi>"
        let indent = "<mo linebreak=\"newline\" indentalign=\"id\" indenttarget=\"target\">+</mo><mi>z</mi>"
        let broken = try lines(tall + newline + pair + target + indent, width: 400)
        let ink = try #require(coloredInk(broken.rows[1].box, "blue"))
        let glyphBearing = try #require(coloredInk(try lines(target).rows[0].box, "blue")).minX
        #expect(abs(broken.rows[2].origin.x - (broken.rows[1].origin.x + ink.minX - glyphBearing)) <= 0.001)
        let centered = try lines(tall + newline.replacingOccurrences(of: "linebreak=", with: "indentalign=\"center\" linebreak=") + pair, width: 400)
        #expect(abs(centered.rows[1].origin.x - ((400 - centered.rows[1].box.width) / 2)) <= 0.001)
    }

    @Test("testFenceNormalizationKeepsScriptOperatorsRulesAndBackgrounds") @MainActor func testFenceNormalizationKeepsScriptOperatorsRulesAndBackgrounds() throws {
        let decorated = "<msup><mo mathcolor=\"red\" mathbackground=\"yellow\">(</mo>"
            + "<mfrac><mo mathcolor=\"green\">+</mo><mi mathcolor=\"blue\">a</mi></mfrac></msup>"
            + "<mi>x</mi><mo mathcolor=\"red\">)</mo>"
        let root = try node(tall + newline + decorated)
        let broken = try MathLayout(root, style: MathStyle(fontSize: 20, color: black))
        let after = LineBreakingFuzzTests.marks(broken.rows.map(\.box))
        #expect(after.filter { $0.kind == -1 }.count >= 2, "background and fraction bar")
        let green = try #require(coloredInk(broken.rows[1].box, "green"))
        let plain = try lines("<mo form=\"infix\" lspace=\"0\">=</mo>" + decorated)
        assertInk(green, coloredInk(plain.rows[0].box, "green"))
        #expect(coloredInk(broken.rows[1].box, "blue") != nil)
    }

    @Test("testTransparentWrappersKeepCoreFenceGeometryProvenance") @MainActor func testTransparentWrappersKeepCoreFenceGeometryProvenance() throws {
        for wrapper in ["maction", "semantics"] {
            // The wrapper returns its child's drawing box directly. Its retained source is the
            // wrapper, but the tall assembly glyphs remain the core fence's replaceable geometry.
            let body = "<mfenced><mrow><\(wrapper)><mo separator=\"true\">]</mo></\(wrapper)>"
                + "<mpadded depth=\"1000em\"/></mrow></mfenced>"
            let root = try node(body)
            let style = MathStyle(fontSize: 20, color: black)
            let original = try MathLayout(root, style: style), broken = try MathLayout(root, style: style, maximumWidth: 0)
            #expect(original.rows.count == 1)
            #expect(broken.rows.count == 2)
            #expect(LineBreakingFuzzTests.marks(original.rows.map(\.box)).count > LineBreakingFuzzTests.marks(broken.rows.map(\.box)).count + 100)
            #expect(LineBreakingFuzzTests.violations(root, style: style, width: 0, first: nil).isEmpty)

            // A transparent wrapper around an embellished fence must keep its script drawings:
            // their operator, image, fraction rule and background are not core fence geometry.
            let scripted = "<\(wrapper)><msup><mo mathcolor=\"red\" mathbackground=\"yellow\">(</mo>"
                + "<mfrac><mrow><mo mathcolor=\"green\">+</mo><mglyph src=\"image\"/></mrow>"
                + "<mi mathcolor=\"blue\">a</mi></mfrac></msup></\(wrapper)>"
                + "<mi>x</mi><mo mathcolor=\"red\">)</mo>"
            let scriptedRoot = try node(tall + newline + scripted)
            let imageStyle = LineBreakingFuzzTests.style(20)
            let scriptedRows = try MathLayout(scriptedRoot, style: imageStyle)
            let drawn = LineBreakingFuzzTests.marks(scriptedRows.rows.map(\.box))
            #expect(drawn.filter { $0.kind == -3 }.count == 1, "script image")
            #expect(drawn.filter { $0.kind == -1 }.count >= 2, "background and fraction rule")
            #expect(coloredInk(scriptedRows.rows[1].box, "green") != nil, "script operator")
        }
    }

    @Test("testShiftedContentKeepsNegativeRowExtents") @MainActor func testShiftedContentKeepsNegativeRowExtents() throws {
        for shift in ["3em", "-3em"] {
            let height = shift.hasPrefix("-") ? shift : "+" + shift
            let depth = shift.hasPrefix("-") ? "+" + String(shift.dropFirst()) : "-" + shift
            let content = "<mpadded height=\"\(height)\" depth=\"\(depth)\" voffset=\"\(shift)\"><mi>x</mi></mpadded>"
            let local = "<mo mathcolor=\"red\">(</mo>\(content)<mo mathcolor=\"red\">)</mo>"
            let broken = try lines(tall + "<mspace linebreak=\"newline\"/>" + local)
            let plain = try lines(local)
            assertInk(coloredInk(broken.rows[1].box, "red"), coloredInk(plain.rows[0].box, "red"), shift)
        }
    }

    @Test("testManyWholePairsRestretchWithBoundedWork") @MainActor func testManyWholePairsRestretchWithBoundedWork() throws {
        func exercise(_ count: Int) throws {
            let body = tall + String(repeating: newline + pair, count: count)
            let broken = try lines(body)
            #expect(broken.rows.count == count + 1)
            let plain = try #require(coloredInk(try lines(pair).rows[0].box, "red"))
            for row in broken.rows.dropFirst() {
                #expect(try abs(#require(coloredInk(row.box, "red")).height - plain.height) <= 0.001)
            }
        }
        try assertCPUScaling(factor: 12, "whole fence pairs across forced rows",
                             baseline: { try exercise(64) }, larger: { try exercise(256) })
    }
}
