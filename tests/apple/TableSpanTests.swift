import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableSpanTests {
    private func cell(_ color: String, width: CGFloat = 20, height: CGFloat = 10,
                      descent: CGFloat = 0, attributes: String = "") -> String {
        "<mtd \(attributes)><mspace width=\"\(width)px\" height=\"\(height)px\" depth=\"\(descent)px\" mathbackground=\"\(color)\"/></mtd>"
    }

    @Test("testCombinedSpansSkipOccupiedColumnsAndConstrainDimensions") @MainActor func testCombinedSpansSkipOccupiedColumnsAndConstrainDimensions() throws {
        let body = "<mtable columnspacing=\"5px\" rowspacing=\"0\"><mtr>"
            + cell("red", width: 40, descent: 60, attributes: "rowspan=\"3\" columnspan=\"2\"")
            + cell("blue", width: 10) + "</mtr><mtr>" + cell("lime") + "</mtr><mtr>"
            + cell("black", width: 10) + "</mtr></mtable>"
        let box = try innerBox(body), found = try inks(body)
        #expect(abs(box.width - 65) <= 0.001)
        #expect(abs(box.height - 70) <= 0.001)
        let red = try #require(found[.red]), green = try #require(found[.green])
        #expect(abs(red.minX - 0) <= 0.6)
        #expect(abs(green.minX - 45) <= 0.6)
        #expect(try abs(#require(found[.blue]).midX - green.midX) <= 0.6)
        #expect(try abs(#require(found[.black]).midX - green.midX) <= 0.6)
        #expect(abs(red.minY - (-box.descent)) <= 0.6)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testSparseRowsAndMixedSpacingContributeInsideSpans") @MainActor func testSparseRowsAndMixedSpacingContributeInsideSpans() throws {
        let body = "<mtable columnspacing=\"4px 6px\" rowspacing=\"2px 3px\"><mtr>"
            + cell("red", width: 60, descent: 40, attributes: "rowspan=\"3\" columnspan=\"3\"")
            + "</mtr><mtr/><mtr/></mtable>"
        let box = try innerBox(body)
        #expect(abs(box.width - 60) <= 0.001, "internal gaps count toward the span width")
        #expect(abs(box.height - 50) <= 0.001, "internal row gaps count toward the span depth")
        let ink = try #require(box.inkBounds)
        #expect(abs(ink.width - box.width) <= 0.001)
        #expect(abs(ink.height - box.height) <= 0.001)
    }

    @Test("testFullRectangleSearchAvoidsPartialOverlap") @MainActor func testFullRectangleSearchAvoidsPartialOverlap() throws {
        func cell(_ attributes: String, _ width: Int, _ color: String) -> String {
            "<mtd \(attributes)><mspace width='\(width)px' height='5px' mathbackground='\(color)'/></mtd>"
        }
        let table = "<mtable columnspacing='0' rowspacing='0' columnalign='left'><mtr>" + cell("", 10, "red") + cell("rowspan='2'", 20, "lime") + "</mtr><mtr>"
            + cell("columnspan='2'", 30, "blue") + "</mtr></mtable>"
        var left: [CGColor: CGFloat] = [:]
        for item in placedItems(try innerBox(table)) { if case .rect(let rect, let color) = item { left[color] = rect.minX } }
        #expect(left == [namedColor("red"): 0, namedColor("lime"): 10, namedColor("blue"): 30],
                "a free starting slot cannot overlap the occupied second slot")
    }

    @Test("testAlignmentUsesFullSpanAndGridColumnAfterSkip") @MainActor func testAlignmentUsesFullSpanAndGridColumnAfterSkip() throws {
        for align in ["left", "center", "right"] {
            let body = "<mtable columnspacing=\"4px\" columnalign=\"left \(align)\"><mtr>"
                + cell("red", width: 10, attributes: "rowspan=\"2\"") + cell("blue", width: 40)
                + "</mtr><mtr columnalign=\"left \(align)\">" + cell("lime", width: 10, attributes: "columnspan=\"2\"")
                + "</mtr><mtr>" + cell("black", width: 10) + cell("black", width: 40)
                + cell("black", width: 20) + "</mtr></mtable>"
            let found = try inks(body), green = try #require(found[.green])
            let expected: CGFloat = align == "left" ? 14 : align == "right" ? 68 : 41
            #expect(abs(green.minX - expected) <= 0.6)
        }
    }

    @Test("testSpansAndLabelsUseSeparateColumns") @MainActor func testSpansAndLabelsUseSeparateColumns() throws {
        for side in ["left", "right"] {
            let body = "<mtable side=\"\(side)\" columnspacing=\"4px\" minlabelspacing=\"3px\"><mtr>"
                + cell("red", width: 30, attributes: "rowspan=\"2\" columnspan=\"2\"") + cell("blue", width: 10)
                + "</mtr><mlabeledtr>" + cell("black", width: 6) + cell("lime", width: 10)
                + "</mlabeledtr></mtable>"
            let box = try innerBox(body), found = try inks(body)
            #expect(abs(box.width - 53) <= 0.001)
            #expect(try abs(#require(found[.blue]).minX - #require(found[.green]).minX) <= 0.6)
            let red = try #require(found[.red]), label = try #require(found[.black])
            if side == "left" { #expect(label.maxX < red.minX) }
            else { #expect(try label.minX > #require(found[.green]).maxX) }
        }
    }

    @Test("testVerticalAlignmentUsesFullRowSpan") @MainActor func testVerticalAlignmentUsesFullRowSpan() throws {
        for align in ["baseline", "top", "bottom", "center"] {
            let body = "<mtable rowspacing=\"5px\"><mtr>"
                + cell("red", height: 10, attributes: "rowspan=\"2\" rowalign=\" \(align) \"")
                + cell("blue", height: 10) + "</mtr><mtr>" + cell("lime", height: 30) + "</mtr></mtable>"
            let found = try inks(body), red = try #require(found[.red])
            let top = try #require(found[.blue]).maxY, bottom = try #require(found[.green]).minY
            switch align {
            case "bottom": #expect(abs(red.minY - bottom) <= 0.6)
            case "center": #expect(abs(red.midY - ((top + bottom) / 2)) <= 0.6)
            default: #expect(abs(red.maxY - top) <= 0.6)
            }
            assertBoxCoversInk(try typeset(body), body)
        }
    }

    @Test("testSpanningLabelReservesHeightWithoutConsumingGridSlots") @MainActor func testSpanningLabelReservesHeightWithoutConsumingGridSlots() throws {
        let body = "<mtable side=\"left\" minlabelspacing=\"3px\" rowspacing=\"0\"><mlabeledtr>"
            + cell("red", width: 6, descent: 60, attributes: "rowspan=\"2\" columnspan=\"3\"")
            + cell("blue") + "</mlabeledtr><mtr>" + cell("lime") + "</mtr></mtable>"
        let box = try innerBox(body), found = try inks(body)
        #expect(abs(box.width - 29) <= 0.001)
        #expect(abs(box.height - 70) <= 0.001)
        #expect(try abs(#require(found[.blue]).minX - #require(found[.green]).minX) <= 0.6)
        #expect(try abs(#require(found[.red]).minY - (-box.descent)) <= 0.6)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testSpanningCellWrapsWithinAllTracksAndKeepsInkCovered") @MainActor func testSpanningCellWrapsWithinAllTracksAndKeepsInkCovered() throws {
        let body = "<mtable frame=\"solid\" columnspacing=\"4px\" columnalign=\"left\"><mtr><mtd columnspan=\"2\" rowspan=\"2\">"
            + "<mtext>alpha beta gamma delta epsilon zeta eta theta iota</mtext></mtd><mtd><mi>x</mi></mtd></mtr>"
            + "<mtr><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd><mtd><mi>c</mi></mtd></mtr></mtable>"
        let natural = try typeset(body)
        for width: CGFloat in [180, 120, 100] {
            let layout = try MathLayout(mathML(body), style: MathStyle(fontSize: em, color: black), maximumWidth: width)
            #expect(layout.rows.count == 1)
            #expect(layout.width <= width + 0.01)
            #expect(height(layout) > height(natural))
            assertBoxCoversInk(layout, body)
        }
        let tooNarrow = try MathLayout(mathML(body), style: MathStyle(fontSize: em, color: black), maximumWidth: 90)
        #expect(tooNarrow.width > 90, "a word plus the remaining track and frame cannot fit")
        #expect(abs(tooNarrow.width - tooNarrow.widestUnbreakableWidth) <= 0.01)
        let atMinimum = try MathLayout(mathML(body), style: MathStyle(fontSize: em, color: black),
                                       maximumWidth: tooNarrow.widestUnbreakableWidth)
        #expect(atMinimum.width <= tooNarrow.widestUnbreakableWidth + 0.01)
        let forced = "<mtable><mtr><mtd columnspan=\"2\"><mi>a</mi><mspace linebreak=\"newline\"/><mi>b</mi></mtd></mtr></mtable>"
        #expect(try innerBox(forced).height > innerBox("<mtable><mtr><mtd columnspan=\"2\"><mi>a</mi><mi>b</mi></mtd></mtr></mtable>").height)
    }

    private func segments(_ box: MathBox) -> [(CGPoint, CGPoint)] {
        var result: [(CGPoint, CGPoint)] = []
        for item in box.items {
            switch item {
            case .box(let child, let origin):
                result += segments(child).map { (CGPoint(x: $0.0.x + origin.x, y: $0.0.y + origin.y),
                                                CGPoint(x: $0.1.x + origin.x, y: $0.1.y + origin.y)) }
            case .path(let path, _, _, _), .dashes(let path, _, _, _):
                var previous = CGPoint.zero
                path.applyWithBlock { pointer in
                    let element = pointer.pointee
                    if element.type == .moveToPoint { previous = element.points[0] }
                    if element.type == .addLineToPoint { result.append((previous, element.points[0])); previous = element.points[0] }
                }
            default: break
            }
        }
        return result
    }

    @Test("testRulesStopAtCombinedSpansAndFramesKeepInkInside") @MainActor func testRulesStopAtCombinedSpansAndFramesKeepInkInside() throws {
        for style in ["solid", "dashed"] {
            let body = "<mtable frame=\"\(style)\" rowlines=\"\(style)\" columnlines=\"\(style)\" framespacing=\"0 0\" rowspacing=\"4px\" columnspacing=\"4px\"><mtr>"
                + cell("red", width: 40, descent: 35, attributes: "rowspan=\"2\" columnspan=\"2\"")
                + cell("blue") + "</mtr><mtr>" + cell("lime") + "</mtr><mtr>"
                + cell("black") + cell("black") + cell("black") + "</mtr></mtable>"
            let box = try innerBox(body), red = try #require(try inks(body)[.red])
            // Frame lies on the outside edge; no segment may cross the interior of the span.
            for (a, b) in segments(box) {
                if abs(a.y - b.y) < 0.001, a.y < red.maxY - 1, a.y > red.minY + 1 {
                    #expect(max(a.x, b.x) <= red.minX + 0.6 || min(a.x, b.x) >= red.maxX - 0.6)
                }
                if abs(a.x - b.x) < 0.001, a.x > red.minX + 1, a.x < red.maxX - 1 {
                    #expect(max(a.y, b.y) <= red.minY + 0.6 || min(a.y, b.y) >= red.maxY - 0.6)
                }
            }
            assertBoxCoversInk(try typeset(body), body)
        }
    }

    @Test("testRulesWithNegativeFrameSpacingStayWithinRuleBounds") @MainActor func testRulesWithNegativeFrameSpacingStayWithinRuleBounds() throws {
        for style in ["solid", "dashed"] {
            var rows = ""
            for index in 0..<20 {
                rows += "<mtr>" + cell("red", height: 20, attributes: index == 1 ? "columnspan=\"2\"" : "") + "</mtr>"
            }
            let body = "<mtable framespacing=\"0 -100px\" rowspacing=\"0\" columnlines=\"\(style)\" frame=\"\(style)\">" + rows + "</mtable>"
            let box = try innerBox(body)
            for (a, b) in segments(box) {
                for point in [a, b] {
                    #expect(point.y >= -box.descent - 0.001)
                    #expect(point.y <= box.ascent + 0.001)
                    #expect(point.x >= -0.001)
                    #expect(point.x <= box.width + 0.001)
                }
            }
            assertBoxCoversInk(try typeset(body), body)
        }
    }

    @Test("testNestedSiblingAndLabelSpansShareTheWorkBudget") @MainActor func testNestedSiblingAndLabelSpansShareTheWorkBudget() throws {
        let large = "<mtable columnspacing=\"0\"><mtr><mtd columnspan=\"20000\"/></mtr></mtable>"
        for content in [String(repeating: large, count: 11),
                        "<mtable><mtr><mtd>" + String(repeating: large, count: 11) + "</mtd></mtr></mtable>"] {
            #expect(throws: MathLayoutError.limitExceeded(.tableWork)) { try innerBox(content) }
        }
        let label = "<mlabeledtr><mtd rowspan=\"1000\"><mspace/></mtd></mlabeledtr>"
        #expect(throws: MathLayoutError.limitExceeded(.tableWork), "independent labels cannot multiply track work without bound") { try innerBox("<mtable>" + String(repeating: label, count: 1000) + "</mtable>") }
    }

    @Test("testInvalidOversizedAndAreaLimitedSpans") @MainActor func testInvalidOversizedAndAreaLimitedSpans() throws {
        func spanned(_ attribute: String) throws -> CGFloat {
            try innerBox("<mtable columnspacing='7px'><mtr><mtd \(attribute)><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>").width
        }
        #expect(try spanned("columnspan='2'") > spanned("") + 5)
        for value in ["0", "-1", "+2", "1.5", "bad", "", "NaN"] {
            #expect(try spanned("columnspan='\(value)'") == spanned(""), Comment(rawValue: value))
        }
        for value in ["20001", "999999999999999999999999999999999999"] {
            #expect(throws: MathLayoutError.limitExceeded(.tableWork)) { try innerBox("<mtable><mtr><mtd columnspan=\"\(value)\"><mi>x</mi></mtd></mtr></mtable>") }
        }
        let rows = { (count: Int, first: String) in "<mtable><mtr>\(first)</mtr>" + String(repeating: "<mtr/>", count: count - 1) + "</mtable>" }
        #expect(throws: MathLayoutError.limitExceeded(.tableWork), "a cell's area is bounded") { try innerBox(rows(201, "<mtd rowspan='201' columnspan='100'/>")) }
        let clipped = try innerBox("<mtable rowspacing=\"0\" columnspacing=\"0\"><mtr><mtd rowspan=\"20000\" columnspan=\"20000\"/></mtr></mtable>")
        #expect(clipped.width == 0)
        #expect(clipped.height == 0)
        #expect(throws: (any Error).self) { try typeset("<mtable columnspacing=\"3px\"><mtr><mtd columnspan=\"20000\"/></mtr></mtable>") }
    }
}
