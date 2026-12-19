import CoreGraphics
import Foundation
@testable import MathMLMotif
import Testing

/// MathML 3 §3.5.1–3.5.4: vertical cell alignment and table/row/cell precedence.
@Suite(.timeLimit(.minutes(10))) struct TableRowAlignmentTests {
    private let tolerance: CGFloat = 0.001

    private func cell(_ ascent: CGFloat, _ descent: CGFloat, _ attributes: String = "") -> String {
        "<mtd \(attributes)><mspace width=\"10px\" height=\"\(ascent)px\" depth=\"\(descent)px\" mathbackground=\"red\"/></mtd>"
    }

    private func table(_ body: String) throws -> MathBox {
        try innerBox(#require(try mathML(body).children.first))
    }

    /// Exact colored backgrounds, y up, independent of rasterization and font smoothing.
    private func rectangles(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .rect(let rect, let color):
                color.components?.prefix(3).contains(where: { $0 > 0 }) == true
                    ? [rect.offsetBy(dx: origin.x, dy: origin.y)] : []
            case .box(let child, let point): rectangles(child, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    @Test("testAllAlignmentsWithUnequalCellHeights") @MainActor func testAllAlignmentsWithUnequalCellHeights() throws {
        for alignment in ["top", "bottom", "center", "baseline", "axis"] {
            let box = try table("<mtable align=\"baseline 1\" rowalign=\"\(alignment)\"><mtr>\(cell(30, 10))\(cell(10, 5))</mtr></mtable>")
            let rects = rectangles(box)
            #expect(rects.count == 2)
            #expect(abs(box.height - 40) <= tolerance, Comment(rawValue: alignment))
            switch alignment {
            case "top": #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
            case "bottom": #expect(abs(rects[0].minY - rects[1].minY) <= tolerance)
            case "center": #expect(abs(rects[0].midY - rects[1].midY) <= tolerance)
            default: #expect(abs((rects[0].minY + 10) - (rects[1].minY + 5)) <= tolerance)
            }
            #expect(rects[1].minY >= -box.descent - tolerance)
            #expect(rects[1].maxY <= box.ascent + tolerance)
        }
    }

    @Test("testEdgeAlignmentUsesTallestHeightInsteadOfIndependentBaselineExtents") @MainActor func testEdgeAlignmentUsesTallestHeightInsteadOfIndependentBaselineExtents() throws {
        for alignment in ["top", "bottom", "center"] {
            let box = try table("<mtable rowalign=\"\(alignment)\"><mtr>\(cell(30, 0))\(cell(0, 30))</mtr></mtable>")
            #expect(abs(box.height - 30) <= tolerance)
            #expect(abs(rectangles(box)[0].minY - rectangles(box)[1].minY) <= tolerance)
        }
        for alignment in ["", "rowalign=\"baseline\"", "rowalign=\"axis\""] {
            #expect(try abs(table("<mtable \(alignment)><mtr>\(cell(30, 0))\(cell(0, 30))</mtr></mtable>").height - 60) <= tolerance)
        }
    }

    @Test("testTableListRepeatsLastValueAndIgnoresExcess") @MainActor func testTableListRepeatsLastValueAndIgnoresExcess() throws {
        let row = "<mtr>\(cell(30, 10))\(cell(10, 5))</mtr>"
        let body = "<mtable rowalign=\"top bottom\">\(row)\(row)\(row)</mtable>"
        let rects = rectangles(try table(body))
        #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
        #expect(abs(rects[2].minY - rects[3].minY) <= tolerance)
        #expect(abs(rects[4].minY - rects[5].minY) <= tolerance)
        let excess = try table("<mtable rowalign=\"top bottom bottom center\">\(row)\(row)\(row)</mtable>")
        #expect(rects == rectangles(excess))
    }

    @Test("testMstyleSuppliesTableRowAlignmentDefaultsAndLists") @MainActor func testMstyleSuppliesTableRowAlignmentDefaultsAndLists() throws {
        let row = "<mtr>\(cell(30, 10))\(cell(10, 5))</mtr>"
        for alignment in ["top", "bottom", "center", "baseline", "axis", "top bottom"] {
            let styled = try table("<mstyle rowalign=\"\(alignment)\"><mtable>\(row)\(row)\(row)</mtable></mstyle>")
            let explicit = try table("<mtable rowalign=\"\(alignment)\">\(row)\(row)\(row)</mtable>")
            #expect(rectangles(styled) == rectangles(explicit), Comment(rawValue: alignment))
            #expect(abs(styled.height - explicit.height) <= tolerance)
        }
    }

    @Test("testExplicitTableRowAndCellAlignmentOverrideMstyleDefaults") @MainActor func testExplicitTableRowAndCellAlignmentOverrideMstyleDefaults() throws {
        let rows = "<mtr>\(cell(30, 10))\(cell(10, 5))</mtr>"
            + "<mtr rowalign=\"top\">\(cell(30, 10))\(cell(10, 5, "rowalign=\"center\""))</mtr>"
        let explicit = "<mtable rowalign=\"bottom\">\(rows)</mtable>"
        let styled = try table("<mstyle rowalign=\"top\">\(explicit)</mstyle>")
        #expect(rectangles(styled) == rectangles(try table(explicit)))
        // An mstyle inside a cell supplies nested table defaults, rather than changing its
        // enclosing cell's alignment in the explicit bottom-aligned table.
        let outer = "<mtable rowalign=\"bottom\"><mtr>\(cell(30, 10))"
            + "<mtd><mstyle rowalign=\"top\"><mspace width=\"10px\" height=\"10px\" depth=\"5px\" mathbackground=\"red\"/></mstyle></mtd></mtr></mtable>"
        let rects = rectangles(try table(outer))
        #expect(abs(rects[0].minY - rects[1].minY) <= tolerance)
    }

    @Test("testNestedMstyleDefaultsRestoreLexicallyAndTableOverridesDoNotLeak") @MainActor func testNestedMstyleDefaultsRestoreLexicallyAndTableOverridesDoNotLeak() throws {
        let row = "<mtr>\(cell(30, 10))\(cell(10, 5))</mtr>"
        func grid(_ attributes: String = "") -> String { "<mtable \(attributes)>\(row)</mtable>" }
        // The nested style sets bottom only for its table. An explicit center table must
        // not replace the outer top default for the following sibling either.
        let scoped = "<mstyle rowalign=\"top\">\(grid())<mstyle rowalign=\"bottom\">\(grid())</mstyle>"
            + grid("rowalign=\"center\"") + "<mstyle>\(grid())</mstyle></mstyle>" + grid()
        let expected = grid("rowalign=\"top\"") + grid("rowalign=\"bottom\"")
            + grid("rowalign=\"center\"") + grid("rowalign=\"top\"") + grid("rowalign=\"baseline\"")
        #expect(rectangles(try innerBox(scoped)) == rectangles(try innerBox(expected)))
        // Explicit alignment on the enclosing table is not a default for a nested table.
        let nested = "<mstyle rowalign=\"top\"><mtable rowalign=\"bottom\"><mtr><mtd>\(grid())</mtd></mtr></mtable></mstyle>"
        let rects = rectangles(try table(nested))
        #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
    }

    @Test("testRowAndCellOverridesIncludeMixedBaselineAndEdgeAlignment") @MainActor func testRowAndCellOverridesIncludeMixedBaselineAndEdgeAlignment() throws {
        let box = try table("<mtable align=\"baseline 1\" rowalign=\"bottom\"><mtr rowalign=\"top\">"
            + cell(30, 10) + cell(10, 5) + cell(10, 5, "rowalign=\"bottom\"")
            + cell(10, 5, "rowalign=\"center\"") + cell(10, 5, "rowalign=\"baseline\"") + "</mtr></mtable>")
        let rects = rectangles(box)
        #expect(abs(box.height - 40) <= tolerance)
        #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
        #expect(abs(rects[0].minY - rects[2].minY) <= tolerance)
        #expect(abs(rects[0].midY - rects[3].midY) <= tolerance)
        #expect(abs((rects[4].minY + 5) - 0) <= tolerance)
        // An edge-aligned cell can be taller than all baseline-aligned cells: the row grows.
        #expect(abs(box.ascent - 22.5) <= tolerance)
        #expect(abs(box.descent - 17.5) <= tolerance)
    }

    @Test("testInvalidAndEmptyOverridesFallBackToInheritedAlignment") @MainActor func testInvalidAndEmptyOverridesFallBackToInheritedAlignment() throws {
        let reference = try table("<mtable rowalign=\"top\"><mtr>\(cell(30, 10))\(cell(10, 5))</mtr></mtable>")
        for invalid in ["", "invalid", "top bottom"] {
            let box = try table("<mtable rowalign=\"top\"><mtr rowalign=\"\(invalid)\">\(cell(30, 10))\(cell(10, 5, "rowalign=\"\(invalid)\""))</mtr></mtable>")
            #expect(rectangles(box) == rectangles(reference))
        }
        let normalized = try table("<mtable rowalign=\" TOP \t\"><mtr rowalign=\"\n Top \t\">\(cell(30, 10))\(cell(10, 5, "rowalign=\" Top \t\""))</mtr></mtable>")
        #expect(rectangles(normalized) == rectangles(reference))
    }

    @Test("testAxisAlignmentAccountsForCellAndRowFontSizes") @MainActor func testAxisAlignmentAccountsForCellAndRowFontSizes() throws {
        let axis = constant(\.axisHeight)
        for alignment in ["baseline 1", "axis 1", "axis -1"] {
            let body = "<mtable align=\"\(alignment)\" rowalign=\"axis\"><mtr mathsize=\"40px\">"
                + cell(30, 10) + cell(10, 5, "mathsize=\"20px\"") + "</mtr></mtable>"
            let box = try table(body), rects = rectangles(box)
            let firstBaseline = rects[0].minY + 10, secondBaseline = rects[1].minY + 5
            #expect(abs((firstBaseline + 2 * axis) - (secondBaseline + axis)) <= tolerance)
            #expect(abs(firstBaseline - (alignment == "baseline 1" ? 0 : -axis)) <= tolerance)
            #expect(abs(box.height - 40) <= tolerance)
        }
        // Unlike baseline, axis aligns differently sized cells even without a row size override.
        let axisRects = rectangles(try table("<mtable align=\"axis 1\" rowalign=\"axis\"><mtr>"
            + cell(30, 10, "mathsize=\"40px\"") + cell(10, 5) + "</mtr></mtable>"))
        #expect(abs((axisRects[0].minY + 10) - (-axis)) <= tolerance)
        #expect(abs((axisRects[1].minY + 5) - 0) <= tolerance)
    }

    @Test("testFractionsAlignByFinalCellBoxes") @MainActor func testFractionsAlignByFinalCellBoxes() throws {
        let fraction = "<mfrac><mn>1</mn><mn>2</mn></mfrac>"
        for alignment in ["top", "bottom", "center"] {
            let body = "<mtable rowalign=\"\(alignment)\"><mtr><mtd mathbackground=\"red\"><mi>x</mi></mtd>"
                + "<mtd mathbackground=\"blue\">\(fraction)</mtd></mtr></mtable>"
            let box = try table(body), rects = rectangles(box)
            #expect(rects.count == 2)
            #expect(abs(box.height - max(rects[0].height, rects[1].height)) <= tolerance)
            switch alignment {
            case "top": #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
            case "bottom": #expect(abs(rects[0].minY - rects[1].minY) <= tolerance)
            default: #expect(abs(rects[0].midY - rects[1].midY) <= tolerance)
            }
            assertBoxCoversInk(try typeset(body), alignment)
        }
    }

    @Test("testLabelsInheritRowAlignmentAndAcceptCellOverrides") @MainActor func testLabelsInheritRowAlignmentAndAcceptCellOverrides() throws {
        for side in ["left", "right"] {
            for alignment in ["top", "bottom", "center", "baseline", "axis"] {
                let body = "<mtable side=\"\(side)\" rowalign=\"\(alignment)\"><mlabeledtr>"
                    + cell(10, 5) + cell(30, 10) + "</mlabeledtr></mtable>"
                let rects = rectangles(try table(body)) // grid cell followed by label
                switch alignment {
                case "top": #expect(abs(rects[0].maxY - rects[1].maxY) <= tolerance)
                case "bottom": #expect(abs(rects[0].minY - rects[1].minY) <= tolerance)
                case "center": #expect(abs(rects[0].midY - rects[1].midY) <= tolerance)
                default: #expect(abs((rects[0].minY + 10) - (rects[1].minY + 5)) <= tolerance)
                }
                assertBoxCoversInk(try typeset(body), body)
            }
            let overridden = rectangles(try table("<mtable side=\"\(side)\" rowalign=\"baseline\"><mlabeledtr rowalign=\"top\">"
                + cell(10, 5, "rowalign=\"bottom\"") + cell(30, 10) + "</mlabeledtr></mtable>"))
            #expect(abs(overridden[0].minY - overridden[1].minY) <= tolerance)
        }
    }

    @Test("testSpacingRulesAndFramesFollowAlignedRowHeight") @MainActor func testSpacingRulesAndFramesFollowAlignedRowHeight() throws {
        let body = "<mtable align=\"top\" rowalign=\"top bottom\" rowspacing=\"8px\" frame=\"solid\" framespacing=\"4px 6px\" rowlines=\"solid\">"
            + "<mtr>\(cell(30, 0))\(cell(0, 30))</mtr><mtr>\(cell(10, 5))\(cell(30, 0))</mtr></mtable>"
        let box = try table(body), rects = rectangles(box)
        #expect(abs(box.ascent - 0) <= tolerance)
        #expect(abs(box.descent - 80) <= tolerance)
        #expect(abs(rects[0].maxY - (-6)) <= tolerance)
        #expect(abs(rects[2].minY - (-74)) <= tolerance)
        let paths = box.items.compactMap { item -> CGPath? in
            if case .path(let path, _, _, _) = item { return path }
            return nil
        }
        #expect(paths.count == 1)
        var horizontal: [CGFloat] = []
        paths[0].applyWithBlock { element in
            if element.pointee.type == .addLineToPoint { horizontal.append(element.pointee.points[0].y) }
        }
        #expect(horizontal.contains { abs($0 + 40) < tolerance }, "rule is halfway between final rows")
        let ink = try #require(box.inkBounds)
        #expect(abs(ink.maxY - box.ascent) <= tolerance)
        #expect(abs(ink.minY - (-box.descent)) <= tolerance)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testTallLabelsAndCellAxisOverridesStayInsideFramedRows") @MainActor func testTallLabelsAndCellAxisOverridesStayInsideFramedRows() throws {
        for alignment in ["top", "bottom", "center", "baseline", "axis"] {
            let body = "<mtable rowalign=\"\(alignment)\" side=\"left\" frame=\"dashed\" rowlines=\"solid\" rowspacing=\"8px\">"
                + "<mlabeledtr>" + cell(50, 20, "mathsize=\"40px\" rowalign=\"axis\"")
                + cell(10, 5) + "</mlabeledtr><mtr>" + cell(10, 5) + "</mtr></mtable>"
            let box = try table(body), rects = rectangles(box), ink = try #require(box.inkBounds)
            #expect(rects[1].minY - rects[2].maxY >= 8 - tolerance, "the tall label cannot overlap the following row")
            #expect(ink.minY >= -box.descent - tolerance)
            #expect(ink.maxY <= box.ascent + tolerance)
            assertBoxCoversInk(try typeset(body), body)
        }
    }

    @Test("testWrappingPrecedesVerticalAlignment") @MainActor func testWrappingPrecedesVerticalAlignment() throws {
        let text = "<mtext mathcolor=\"red\">alpha beta gamma delta epsilon zeta eta theta</mtext>"
        let fraction = "<mfrac mathcolor=\"blue\"><mn>1</mn><mn>2</mn></mfrac>"
        let textBox = try innerBox(text), fractionBox = try innerBox(fraction)
        let textInk = try #require(textBox.inkBounds), fractionInk = try #require(fractionBox.inkBounds)
        for alignment in ["top", "bottom", "center", "baseline", "axis"] {
            let body = "<mtable rowalign=\"\(alignment)\"><mtr><mtd>\(text)</mtd><mtd>\(fraction)</mtd></mtr></mtable>"
            let natural = try typeset(body)
            let wrapped = try MathLayout(mathML(body), style: MathStyle(fontSize: em, color: black), maximumWidth: 130)
            #expect(wrapped.rows.count == 1)
            #expect(wrapped.width <= 130.001)
            #expect(height(wrapped) > height(natural) + em)
            let rendering = Rendering(wrapped)
            let red = try #require(rendering.bounds(.red)), blue = try #require(rendering.bounds(.blue))
            // Text line boxes follow their ink; the fraction's rule can have a small box/ink gap.
            switch alignment {
            case "top": #expect(abs(red.maxY - (blue.maxY + fractionBox.ascent - fractionInk.maxY)) <= 0.6)
            case "bottom": #expect(abs(red.minY - (blue.minY - fractionBox.descent - fractionInk.minY)) <= 0.6)
            case "center": #expect(abs(red.midY - (blue.midY + (fractionBox.ascent - fractionBox.descent) / 2 - fractionInk.midY)) <= 0.6)
            default: #expect(abs((red.maxY - textInk.maxY) - (blue.maxY - fractionInk.maxY)) <= 0.6)
            }
            assertBoxCoversInk(wrapped, alignment, rendering: rendering)
        }
    }

    @Test("testForcedBreaksUseFinalCellHeight") @MainActor func testForcedBreaksUseFinalCellHeight() throws {
        let body = "<mtable rowalign=\"bottom\"><mtr><mtd><mi mathcolor=\"red\">alpha</mi><mspace linebreak=\"newline\"/><mi mathcolor=\"red\">beta</mi></mtd>"
            + "<mtd><mi mathcolor=\"blue\">x</mi></mtd></mtr></mtable>"
        let layout = try typeset(body), rendering = Rendering(layout)
        let red = try #require(rendering.bounds(.red)), blue = try #require(rendering.bounds(.blue))
        #expect(red.height > blue.height + em * 0.8)
        #expect(abs(red.minY - blue.minY) <= 0.6)
        assertBoxCoversInk(layout, body, rendering: rendering)
    }
}
