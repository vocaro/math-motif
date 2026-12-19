import CoreGraphics
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableCellStretchTests {
    private func blue(_ body: String) throws -> CGRect { try #require(try inks(body)[.blue]) }
    private func arrow(_ attributes: String = "") -> String {
        "<mo mathcolor=\"blue\" \(attributes)>→</mo>"
    }

    @Test("testWholeCellVerticalOperatorCoversTallRowNeighbor") @MainActor func testWholeCellVerticalOperatorCoversTallRowNeighbor() throws {
        let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\" symmetric=\"false\">(</mo></mtd>"
            + "<mtd><mspace height=\"60px\" depth=\"20px\" width=\"10px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).height > 70)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testWholeCellHorizontalOperatorCoversColumnNeighbor") @MainActor func testWholeCellHorizontalOperatorCoversColumnNeighbor() throws {
        let body = "<mtable><mtr><mtd>\(arrow())</mtd></mtr>"
            + "<mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).width > 115)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testEmbellishedArrowKeepsExternalStretchWithItsLabel") @MainActor func testEmbellishedArrowKeepsExternalStretchWithItsLabel() throws {
        let body = "<mtable><mtr><mtd><munder>\(arrow())<mi>x</mi></munder></mtd></mtr>"
            + "<mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).width > 115)
    }

    @Test("testDisabledStretchAndMaximumSizeAreHonored") @MainActor func testDisabledStretchAndMaximumSizeAreHonored() throws {
        for attributes in ["stretchy=\"false\"", "maxsize=\"100%\""] {
            let body = "<mtable><mtr><mtd>\(arrow(attributes))</mtd></mtr>"
                + "<mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>"
            #expect(try blue(body).width < 40)
        }
    }

    @Test("testMultipleDirectCellExpressionsAreNotWholeCellOperators") @MainActor func testMultipleDirectCellExpressionsAreNotWholeCellOperators() throws {
        let body = "<mtable><mtr><mtd>\(arrow())<mi>x</mi></mtd></mtr>"
            + "<mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).width < 40)
    }

    @Test("testCrossingColumnSpanDoesNotStretchAnArrow") @MainActor func testCrossingColumnSpanDoesNotStretchAnArrow() throws {
        let body = "<mtable><mtr><mtd>\(arrow())</mtd><mtd><mi>x</mi></mtd></mtr>"
            + "<mtr><mtd columnspan=\"2\"><mspace width=\"120px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).width < 40)
    }

    @Test("testCrossingRowSpanDoesNotStretchAFence") @MainActor func testCrossingRowSpanDoesNotStretchAFence() throws {
        let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\">(</mo></mtd>"
            + "<mtd rowspan=\"2\"><mspace height=\"60px\" depth=\"20px\"/></mtd></mtr><mtr/></mtable>"
        #expect(try blue(body).height < 40)
    }

    @Test("testVerticalSpanCoversContainedRowsAndTheirGap") @MainActor func testVerticalSpanCoversContainedRowsAndTheirGap() throws {
        let body = "<mtable rowspacing=\"10px\"><mtr><mtd rowspan=\"2\"><mo mathcolor=\"blue\" symmetric=\"false\">(</mo></mtd>"
            + "<mtd><mspace height=\"30px\" depth=\"5px\"/></mtd></mtr>"
            + "<mtr><mtd><mspace height=\"30px\" depth=\"5px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).height > 70)
        assertBoxCoversInk(try typeset(body), body)
    }

    @Test("testWholeCellMinimumWidthUsesTheCoreNormalWidth") @MainActor func testWholeCellMinimumWidthUsesTheCoreNormalWidth() throws {
        let body = "<mtable><mtr><mtd>\(arrow("minsize=\"4\""))</mtd></mtr>"
            + "<mtr><mtd><mi>x</mi></mtd></mtr></mtable>"
        #expect(try blue(body).width > 60)
    }

    @Test("testLoneCellHorizontalOperatorHonorsMinimumSize") @MainActor func testLoneCellHorizontalOperatorHonorsMinimumSize() throws {
        #expect(try blue("<mtable><mtr><mtd>\(arrow("minsize=\"4\""))</mtd></mtr></mtable>").width > 60)
    }

    @Test("testAllStretchyRowTargetsNormalSizesBeforeMinimumBounds") @MainActor func testAllStretchyRowTargetsNormalSizesBeforeMinimumBounds() throws {
        let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\">(</mo></mtd>"
            + "<mtd><mo minsize=\"80px\">|</mo></mtd></mtr></mtable>"
        #expect(try blue(body).height < 40, "another operator's author minimum must not become this operator's target")
    }

    @Test("testTopAlignedCellDoesNotApplySymmetricStretching") @MainActor func testTopAlignedCellDoesNotApplySymmetricStretching() throws {
        let body = "<mtable rowalign=\"top\"><mtr><mtd><mo mathcolor=\"blue\" symmetric=\"true\">(</mo></mtd>"
            + "<mtd><mspace height=\"60px\"/></mtd></mtr></mtable>"
        #expect(try blue(body).height > 50)
        #expect(try blue(body).height < 80)
    }

    @Test("testLoneHorizontalOperatorFillsAuthoredColumnWidth") @MainActor func testLoneHorizontalOperatorFillsAuthoredColumnWidth() throws {
        let body = "<mtable columnwidth=\"100px\"><mtr><mtd>\(arrow())</mtd></mtr></mtable>"
        #expect(try blue(body).width > 95)
    }

    @Test("testVerticalStretchPreservesSharedGroupAlignmentAndReservedWidth") @MainActor func testVerticalStretchPreservesSharedGroupAlignmentAndReservedWidth() throws {
        let body = "<mtable groupalign='{right}' columnspacing='0'><mtr>"
            + "<mtd><mrow><maligngroup/><mo mathcolor='blue'>(<malignmark edge='right'/></mo></mrow></mtd>"
            + "<mtd><mspace width='10px' height='60px'/></mtd></mtr><mtr>"
            + "<mtd><mrow><maligngroup/><mspace width='80px' height='10px' mathbackground='red'/></mrow></mtd>"
            + "<mtd/></mtr></mtable>"
        let found = try inks(body), fence = try #require(found[.blue]), reference = try #require(found[.red])
        #expect(fence.height > 50)
        #expect(abs(fence.maxX - reference.maxX) <= 0.75)
        #expect(try abs(innerBox(body).width - 90) <= 0.01)
    }
}
