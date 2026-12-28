import CoreGraphics
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableSizingTests {
    private func cell(_ width: CGFloat, _ height: CGFloat = 10, _ depth: CGFloat = 0,
                      color: String = "red", attributes: String = "") -> String {
        "<mtd \(attributes)><mspace width=\"\(width)px\" height=\"\(height)px\" depth=\"\(depth)px\" mathbackground=\"\(color)\"/></mtd>"
    }
    private func layout(_ body: String, _ width: CGFloat, maxwidth: String? = nil) throws -> MathLayout {
        try MathLayout(mathML(body, attributes: maxwidth.map { "maxwidth=\"\($0)\"" } ?? ""),
                       style: MathStyle(fontSize: em, color: black), maximumWidth: width)
    }

    @Test("testEqualColumnsSolveSpanningConstraintIncludingInternalGap") @MainActor func testEqualColumnsSolveSpanningConstraintIncludingInternalGap() throws {
        for direction in ["ltr", "rtl"] {
            let body = "<mtable dir=\"\(direction)\" equalcolumns=\"true\" columnspacing=\"4px\" rowspacing=\"0\"><mtr>"
                + cell(64, attributes: "columnspan=\"2\"") + "</mtr><mtr>"
                + cell(10, color: "blue") + cell(20, color: "lime") + "</mtr></mtable>"
            #expect(try abs(innerBox(body).width - 64) <= 0.001)
            let found = try inks(body)
            let blue = try #require(found[.blue]), green = try #require(found[.green])
            #expect(abs(abs(blue.midX - green.midX) - 34) <= 0.6)
            assertBoxCoversInk(try typeset(body), body)
        }
    }

    @Test("testEqualRowsPreserveBaselineOffsetsAndExcludeInterRowGaps") @MainActor func testEqualRowsPreserveBaselineOffsetsAndExcludeInterRowGaps() throws {
        let body = "<mtable equalrows=\"true\" columnspacing=\"0\" rowspacing=\"5px\"><mtr>"
            + cell(10, 20, 10) + cell(10, 10, 5, color: "blue") + "</mtr><mtr>"
            + cell(10, 10, 0, color: "lime") + "</mtr></mtable>"
        let box = try innerBox(body), found = try inks(body)
        #expect(abs(box.height - 65) <= 0.001)
        #expect(try abs((#require(found[.red]).maxY - #require(found[.blue]).maxY) - 10) <= 0.6)
        #expect(try abs(#require(found[.green]).maxY - (box.ascent - 45)) <= 0.6)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testAbsoluteRelativePercentageAndFitWidthsHaveIndependentGeometry") @MainActor func testAbsoluteRelativePercentageAndFitWidthsHaveIndependentGeometry() throws {
        let row = "<mtr>" + cell(10) + cell(10, color: "blue") + cell(10, color: "lime") + "</mtr>"
        let body = "<mtable width=\"200px\" columnwidth=\"2em 25% fit\" columnspacing=\"5px\" columnalign=\"left\">" + row + "</mtable>"
        let box = try innerBox(body), found = try inks(body)
        #expect(abs(box.width - 200) <= 0.001)
        #expect(try abs(#require(found[.blue]).minX - 45) <= 0.6)
        #expect(try abs(#require(found[.green]).minX - 100) <= 0.6)
        let half = "<mtable width=\"50%\" columnwidth=\"auto fit\" columnspacing=\"0\"><mtr>" + cell(20) + cell(20) + "</mtr></mtable>"
        #expect(try abs(layout(half, 200).width - 100) <= 0.001)
        #expect(try abs(layout(half.replacingOccurrences(of: "50%", with: "0.5"), 200).width - 100) <= 0.001)
        #expect(try abs(innerBox(half).width - 40) <= 0.001, "no finite host means an unresolved relative table width is auto")
    }

    @Test("testFixedColumnListRepeatsAndContentMinimaBeatHostAndAuthoredWidths") @MainActor func testFixedColumnListRepeatsAndContentMinimaBeatHostAndAuthoredWidths() throws {
        let body = "<mtable width=\"200px\" columnwidth=\"25px 35px\" columnspacing=\"4px\"><mtr>"
            + cell(10) + cell(10) + cell(10) + "</mtr></mtable>"
        // Three fixed columns total 95px, plus two gaps. A desired width distributes excess.
        #expect(try abs(innerBox(body).width - 200) <= 0.001)
        let narrow = try layout(body, 20)
        #expect(abs(narrow.width - 103) <= 0.001)
        #expect(abs(narrow.widestUnbreakableWidth - 103) <= 0.001)
        #expect(try abs(layout(body, narrow.widestUnbreakableWidth).width - 103) <= 0.001)
        let content = "<mtable width=\"10px\" columnwidth=\"5px\" columnspacing=\"0\"><mtr>" + cell(30) + "</mtr></mtable>"
        #expect(try abs(layout(content, 1).width - 30) <= 0.001)
        #expect(try abs(layout(body, 300, maxwidth: "120px").width - 120) <= 0.001)
    }

    @Test("testExplicitColumnWidthWrapsWithoutHostAndHandlesNestedTablesAndForcedBreaks") @MainActor func testExplicitColumnWidthWrapsWithoutHostAndHandlesNestedTablesAndForcedBreaks() throws {
        let text = "<mtext>alpha beta gamma delta epsilon zeta eta</mtext>"
        let table = "<mtable columnwidth=\"70px\" columnspacing=\"0\" frame=\"solid\" framespacing=\"2px 2px\"><mtr><mtd>" + text + "</mtd></mtr></mtable>"
        #expect(try abs(innerBox(table).width - 74) <= 0.01)
        #expect(try innerBox(table).height > innerBox(text).height * 2)
        assertBoxCoversInk(try typeset(table), table)
        let nested = "<mtable width=\"110px\" columnwidth=\"fit\"><mtr><mtd>" + table + "</mtd></mtr></mtable>"
        #expect(try abs(layout(nested, 100).width - 100) <= 0.01)
        assertBoxCoversInk(try layout(nested, 100), nested)
        let forced = "<mtable equalcolumns=\"true\" columnwidth=\"40px\" columnspacing=\"4px\"><mtr><mtd><mi>a</mi><mspace linebreak=\"newline\"/><mi>b</mi></mtd>" + cell(20) + "</mtr></mtable>"
        #expect(try abs(innerBox(forced).width - 84) <= 0.01)
        assertBoxCoversInk(try layout(forced, 84), forced)
    }

    @Test("testOverlapLabelsReserveNoGutterAndKeepDrawingInsideReportedBounds") @MainActor func testOverlapLabelsReserveNoGutterAndKeepDrawingInsideReportedBounds() throws {
        for direction in ["ltr", "rtl"] {
            for side in ["leftoverlap", "rightoverlap"] {
                for alignment in ["top", "baseline"] {
                    let body = "<mtable dir=\"\(direction)\" side=\"\(side)\" minlabelspacing=\"3px\" rowalign=\"\(alignment)\" columnspacing=\"0\"><mlabeledtr>"
                        + cell(6, color: "blue", attributes: "columnspan=\"4\"") + cell(40) + "</mlabeledtr></mtable>"
                    let whole = try layout(body, 40), rendering = Rendering(whole)
                    let red = try #require(rendering.bounds(.red)), label = try #require(rendering.bounds(.blue))
                    #expect(abs(whole.width - 40) <= 0.01)
                    #expect(abs(label.minX - (side == "leftoverlap" ? 0 : 34)) <= 0.6)
                    if alignment == "top" { #expect(label.minY > red.maxY + 2) }
                    else { #expect(label.maxY < red.minY - 2) }
                    assertBoxCoversInk(whole, body)
                    // A line with room for the labels has them beside the table: 40, 3 and 6 wide.
                    let beside = try layout(body, 49), room = Rendering(beside)
                    #expect(abs(beside.width - 49) <= 0.01)
                    #expect(try abs(#require(room.bounds(.blue)).minX - (side == "leftoverlap" ? 0 : 43)) <= 0.6)
                    #expect(try abs(#require(room.bounds(.red)).minX - (side == "leftoverlap" ? 9 : 0)) <= 0.6)
                }
            }
        }
        let wide = "<mtable side=\"rightoverlap\" columnspacing=\"0\"><mlabeledtr>" + cell(80, color: "blue") + cell(40) + "</mlabeledtr></mtable>"
        let layout = try layout(wide, 1)
        #expect(abs(layout.width - 80) <= 0.01)
        #expect(abs(layout.widestUnbreakableWidth - 80) <= 0.01)
        assertBoxCoversInk(layout, wide)
    }

    @Test("testAuthoredTableWidthAndColumnPercentagesExcludeIndependentLabelGutter") @MainActor func testAuthoredTableWidthAndColumnPercentagesExcludeIndependentLabelGutter() throws {
        let body = "<mtable width=\"100px\" columnwidth=\"50% fit\" side=\"left\" columnspacing=\"0\" minlabelspacing=\"3px\" columnalign=\"left\"><mlabeledtr>"
            + cell(6, color: "black") + cell(10) + cell(10, color: "blue") + "</mlabeledtr></mtable>"
        let found = try inks(body)
        #expect(try abs(innerBox(body).width - 109) <= 0.01)
        #expect(try abs(#require(found[.red]).minX - 9) <= 0.6)
        #expect(try abs(#require(found[.blue]).minX - 59) <= 0.6)
        #expect(try abs(layout(body, 100).width - 100) <= 0.01)
        assertBoxCoversInk(try layout(body, 100), body)
    }

    @Test("testOversubscribedAndMalformedSizingStayBoundedAndRepeatable") @MainActor func testOversubscribedAndMalformedSizingStayBoundedAndRepeatable() throws {
        for values in ["80% 80%", "100000000% fit", "-20px nonsense", "1width auto", "nanpx inf%"] {
            let body = "<mtable width=\"100px\" columnwidth=\"\(values)\" columnspacing=\"4px\" equalrows=\"true\"><mtr>" + cell(20) + cell(20) + "</mtr></mtable>"
            let first = try layout(body, 100), second = try layout(body, 100)
            #expect(first.width <= 100.01)
            #expect(abs(first.width - second.width) <= 0.001)
            #expect(abs(height(first) - height(second)) <= 0.001)
            assertBoxCoversInk(first, body)
        }
    }

    @Test("testSizedGroupedColumnsKeepSharedMarkGeometryInBothDirections") @MainActor func testSizedGroupedColumnsKeepSharedMarkGeometryInBothDirections() throws {
        for direction in ["ltr", "rtl"] {
            let first = cell(10) + "<malignmark/>" + cell(20, color: "blue")
            let second = cell(30, color: "lime") + "<malignmark/>" + cell(10, color: "black")
            // Use the colored struts themselves as group children, rather than nested cells.
            let a = first.replacingOccurrences(of: "<mtd >", with: "").replacingOccurrences(of: "</mtd>", with: "")
            let b = second.replacingOccurrences(of: "<mtd >", with: "").replacingOccurrences(of: "</mtd>", with: "")
            let body = "<mtable dir=\"\(direction)\" columnwidth=\"70px\" columnspacing=\"0\"><mtr><mtd><maligngroup/>" + a
                + "</mtd></mtr><mtr><mtd><maligngroup/>" + b + "</mtd></mtr></mtable>"
            let found = try inks(body)
            let red = try #require(found[.red]), green = try #require(found[.green]), blue = try #require(found[.blue])
            #expect(try abs(innerBox(body).width - 70) <= 0.01)
            if direction == "ltr" {
                #expect(abs(red.maxX - 40) <= 0.6)
                #expect(abs(green.maxX - red.maxX) <= 0.6)
                #expect(abs(blue.minX - red.maxX) <= 0.6)
            } else {
                #expect(abs(red.minX - green.minX) <= 0.6)
                #expect(abs(blue.maxX - red.minX) <= 0.6)
            }
            let narrow = try layout(body, 1)
            #expect(abs(narrow.widestUnbreakableWidth - 70) <= 0.01)
            assertBoxCoversInk(narrow, body)
        }
    }

    @Test("testEqualTracksWithCombinedSpansFramesAndRulesKeepExactWidth") @MainActor func testEqualTracksWithCombinedSpansFramesAndRulesKeepExactWidth() throws {
        for direction in ["ltr", "rtl"] {
            let body = "<mtable dir=\"\(direction)\" width=\"160px\" equalcolumns=\"true\" equalrows=\"true\" frame=\"solid\" framespacing=\"2px 2px\" rowlines=\"solid\" columnlines=\"dashed\" columnspacing=\"4px\" rowspacing=\"5px\"><mtr>"
                + cell(90, 10, 40, attributes: "rowspan=\"2\" columnspan=\"2\"") + cell(10, color: "blue")
                + "</mtr><mtr>" + cell(10, color: "lime") + "</mtr></mtable>"
            let first = try layout(body, 160), again = try layout(body, 160)
            #expect(abs(first.width - 160) <= 0.01)
            #expect(abs(first.width - again.width) <= 0.01)
            #expect(abs(height(first) - height(again)) <= 0.01)
            let minimum = try layout(body, 1)
            #expect(try layout(body, minimum.widestUnbreakableWidth).width <= minimum.widestUnbreakableWidth + 0.01)
            assertBoxCoversInk(first, body)
            assertBoxCoversInk(minimum, body)
        }
        #expect(try abs(innerBox("<mtable width=\"100px\"/>").width - 100) <= 0.01)
    }

    @Test("testAuthoredSizingRetainsOccupancyAndStretchWorkLimits") @MainActor func testAuthoredSizingRetainsOccupancyAndStretchWorkLimits() throws {
        let huge = "<mtable equalcolumns=\"true\" width=\"100%\"><mtr>" + cell(1, attributes: "columnspan=\"20001\"") + "</mtr></mtable>"
        let hugeError = #expect(throws: (any Error).self) { try layout(huge, 100) }
        if let hugeError {
            if case MathLayoutError.limitExceeded(.tableWork) = hugeError {} else { Issue.record("unexpected \(hugeError)") }
        }
        let many = "<mtable columnwidth=\"fit\"><mtr>" + String(repeating: "<mtd><mo>(</mo></mtd>", count: 500) + "</mtr></mtable>"
        let manyError = #expect(throws: (any Error).self) { try layout(many, 100) }
        if let manyError {
            if case MathLayoutError.limitExceeded(.tableWork) = manyError {} else { Issue.record("unexpected \(manyError)") }
        }
    }
}
