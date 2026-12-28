import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// MathML 3 3.5.5: exact space geometry plus the specification's seven-group equations.
@Suite(.timeLimit(.minutes(10))) struct AlignmentGroupTests {
    private func space(_ width: Int, _ color: String) -> String {
        "<mspace width='\(width)em' height='1em' mathbackground='\(color)'/>"
    }
    private func row(_ body: String, attributes: String = "", cell: String = "") -> String {
        "<mtr \(attributes)><mtd \(cell)>\(body)</mtd></mtr>"
    }
    private func table(_ first: String, _ second: String, attributes: String = "") -> String {
        "<mtable \(attributes)>\(row(first))\(row(second))</mtable>"
    }
    private func rectangles(_ box: MathBox) -> [CGRect] {
        var found: [CGRect] = []
        func visit(_ box: MathBox, at origin: CGPoint) {
            for item in box.items {
                switch item {
                case .rect(let rect, _): found.append(rect.offsetBy(dx: origin.x, dy: origin.y))
                case .box(let box, let point): visit(box, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
                default: break
                }
            }
        }
        visit(box, at: .zero)
        return found
    }
    private func runs(_ box: MathBox) -> [(run: GlyphRun, origin: CGPoint)] {
        var found: [(GlyphRun, CGPoint)] = []
        func visit(_ box: MathBox, at origin: CGPoint) {
            for item in box.items {
                switch item {
                case .glyphs(let run): found.append((run, origin))
                case .box(let box, let point): visit(box, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
                default: break
                }
            }
        }
        visit(box, at: .zero)
        return found
    }
    private var first: String { "<maligngroup/>" + space(1, "red") + "<maligngroup/>" + space(2, "blue") }
    private var second: String { "<maligngroup/>" + space(3, "lime") + "<maligngroup/>" + space(1, "black") }

    @Test("testLeftRightAndCenterSideWidths") @MainActor func testLeftRightAndCenterSideWidths() throws {
        for (alignment, redX) in [("left", 0.0), ("right", 2.0), ("center", 1.0)] {
            let box = try innerBox(table(first, second, attributes: "groupalign='{\(alignment) left}'"))
            #expect(abs(box.width - (5 * em)) <= 0.001)
            let rects = rectangles(box)
            #expect(rects.count == 4)
            #expect(abs(rects[0].minX - (redX * em)) <= 0.001)
            #expect(abs(rects[1].minX - (3 * em)) <= 0.001)
            #expect(abs(rects[2].minX - 0) <= 0.001)
            #expect(abs(rects[3].minX - (3 * em)) <= 0.001)
        }
    }

    @Test("testExplicitMarksOverrideAutomaticPointsAndIgnoreExtraMarks") @MainActor func testExplicitMarksOverrideAutomaticPointsAndIgnoreExtraMarks() throws {
        let a = "<maligngroup/>" + space(1, "red") + "<malignmark edge='right'/>" + space(2, "blue") + "<malignmark/>"
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark/>" + space(1, "black")
        let box = try innerBox(table(a, b, attributes: "groupalign='{left}'"))
        let rects = rectangles(box)
        #expect(abs(box.width - (5 * em)) <= 0.001)
        #expect(abs(rects[0].minX - (2 * em)) <= 0.001)
        #expect(abs(rects[1].minX - rects[3].minX) <= 0.001)
    }

    @Test("testGroupsCanCrossNestedRows") @MainActor func testGroupsCanCrossNestedRows() throws {
        let a = "<mrow><mrow><maligngroup/>" + space(1, "red") + "</mrow><maligngroup/><mrow>" + space(2, "blue") + "</mrow></mrow>"
        let b = "<mstyle><maligngroup/>" + space(3, "lime") + "<mrow><maligngroup/>" + space(1, "black") + "</mrow></mstyle>"
        let box = try innerBox(table(a, b, attributes: "groupalign='{right left}'"))
        let rects = rectangles(box)
        #expect(abs(box.width - (5 * em)) <= 0.001)
        #expect(abs(rects[0].minX - (2 * em)) <= 0.001)
        #expect(abs(rects[1].minX - rects[3].minX) <= 0.001)
    }

    @Test("testCellRowAndGroupInheritanceAndRepeatedLists") @MainActor func testCellRowAndGroupInheritanceAndRepeatedLists() throws {
        let body = "<mtable groupalign='{left}'>"
            + row(first, attributes: "groupalign='{right left}'")
            + row(second, cell: "groupalign='right left'") + "</mtable>"
        #expect(abs(rectangles(try innerBox(body))[0].minX - (2 * em)) <= 0.001)
        let explicit = first.replacingOccurrences(of: "<maligngroup/>", with: "<maligngroup groupalign='right'/>")
        let rects = rectangles(try innerBox(table(explicit, second, attributes: "groupalign='{right}'")))
        #expect(abs(rects[0].minX - (2 * em)) <= 0.001)
        #expect(abs(rects[1].maxX - rects[3].maxX) <= 0.001)
    }

    @Test("testStyleGroupalignDefaultsApplyToTablesAndCanBeOverridden") @MainActor func testStyleGroupalignDefaultsApplyToTablesAndCanBeOverridden() throws {
        let styled = "<mstyle groupalign='{right left}'>" + table(first, second) + "</mstyle>"
        #expect(abs(rectangles(try innerBox(styled))[0].minX - (2 * em)) <= 0.001)
        let overridden = "<mstyle groupalign='{right left}'>" + table(first, second, attributes: "groupalign='{left}'") + "</mstyle>"
        #expect(abs(rectangles(try innerBox(overridden))[0].minX - 0) <= 0.001)
    }

    @Test("testDeferredStretchyChildrenKeepSourceFirstMarkPriority") @MainActor func testDeferredStretchyChildrenKeepSourceFirstMarkPriority() throws {
        let element = try mathML("<mrow><mo>(<malignmark/></mo><mn>123<malignmark/></mn><mspace height='3em'/></mrow>").children[0]
        let marked = try markedBox(element)
        guard case .glyphs(let digits) = try #require(marked.box.items.last) else { return }
        #expect(abs(marked.mark - digits.positions[0].x) <= 0.001, "after the fence, which is laid out last")
    }

    @Test("testIndependentColumnsRepeatTheLastBracedList") @MainActor func testIndependentColumnsRepeatTheLastBracedList() throws {
        let body = "<mtable columnspacing='0' groupalign='{right} {left}'>"
            + "<mtr><mtd>\(first)</mtd><mtd>\(first)</mtd><mtd>\(first)</mtd></mtr>"
            + "<mtr><mtd>\(second)</mtd><mtd>\(second)</mtd><mtd>\(second)</mtd></mtr></mtable>"
        let rects = rectangles(try innerBox(body))
        #expect(abs(rects[0].minX - (2 * em)) <= 0.001)
        #expect(abs(rects[2].minX - (5 * em)) <= 0.001)
        #expect(abs(rects[4].minX - (10 * em)) <= 0.001)
    }

    @Test("testMissingAndEmptyGroupsAndUnalignedHeading") @MainActor func testMissingAndEmptyGroupsAndUnalignedHeading() throws {
        let a = "<maligngroup/>" + space(1, "red")
        let box = try innerBox(table(a, second))
        #expect(abs(box.width - (4 * em)) <= 0.001)
        let empty = "<maligngroup/><maligngroup/>" + space(1, "red")
        let rects = rectangles(try innerBox(table(empty, second)))
        #expect(abs(rects[0].minX - (3 * em)) <= 0.001, "empty first group remains a distinct source group")
        let heading = "<mtable>" + row(space(10, "black")) + row(first) + row(second) + "</mtable>"
        let shifted = rectangles(try innerBox(heading))
        #expect(abs(shifted[1].minX - (2.5 * em)) <= 0.001)
        #expect(abs(shifted[2].minX - shifted[4].minX) <= 0.001)
    }

    @Test("testLabelsDoNotChangeGroupWidthsOrColumnIndices") @MainActor func testLabelsDoNotChangeGroupWidthsOrColumnIndices() throws {
        let body = "<mtable groupalign='{right left}'>"
            + "<mlabeledtr><mtd>" + space(10, "black") + "</mtd><mtd>\(first)</mtd></mlabeledtr>"
            + row(second) + "</mtable>"
        let rects = rectangles(try innerBox(body))
        #expect(abs(rects[0].minX - (2 * em)) <= 0.001)
        #expect(abs(rects[1].minX - rects[4].minX) <= 0.001)
    }

    @Test("testExplicitTokenMarkPositionsAreRetainedWithoutChangingText") @MainActor func testExplicitTokenMarkPositionsAreRetainedWithoutChangingText() throws {
        let parsed = try mathML("<mn>12<malignmark/>.3<malignmark edge='right'/></mn>").children[0]
        #expect(parsed.text == "12.3")
        #expect(parsed.children.map(\.tokenTextOffset) == [2, 4])
        let body = table("<maligngroup/><mn>12<malignmark/>.3</mn>", "<maligngroup/><mn>4<malignmark/>.56</mn>")
        let drawn = runs(try innerBox(body))
        #expect(abs((drawn[0].origin.x + drawn[0].run.positions[2].x) - (drawn[1].origin.x + drawn[1].run.positions[1].x)) <= 0.001)
        #expect(try abs(typeset("<mn>12<malignmark/>.3</mn>").width - typeset("<mn>12.3</mn>").width) <= 0.001)
    }

    @Test("testDecimalPointAndInheritedCommaAlignAtTheFirstNumber") @MainActor func testDecimalPointAndInheritedCommaAlignAtTheFirstNumber() throws {
        for decimal in [".", ","] {
            let numbers = table("<maligngroup/><mn>12\(decimal)3</mn>", "<maligngroup/><mn>4\(decimal)56</mn>", attributes: "groupalign='{decimalpoint}'")
            let drawn = runs(try innerBox("<mstyle decimalpoint='\(decimal)'>\(numbers)</mstyle>"))
            #expect(abs((drawn[0].origin.x + drawn[0].run.positions[2].x) - (drawn[1].origin.x + drawn[1].run.positions[1].x)) <= 0.001)
        }
        let noDecimal = table("<maligngroup/><mn>12</mn>", "<maligngroup/><mn>4.56</mn>", attributes: "groupalign='{decimalpoint}'")
        let drawn = runs(try innerBox(noDecimal))
        #expect(abs((drawn[0].origin.x + drawn[0].run.positions[0].x + (try innerBox("<mn>12</mn>")).width) - (drawn[1].origin.x + drawn[1].run.positions[1].x)) <= 0.001)
    }

    @Test("testSpecificationSevenGroupSimultaneousEquations") @MainActor func testSpecificationSevenGroupSimultaneousEquations() throws {
        func equation(_ a: String, _ sign: String, _ b: String, _ rhs: String) -> String {
            "<mrow><mrow><mrow><maligngroup/><mn>\(a)</mn><mo>&#x2062;</mo><maligngroup/><mi>x</mi></mrow>"
                + "<maligngroup/><mo>\(sign)</mo><mrow><maligngroup/><mn>\(b)</mn><mo>&#x2062;</mo><maligngroup/><mi>y</mi></mrow></mrow>"
                + "<maligngroup/><mo>=</mo><maligngroup/>\(rhs)</mrow>"
        }
        for direction in ["ltr", "rtl"] {
            let body = table(equation("8.44", "+", "55", "<mn>0</mn>"), equation("3.1", "-", "0.7", "<mrow><mo>-</mo><mn>1.1</mn></mrow>"),
                             attributes: "dir='\(direction)' groupalign='{decimalpoint left left decimalpoint left left decimalpoint}'")
            let drawn = runs(try innerBox(body))
            // 7 runs in the first equation, 8 in the second (the negative constant adds a sign).
            #expect(drawn.count == 15)
            guard drawn.count == 15 else { return }
            #expect(abs((drawn[0].origin.x + drawn[0].run.positions[1].x) - (drawn[7].origin.x + drawn[7].run.positions[1].x)) <= 0.001)
            for (a, b) in [(1, 8), (2, 9), (4, 11), (5, 12)] {
                #expect(abs((drawn[a].origin.x + drawn[a].run.positions[0].x) - (drawn[b].origin.x + drawn[b].run.positions[0].x)) <= 0.001)
            }
            #expect(try abs((drawn[3].origin.x + drawn[3].run.positions[0].x + innerBox("<mn>55</mn>").width) - (drawn[10].origin.x + drawn[10].run.positions[1].x)) <= 0.001)
        }
    }

    @Test("testAlignmentScopesAndNestedMarks") @MainActor func testAlignmentScopesAndNestedMarks() throws {
        let inert = try innerBox(table(first, second, attributes: "alignmentscope='false'"))
        #expect(abs(inert.width - (4 * em)) <= 0.001)
        let scoped = "<mtable alignmentscope='false true' columnspacing='0'><mtr><mtd>\(first)</mtd><mtd>\(first)</mtd></mtr>"
            + "<mtr><mtd>\(second)</mtd><mtd>\(second)</mtd></mtr></mtable>"
        #expect(try abs(innerBox(scoped).width - (9 * em)) <= 0.001)
        func inner(_ width: Int, _ scope: String) -> String {
            "<mtable alignmentscope='\(scope)'>" + row(space(width, "red") + "<malignmark edge='right'/>" + space(1, "blue")) + "</mtable>"
        }
        let a = "<maligngroup/>" + inner(1, "false")
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark edge='right'/>" + space(1, "black")
        let rects = rectangles(try innerBox(table(a, b)))
        #expect(abs(rects[1].minX - rects[3].minX) <= 0.001)
        let opaque = rectangles(try innerBox(table("<maligngroup/>" + inner(1, "true"), b)))
        #expect(opaque[1].minX != opaque[3].minX)
    }

    @Test("testDistinctSpanScopesAndUnbreakableGroupsKeepTheirNaturalWidths") @MainActor func testDistinctSpanScopesAndUnbreakableGroupsKeepTheirNaturalWidths() throws {
        let span = "<mtable>" + row(first, cell: "columnspan='2'") + row(second, cell: "rowspan='2'") + "</mtable>"
        let spanningBox = try innerBox(span)
        #expect(abs(spanningBox.width - (4.8 * em)) <= 0.001, "spanning tracks retain their internal gap")
        #expect(rectangles(spanningBox) == rectangles(try innerBox(span.replacingOccurrences(of: "<maligngroup/>", with: ""))), "groups in different column intervals remain independent")
        #expect(try abs(innerBox("<mstyle dir='rtl'>\(table(first, second))</mstyle>").width - (5 * em)) <= 0.001)
        let formula = try mathML(table(first, second))
        let narrow = try MathLayout(formula, style: MathStyle(fontSize: em, color: black), maximumWidth: 2 * em)
        #expect(narrow.rows.count == 1)
        #expect(abs(narrow.width - (5 * em)) <= 0.001, "these groups contain no legal automatic breaks")
        let forced = "<maligngroup/>" + space(1, "red") + "<mspace linebreak='newline'/>" + space(2, "blue")
        let broken = try typeset(table(forced, second))
        #expect(broken.ascent + broken.descent > 3 * em)
    }


    @Test("testDecimalLookupSkipsScriptAndFractionNumbers") @MainActor func testDecimalLookupSkipsScriptAndFractionNumbers() throws {
        let a = "<maligngroup/><msup><mi>x</mi><mn>999.9</mn></msup><mfrac><mn>123.45</mn><mn>6.7</mn></mfrac><mn>12.3</mn>"
        let b = "<maligngroup/><mn>4.56</mn>"
        let drawn = runs(try innerBox(table(a, b, attributes: "groupalign='{decimalpoint}'")))
        #expect(drawn.count == 6)
        guard drawn.count == 6 else { return }
        #expect(abs((drawn[4].origin.x + drawn[4].run.positions[2].x) - (drawn[5].origin.x + drawn[5].run.positions[1].x)) <= 0.001)
    }

    @Test("testExplicitMarksInsideFractionsReachTheOuterScope") @MainActor func testExplicitMarksInsideFractionsReachTheOuterScope() throws {
        let a = "<maligngroup/><mfrac><mrow>" + space(1, "red") + "<malignmark edge='right'/>" + space(2, "blue") + "</mrow><mn>1</mn></mfrac>"
        let b = "<maligngroup/><mfrac><mrow>" + space(3, "lime") + "<malignmark/>" + space(1, "black") + "</mrow><mn>2</mn></mfrac>"
        let rects = rectangles(try innerBox(table(a, b)))
        #expect(rects.count == 6, "fraction rules are drawing rectangles too")
        // Each fraction draws its rule first, followed by the two numerator spaces.
        #expect(abs(rects[2].minX - rects[5].minX) <= 0.001)
    }

    @Test("testPhantomGroupsKeepTheirSourceOrder") @MainActor func testPhantomGroupsKeepTheirSourceOrder() throws {
        let a = "<mphantom><maligngroup/>" + space(1, "red") + "<maligngroup/>" + space(2, "blue") + "</mphantom><maligngroup/>" + space(1, "black")
        let b = second + "<maligngroup/>" + space(2, "lime")
        let rects = rectangles(try innerBox(table(a, b)))
        #expect(abs(rects[0].minX - rects[3].minX) <= 0.001)
        #expect(try abs(innerBox(table(a, b)).width - (7 * em)) <= 0.001)
    }

    @Test("testInvalidLeadingContentAndAlignmentMarkerStylingAreInert") @MainActor func testInvalidLeadingContentAndAlignmentMarkerStylingAreInert() throws {
        let invalid = space(1, "red") + "<maligngroup/>" + space(2, "blue")
        #expect(try abs(innerBox(table(invalid, invalid)).width - (3 * em)) <= 0.001)
        let marked = first.replacingOccurrences(of: "<maligngroup/>", with: "<maligngroup mathbackground='red' mathsize='50em'/>")
        #expect(rectangles(try innerBox(table(marked, second))).count == 4, "alignment elements have no background")
    }

    @Test("testGroupSpanningCellBackgroundExpandsToTheAlignedWidth") @MainActor func testGroupSpanningCellBackgroundExpandsToTheAlignedWidth() throws {
        let body = "<mtable groupalign='{right left}'>" + row(first, cell: "mathbackground='black'") + row(second) + "</mtable>"
        let box = try innerBox(body)
        let rects = rectangles(box)
        #expect(abs(rects[0].width - (5 * em)) <= 0.001)
        #expect(abs((box.inkBounds?.width ?? 0) - box.width) <= 0.001)
    }

    @Test("testGroupedRadicalsEnclosuresAndFractionsStayInsideTheirColumns") @MainActor func testGroupedRadicalsEnclosuresAndFractionsStayInsideTheirColumns() throws {
        for body in ["<msqrt><mn>2</mn></msqrt>", "<menclose notation='box'><mn>2</mn></menclose>", "<mfrac><mn>1</mn><mn>2</mn></mfrac>"] {
            let grouped = "<mtable frame='solid' columnspacing='0'><mtr><mtd><maligngroup/>\(body)</mtd><mtd>" + space(1, "red") + "</mtd></mtr></mtable>"
            let box = try innerBox(grouped)
            let ink = try #require(box.inkBounds)
            #expect(ink.minX >= -0.001)
            #expect(ink.maxX <= box.width + 0.001)
            let rect = try #require(rectangles(box).first(where: { $0.height == em }))
            #expect(rect.minX >= (try innerBox(body)).inkBounds?.width ?? 0)
        }
    }

    @Test("testStretchedOperatorTokenEndUsesItsRenderedWidth") @MainActor func testStretchedOperatorTokenEndUsesItsRenderedWidth() throws {
        let element = try mathML("<mover><mo>→<malignmark edge='right'/></mo><mspace width='8em'/></mover>").children[0]
        let (box, mark) = try markedBox(element)
        #expect(abs(mark - box.width) <= 0.001)
        #expect(try mark > innerBox("<mo>→</mo>").width * 3)
    }

    @Test("testNestedTableInScriptHasItsOwnDecimalBaseline") @MainActor func testNestedTableInScriptHasItsOwnDecimalBaseline() throws {
        let body = "<msup><mi>x</mi>" + table("<maligngroup/><mn>12.3</mn>", "<maligngroup/><mn>4.56</mn>", attributes: "groupalign='{decimalpoint}'") + "</msup>"
        let drawn = runs(try innerBox(body))
        #expect(abs((drawn[1].origin.x + drawn[1].run.positions[2].x) - (drawn[2].origin.x + drawn[2].run.positions[1].x)) <= 0.001)
    }

    @Test("testInvisibleOperatorMarksOverrideAutomaticAlignmentAndAreCounted") @MainActor func testInvisibleOperatorMarksOverrideAutomaticAlignmentAndAreCounted() throws {
        let a = "<maligngroup groupalign='right'/><mo>&#x2062;<malignmark/></mo>" + space(1, "red")
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark edge='right'/>" + space(1, "black")
        let rects = rectangles(try innerBox(table(a, b)))
        #expect(abs(rects[0].minX - rects[2].minX) <= 0.001)
        let marks = Array(repeating: MathMLNode(name: "malignmark"), count: MathLimits.nodes)
        let invisible = MathMLNode(name: "mo", children: marks, text: "\u{2062}")
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try innerBox(invisible) }
        let number = MathMLNode(name: "mn", children: marks, text: "1")
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try innerBox(number) }
    }

    @Test("testSelectedActionMarksAddressTheirEnclosingRowNeighbors") @MainActor func testSelectedActionMarksAddressTheirEnclosingRowNeighbors() throws {
        let a = "<maligngroup/>" + space(1, "red") + "<maction><malignmark/></maction><mo lspace='1em' rspace='0px'>x</mo>"
        let b = "<maligngroup/>" + space(3, "lime") + "<maction selection='2'><mi>unused</mi><malignmark/></maction><mo lspace='0px' rspace='0px'>x</mo>"
        let drawn = runs(try innerBox(table(a, b)))
        #expect(drawn.count == 2)
        #expect(abs((drawn[0].origin.x + drawn[0].run.positions[0].x) - (drawn[1].origin.x + drawn[1].run.positions[0].x)) <= 0.001)
    }

    @Test("testOutsideScopeIsInertAndHostileGroupsStayBounded") @MainActor func testOutsideScopeIsInertAndHostileGroupsStayBounded() throws {
        #expect(try abs(innerBox(first).width - (3 * em)) <= 0.001)
        let groups = Array(repeating: MathMLNode(name: "maligngroup"), count: 10_000)
        let body = MathMLNode(name: "mtable", children: [MathMLNode(name: "mtr", children: [MathMLNode(name: "mtd", children: groups)])])
        #expect(try innerBox(body).width == 0)
        let huge = "<maligngroup/>" + String(repeating: "<mspace width='50000px'/>", count: 3) + "<malignmark/>"
        let other = "<maligngroup/><malignmark/>" + String(repeating: "<mspace width='50000px'/>", count: 3)
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try innerBox(table(huge, other)) }
        let tooMany = MathMLNode(name: "mtable", children: [MathMLNode(name: "mtr", children: [MathMLNode(name: "mtd", children: Array(repeating: MathMLNode(name: "maligngroup"), count: MathLimits.nodes))])])
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try innerBox(tooMany) }
    }
}
