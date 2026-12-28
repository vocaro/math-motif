import CoreGraphics
import CoreText
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct RTLAlignmentTests {
    private func space(_ width: Int, _ color: String = "red") -> String {
        "<mspace width='\(width)em' height='1em' mathbackground='\(color)'/>"
    }
    private func cell(_ body: String) -> String { "<mtr><mtd>\(body)</mtd></mtr>" }
    private func table(_ a: String, _ b: String, _ attributes: String = "") -> String {
        "<mtable dir='rtl' \(attributes)>\(cell(a))\(cell(b))</mtable>"
    }
    private func rects(_ box: MathBox) -> [CGRect] {
        var result: [CGRect] = []
        func visit(_ box: MathBox, _ origin: CGPoint) {
            for item in box.items {
                switch item {
                case .rect(let rect, _): result.append(rect.offsetBy(dx: origin.x, dy: origin.y))
                case .box(let child, let p): visit(child, CGPoint(x: origin.x + p.x, y: origin.y + p.y))
                default: break
                }
            }
        }
        visit(box, .zero)
        return result
    }
    private func runs(_ box: MathBox) -> [(GlyphRun, CGFloat)] {
        var result: [(GlyphRun, CGFloat)] = []
        func visit(_ box: MathBox, _ x: CGFloat) {
            for item in box.items {
                switch item {
                case .glyphs(let run): result.append((run, x))
                case .box(let child, let p): visit(child, x + p.x)
                default: break
                }
            }
        }
        visit(box, 0)
        return result
    }
    private var first: String { "<maligngroup/>" + space(1) + "<maligngroup/>" + space(2, "blue") }
    private var second: String { "<maligngroup/>" + space(3, "lime") + "<maligngroup/>" + space(1, "black") }

    @Test("testSourceGroupsProgressFromRightAndModesUsePhysicalEdges") @MainActor func testSourceGroupsProgressFromRightAndModesUsePhysicalEdges() throws {
        for (mode, redX) in [("left", 2.0), ("right", 4.0), ("center", 3.0)] {
            let box = try innerBox(table(first, second, "groupalign='{\(mode) left}'"))
            #expect(abs(box.width - (5 * em)) <= 0.001)
            let r = rects(box)
            #expect(r.map(\.width) == [em, 2 * em, 3 * em, em])
            #expect(abs(r[0].minX - (redX * em)) <= 0.001)
            #expect(abs(r[1].minX - 0) <= 0.001)
            #expect(abs(r[2].minX - (2 * em)) <= 0.001)
            #expect(abs(r[3].minX - 0) <= 0.001)
        }
    }

    @Test("testRowMarkEdgesChoosePhysicalNeighborsAndFirstSourceMarkWins") @MainActor func testRowMarkEdgesChoosePhysicalNeighborsAndFirstSourceMarkWins() throws {
        for edge in ["left", "right"] {
            let node = try mathML("<mrow>" + space(1) + "<malignmark edge='\(edge)'/>" + space(2) + "</mrow>").children[0]
            #expect(try abs(markedBox(node, rtl: true).mark - (2 * em)) <= 0.001)
        }
        let a = "<maligngroup/>" + space(1) + "<malignmark/>" + space(2, "blue") + "<malignmark edge='right'/>"
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark/>" + space(1, "black")
        let r = rects(try innerBox(table(a, b)))
        #expect(abs(r[0].minX - r[2].minX) <= 0.001)
        #expect(abs(r[1].maxX - r[3].maxX) <= 0.001)
    }

    @Test("testMissingGroupsReserveSpaceOnTheLeftAndEmptyGroupsStayDistinct") @MainActor func testMissingGroupsReserveSpaceOnTheLeftAndEmptyGroupsStayDistinct() throws {
        let one = "<maligngroup/>" + space(1)
        let box = try innerBox(table(one, second))
        #expect(abs(box.width - (4 * em)) <= 0.001)
        #expect(abs(rects(box)[0].minX - em) <= 0.001)
        let empty = "<maligngroup/><maligngroup/>" + space(1)
        #expect(abs(rects(try innerBox(table(empty, second)))[0].minX - 0) <= 0.001)
    }

    @Test("testSameDirectionNestedGroupsAndOppositeDirectionAtomicExtents") @MainActor func testSameDirectionNestedGroupsAndOppositeDirectionAtomicExtents() throws {
        for wrapper in ["mrow", "mstyle"] {
            let a = "<\(wrapper) dir='rtl'>\(first)</\(wrapper)>"
            #expect(try abs(innerBox(table(a, second)).width - (5 * em)) <= 0.001)
            let changed = "<\(wrapper) dir='ltr'>\(first)</\(wrapper)>"
            #expect(try abs(innerBox(table(changed, second)).width - (4 * em)) <= 0.001)
            let outer = "<maligngroup/>\(changed)<maligngroup/>" + space(1, "black")
            #expect(try abs(innerBox(table(outer, second)).width - (4 * em)) <= 0.001)
        }
    }

    @Test("testRTLDecimalPointsAndExplicitNumericTokenMarksKeepDigitsLTR") @MainActor func testRTLDecimalPointsAndExplicitNumericTokenMarksKeepDigitsLTR() throws {
        for marker in ["", "<malignmark/>"] {
            let a = "<maligngroup/><mn>12\(marker).3</mn><maligngroup/>" + space(1)
            let b = "<maligngroup/><mn>4\(marker).56</mn><maligngroup/>" + space(2)
            let drawn = runs(try innerBox(table(a, b, "groupalign='{decimalpoint left}'")))
            #expect(drawn.count == 2)
            #expect(abs((drawn[0].1 + drawn[0].0.positions[2].x) - (drawn[1].1 + drawn[1].0.positions[1].x)) <= 0.001)
            #expect(drawn[0].0.positions[0].x < drawn[0].0.positions[1].x)
        }
    }

    @Test("testRTLCellAndNestedBackgroundsExpandAcrossGroups") @MainActor func testRTLCellAndNestedBackgroundsExpandAcrossGroups() throws {
        for wrapper in ["mtd", "mrow", "mstyle"] {
            let a = wrapper == "mtd" ? "<mtr><mtd mathbackground='black'>\(first)</mtd></mtr>"
                : cell("<\(wrapper) mathbackground='black'>\(first)</\(wrapper)>")
            let box = try innerBox("<mtable dir='rtl'>\(a)\(cell(second))</mtable>")
            #expect(abs(rects(box)[0].minX - 0) <= 0.001)
            #expect(abs(rects(box)[0].width - (5 * em)) <= 0.001)
            #expect(try #require(box.inkBounds).minX >= -0.001)
            #expect(try #require(box.inkBounds).maxX <= box.width + 0.001)
        }
    }

    @Test("testRTLTracksKeepSourceAttributeListsAndPhysicalLabels") @MainActor func testRTLTracksKeepSourceAttributeListsAndPhysicalLabels() throws {
        for side in ["left", "right"] {
            let body = "<mtable dir='rtl' columnspacing='1em' groupalign='{right} {left}' side='\(side)' minlabelspacing='1em'>"
                + "<mlabeledtr><mtd>" + space(1, "black") + "</mtd><mtd>\(first)</mtd><mtd>\(first)</mtd></mlabeledtr>"
                + "<mtr><mtd>\(second)</mtd><mtd>\(second)</mtd></mtr></mtable>"
            let box = try innerBox(body), r = rects(box)
            let gutter = side == "left" ? 2 * em : 0
            #expect(abs(r[0].minX - (gutter + 10 * em)) <= 0.001)
            #expect(abs(r[2].minX - (gutter + 2 * em)) <= 0.001)
            #expect(abs(r[4].minX - (side == "left" ? 0 : 12 * em)) <= 0.001)
        }
    }

    @Test("testRTLColumnAlignmentAndSpansUseReflectedTracks") @MainActor func testRTLColumnAlignmentAndSpansUseReflectedTracks() throws {
        let body = "<mtable dir='rtl' columnspacing='1em' columnalign='left right'>"
            + "<mtr><mtd>" + space(1) + "</mtd><mtd>" + space(2, "blue") + "</mtd></mtr>"
            + "<mtr><mtd>" + space(3, "lime") + "</mtd><mtd>" + space(4, "black") + "</mtd></mtr>"
            + "<mtr><mtd columnspan='2'>" + space(8) + "</mtd></mtr></mtable>"
        let r = rects(try innerBox(body))
        #expect(r.map(\.minX) == [5 * em, 2 * em, 5 * em, 0, 0])
    }

    @Test("testRTLRowsKeepChildDrawingAndForcedBreaksInSourceOrder") @MainActor func testRTLRowsKeepChildDrawingAndForcedBreaksInSourceOrder() throws {
        let body = space(1) + space(2, "blue")
            + "<mspace linebreak='newline'/>" + space(3, "lime") + space(4, "black")
        let root = try mathML(body, attributes: "dir='rtl'")
        let unbroken = try mathML(body.replacingOccurrences(of: " linebreak='newline'", with: ""), attributes: "dir='rtl'")
        #expect(rects(try innerBox(unbroken)).map(\.minX) == [9 * em, 7 * em, 4 * em, 0])
        let layout = try MathLayout(root, style: MathStyle(fontSize: em, color: black), maximumWidth: .infinity)
        #expect(layout.rows.count == 2)
        let first = rects(layout.rows[0].box), second = rects(layout.rows[1].box)
        #expect(first.map(\.minX) == [2 * em, 0])
        #expect(second.map(\.minX) == [4 * em, 0])
    }
    @Test("testRTLIndentTargetsNamePhysicalLeftEdgesIncludingOpaqueLTRChildren") @MainActor func testRTLIndentTargetsNamePhysicalLeftEdgesIncludingOpaqueLTRChildren() throws {
        for (content, targetX) in [
            (space(1) + "<mrow id='target'>" + space(2, "blue") + space(3, "lime") + "</mrow>" + space(4, "black"), 4.0),
            (space(1) + "<mrow dir='ltr' mathbackground='black'><mspace id='target' width='2em' height='1em'/>"
                + space(3, "lime") + "</mrow>" + space(4, "black"), 4.0),
        ] {
            let body = content
                + "<mspace linebreak='newline' indentalign='id' indenttarget='target'/>" + space(1)
            let lines = try MathLayout(mathML(body, attributes: "dir='rtl'"), style: MathStyle(fontSize: em, color: black)).rows
            #expect(lines.count == 2)
            #expect(abs(lines[1].origin.x - (targetX * em)) <= 0.001)
        }
    }

    @Test("testRTLOppositeDirectionRowsResolveTheirOwnForcedBreaks") @MainActor func testRTLOppositeDirectionRowsResolveTheirOwnForcedBreaks() throws {
        let body = "<math dir='rtl'>" + space(1)
            + "<mrow dir='ltr'>" + space(2) + "<mspace linebreak='newline'/>" + space(3) + "</mrow>"
            + space(4) + "</math>"
        let box = try innerBox(body)
        #expect(abs(box.width - (8 * em)) <= 0.001)
        #expect(box.height > 2 * em)
        let r = rects(box)
        #expect(r.map(\.minX) == [7 * em, 4 * em, 4 * em, 0])
    }

    @Test("testRTLTableScopesKeepNestedMarksAndDisableOnlyRequestedColumns") @MainActor func testRTLTableScopesKeepNestedMarksAndDisableOnlyRequestedColumns() throws {
        let inner = "<mtable alignmentscope='false'>" + cell(space(1) + "<malignmark/>" + space(2, "blue")) + "</mtable>"
        let a = "<maligngroup/>" + inner
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark/>" + space(1, "black")
        let r = rects(try innerBox(table(a, b)))
        #expect(abs(r[0].minX - r[2].minX) <= 0.001)
        #expect(abs(r[1].maxX - r[3].maxX) <= 0.001)
        let body = "<mtable dir='rtl' alignmentscope='false true' columnspacing='0'>"
            + "<mtr><mtd>\(first)</mtd><mtd>\(first)</mtd></mtr>"
            + "<mtr><mtd>\(second)</mtd><mtd>\(second)</mtd></mtr></mtable>"
        let box = try innerBox(body)
        #expect(abs(box.width - (9 * em)) <= 0.001)
        #expect(abs(rects(box)[0].minX - (7.5 * em)) <= 0.001)
    }

    @Test("testRTLSpanningCellsAndGridLinesReflectAsOneGrid") @MainActor func testRTLSpanningCellsAndGridLinesReflectAsOneGrid() throws {
        func paths(_ box: MathBox, x: CGFloat = 0) -> [CGRect] {
            box.items.flatMap { item -> [CGRect] in
                switch item {
                case .path(let path, _, _, _), .dashes(let path, _, _, _): [path.boundingBoxOfPath.offsetBy(dx: x, dy: 0)]
                case .box(let child, let point): paths(child, x: x + point.x).map { $0.offsetBy(dx: 0, dy: point.y) }
                default: []
                }
            }
        }
        let body = "<mtable frame='solid' columnlines='solid dashed' rowlines='solid' columnspacing='1em 2em'>"
            + "<mtr><mtd rowspan='2'>" + space(1) + "</mtd><mtd columnspan='2'>" + space(7) + "</mtd></mtr>"
            + "<mtr><mtd>" + space(2) + "</mtd><mtd>" + space(3) + "</mtd></mtr></mtable>"
        let ltr = try innerBox(body), rtl = try innerBox("<mstyle dir='rtl'>\(body)</mstyle>")
        #expect(abs(ltr.width - rtl.width) <= 0.001)
        let expected = paths(ltr).map { CGRect(x: ltr.width - $0.maxX, y: $0.minY, width: $0.width, height: $0.height) }
        let actual = paths(rtl)
        #expect(expected.count == actual.count)
        for (a, b) in zip(expected, actual) {
            #expect(abs(a.minX - b.minX) <= 0.001)
            #expect(abs(a.maxX - b.maxX) <= 0.001)
            #expect(abs(a.minY - b.minY) <= 0.001)
            #expect(abs(a.maxY - b.maxY) <= 0.001)
        }
    }

    @Test("testRTLManyEmptyGroupsAndCombinedSideWidthsStayBounded") @MainActor func testRTLManyEmptyGroupsAndCombinedSideWidthsStayBounded() throws {
        let groups = Array(repeating: MathMLNode(name: "maligngroup"), count: 10_000)
        let body = MathMLNode(name: "mtable", attributes: ["dir": "rtl"], children: [
            MathMLNode(name: "mtr", children: [MathMLNode(name: "mtd", children: groups)])
        ])
        #expect(try innerBox(body).width == 0)
        let huge = "<maligngroup/>" + String(repeating: "<mspace width='50000px'/>", count: 3) + "<malignmark/>"
        let other = "<maligngroup/><malignmark/>" + String(repeating: "<mspace width='50000px'/>", count: 3)
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try innerBox(table(huge, other)) }
    }

}
