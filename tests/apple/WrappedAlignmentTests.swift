import CoreGraphics
import CoreText
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct WrappedAlignmentTests {
    private func space(_ width: Int, _ color: String) -> String {
        "<mspace width='\(width)em' height='1em' mathbackground='\(color)'/>"
    }
    private func row(_ content: String, _ attributes: String = "") -> String {
        "<mtr><mtd \(attributes)>\(content)</mtd></mtr>"
    }
    private func table(_ a: String, _ b: String, direction: String, attributes: String = "") -> String {
        "<mtable dir='\(direction)' columnalign='left' \(attributes)>\(row(a))\(row(b))</mtable>"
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
    private func runs(_ box: MathBox, at origin: CGPoint = .zero) -> [(GlyphRun, CGPoint)] {
        box.items.flatMap { item -> [(GlyphRun, CGPoint)] in
            switch item {
            case .glyphs(let run): [(run, origin)]
            case .box(let child, let p): runs(child, at: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            default: []
            }
        }
    }
    private let forced = "<mspace linebreak='newline' indentalign='left' indentshift='0px'/>"
    private let automatic = "<mspace linebreak='goodbreak' indentalign='left' indentshift='0px'/>"

    @Test("testForcedGroupFragmentsUseSharedSideWidthsInBothDirections") @MainActor func testForcedGroupFragmentsUseSharedSideWidthsInBothDirections() throws {
        let a = "<maligngroup/>" + space(1, "red") + forced + space(2, "blue")
        let b = "<maligngroup/>" + space(3, "lime")
        for direction in ["ltr", "rtl"] {
            for (mode, x) in [("left", [0.0, 0.0]), ("right", [2.0, 1.0]), ("center", [1.0, 0.5])] {
                let box = try innerBox(table(a, b, direction: direction, attributes: "groupalign='{\(mode)}'"))
                let drawn = rectangles(box)
                #expect(drawn.count == 3)
                #expect(abs(box.width - (3 * em)) <= 0.001)
                #expect(abs(drawn[0].minX - (x[0] * em)) <= 0.001)
                #expect(abs(drawn[1].minX - (x[1] * em)) <= 0.001)
                #expect(abs(drawn[2].minX - 0) <= 0.001)
                #expect(drawn[0].minY > drawn[1].maxY)
            }
        }
    }

    @Test("testAutomaticGroupWrappingFitsAndReproducesItsMinimum") @MainActor func testAutomaticGroupWrappingFitsAndReproducesItsMinimum() throws {
        let a = "<maligngroup/>" + space(2, "red") + automatic + space(2, "blue")
        let b = "<maligngroup/>" + space(3, "lime") + automatic + space(1, "black")
        for direction in ["ltr", "rtl"] {
            let root = try mathML(table(a, b, direction: direction, attributes: "groupalign='{right}'"))
            let style = MathStyle(fontSize: em, color: black)
            let natural = try MathLayout(root, style: style)
            let narrow = try MathLayout(root, style: style, maximumWidth: 3 * em)
            #expect(abs(natural.width - (4 * em)) <= 0.001)
            #expect(abs(narrow.width - (3 * em)) <= 0.001)
            #expect(abs(narrow.widestUnbreakableWidth - (3 * em)) <= 0.001)
            #expect(narrow.ascent + narrow.descent > natural.ascent + natural.descent)
            let drawn = rectangles(try #require(narrow.rows.first).box)
            #expect(drawn.map(\.minX) == [em, em, 0, 2 * em])
            let exact = try MathLayout(root, style: style, maximumWidth: narrow.widestUnbreakableWidth)
            #expect(exact.width <= narrow.widestUnbreakableWidth + 0.001)
        }
    }

    @Test("testMultipleGroupsKeepSourceIndicesAcrossForcedLines") @MainActor func testMultipleGroupsKeepSourceIndicesAcrossForcedLines() throws {
        let a = "<maligngroup/>" + space(2, "red") + forced + space(2, "blue") + "<maligngroup/>" + space(1, "orange")
        let b = "<maligngroup/>" + space(3, "lime") + forced + space(1, "black") + "<maligngroup/>" + space(2, "purple")
        for direction in ["ltr", "rtl"] {
            let box = try innerBox(table(a, b, direction: direction))
            let drawn = rectangles(box)
            #expect(abs(box.width - (5 * em)) <= 0.001)
            #expect(drawn.count == 6)
            #expect(abs(drawn[2].minX - drawn[5].minX) <= 0.001)
            #expect(abs(drawn[2].minX - (direction == "ltr" ? 3 * em : 0)) <= 0.001)
            #expect(drawn[0].minY > drawn[1].maxY)
        }
    }

    @Test("testRowSpanningGroupsAlignWithOrdinaryCellsInTheirColumn") @MainActor func testRowSpanningGroupsAlignWithOrdinaryCellsInTheirColumn() throws {
        let a = "<maligngroup/>" + space(1, "red") + "<maligngroup/>" + space(2, "blue")
        let b = "<maligngroup/>" + space(3, "lime") + "<maligngroup/>" + space(1, "black")
        for direction in ["ltr", "rtl"] {
            let body = "<mtable dir='\(direction)' columnalign='left'>" + row(a, "rowspan='2'") + "<mtr/>" + row(b) + "</mtable>"
            let box = try innerBox(body), drawn = rectangles(box)
            #expect(abs(box.width - (5 * em)) <= 0.001)
            #expect(abs(drawn[1].minX - drawn[3].minX) <= 0.001)
            #expect(abs(drawn[0].minX - (direction == "ltr" ? 0 : 2 * em)) <= 0.001)
        }
    }

    @Test("testColumnSpanningGroupsShareOnlyAnIdenticalColumnInterval") @MainActor func testColumnSpanningGroupsShareOnlyAnIdenticalColumnInterval() throws {
        let a = "<maligngroup/>" + space(1, "red") + "<maligngroup/>" + space(2, "blue")
        let b = "<maligngroup/>" + space(3, "lime") + "<maligngroup/>" + space(1, "black")
        for direction in ["ltr", "rtl"] {
            let body = "<mtable dir='\(direction)' columnspacing='1em' columnalign='left'>"
                + row(a, "columnspan='2'") + row(b, "columnspan='2'")
                + "<mtr><mtd>\(space(10, "orange"))</mtd><mtd>\(space(1, "purple"))</mtd></mtr></mtable>"
            let box = try innerBox(body), drawn = rectangles(box)
            #expect(abs(box.width - (12 * em)) <= 0.001)
            #expect(abs(drawn[1].minX - drawn[3].minX) <= 0.001)
            let separate = try innerBox("<mtable dir='\(direction)' columnalign='left' columnspacing='0'>"
                + row(a, "columnspan='2'") + row(b) + "</mtable>")
            let independent = rectangles(separate)
            if direction == "ltr" {
                #expect(abs(independent[1].minX - em) <= 0.001)
                #expect(abs(independent[3].minX - (3 * em)) <= 0.001)
            } else {
                #expect(abs(independent[0].minX - (2 * em)) <= 0.001)
                #expect(abs(independent[2].minX - em) <= 0.001)
            }
        }
    }

    @Test("testWrappedNestedUnscopedMarksKeepTheirRenderedCoordinates") @MainActor func testWrappedNestedUnscopedMarksKeepTheirRenderedCoordinates() throws {
        let inner = "<mtable alignmentscope='false' columnalign='left'>"
            + row("<mn>1<malignmark/>.2</mn>" + forced + "<mn>123</mn>") + "</mtable>"
        let other = "<maligngroup/><mn>123<malignmark/>.4</mn>"
        for direction in ["ltr", "rtl"] {
            let box = try innerBox(table("<maligngroup/>" + inner, other, direction: direction))
            let drawn = runs(box)
            #expect(drawn.count == 3)
            #expect(abs((drawn[0].1.x + drawn[0].0.positions[1].x) - (drawn[2].1.x + drawn[2].0.positions[3].x)) <= 0.001)
        }
    }

    @Test("testEmbeddedTextMarksSurviveWordSplittingAndContextualShaping") @MainActor func testEmbeddedTextMarksSurviveWordSplittingAndContextualShaping() throws {
        for direction in ["ltr", "rtl"] {
            for text in ["alpha beta", "אב גד"] {
                let first = text.split(separator: " ")[0]
                let second = text.split(separator: " ")[1]
                let a = "<maligngroup/><mtext mathcolor='red'>\(first) <malignmark/>\(second)</mtext>"
                let b = "<maligngroup/><mtext mathcolor='lime'><malignmark/>\(second)</mtext>"
                let root = try mathML(table(a, b, direction: direction))
                let style = MathStyle(fontSize: em, color: black)
                let result = try MathLayout(root, style: style, maximumWidth: 0)
                #expect(result.width > 0)
                let drawn = runs(try #require(result.rows.first).box)
                #expect(drawn.count == 3)
                #expect(abs((drawn[1].1.x + drawn[1].0.positions[0].x) - (drawn[2].1.x + drawn[2].0.positions[0].x)) <= 0.001, "\(direction): \(text)")
                let exact = try MathLayout(root, style: style, maximumWidth: result.widestUnbreakableWidth)
                #expect(exact.width <= result.widestUnbreakableWidth + 0.001)
            }
        }
    }

    @Test("testFirstSourceMarkWinsAfterDeferredOperatorAndTextWrapping") @MainActor func testFirstSourceMarkWinsAfterDeferredOperatorAndTextWrapping() throws {
        let a = "<maligngroup/><mo mathbackground='red'>(<malignmark/></mo>"
            + "<mtext>alpha <malignmark/>beta</mtext>" + forced + "<mfrac><mn>1</mn><mn>2</mn></mfrac>"
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark edge='right'/>"
        for direction in ["ltr", "rtl"] {
            let box = try innerBox(table(a, b, direction: direction))
            let drawn = rectangles(box)
            let fence = try #require(drawn.first)
            let other = try #require(drawn.last)
            #expect(abs((direction == "ltr" ? fence.maxX : fence.minX) - (direction == "ltr" ? other.maxX : other.minX)) <= 0.001)
        }
    }

    @Test("testCachedCellsKeepMarkPriorityWhenNestedTablesAreNarrowed") @MainActor func testCachedCellsKeepMarkPriorityWhenNestedTablesAreNarrowed() throws {
        let a = "<maligngroup/><mo mathbackground='red'>(<malignmark/></mo>"
            + "<mtext>alpha <malignmark/>beta gamma delta</mtext>" + forced + "<mfrac><mn>1</mn><mn>2</mn></mfrac>"
        let b = "<maligngroup/>" + space(3, "lime") + "<malignmark edge='right'/>"
        for direction in ["ltr", "rtl"] {
            let body = "<mtable><mtr><mtd>" + table(a, b, direction: direction)
                + "</mtd><mtd><mtext>one two three four five six</mtext></mtd></mtr></mtable>"
            let root = try mathML(body), style = MathStyle(fontSize: em, color: black)
            let natural = try MathLayout(root, style: style)
            let lines = try MathLayout(root, style: style, maximumWidth: natural.width / 2)
            let drawn = rectangles(try #require(lines.rows.first).box)
            let fence = try #require(drawn.first), other = try #require(drawn.last)
            #expect(abs((direction == "ltr" ? fence.maxX : fence.minX) - (direction == "ltr" ? other.maxX : other.minX)) <= 0.001)
            let exact = try MathLayout(root, style: style, maximumWidth: lines.widestUnbreakableWidth)
            #expect(exact.width <= lines.widestUnbreakableWidth + 0.001)
        }
    }

    @Test("testWrappedColumnSpansRetainDecorationImagesAndPhantomGeometry") @MainActor func testWrappedColumnSpansRetainDecorationImagesAndPhantomGeometry() throws {
        let image = CGContext(data: nil, width: 20, height: 10, bitsPerComponent: 8, bytesPerRow: 80,
                              space: CGColorSpace(name: CGColorSpace.sRGB)!,
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!
        let provider = MathImageProvider { _ in image }
        let a = "<maligngroup/><mtext>alpha <mglyph src='g' width='1em'/> beta</mtext>"
        let b = "<maligngroup/><mtext>longer words</mtext>"
        for direction in ["ltr", "rtl"] {
            // Explicit LTR text permits attachment segmentation inside an RTL formula.
            let content = a.replacingOccurrences(of: "<mtext>", with: "<mtext dir='ltr'>")
            func formula(_ hidden: Bool) throws -> MathMLNode {
                try mathML("<mtable dir='\(direction)' frame='solid' columnspacing='0'>"
                    + row(hidden ? "<mphantom>\(content)</mphantom>" : content, "columnspan='2' mathbackground='red'")
                    + row(b, "columnspan='2'") + "</mtable>")
            }
            let style = MathStyle(fontSize: em, color: black, imageProvider: provider)
            let visible = try MathLayout(formula(false), style: style, maximumWidth: 0)
            let hidden = try MathLayout(formula(true), style: style, maximumWidth: 0)
            #expect(abs(hidden.width - visible.width) <= 0.001)
            #expect(abs(hidden.ascent - visible.ascent) <= 0.001)
            #expect(abs(hidden.descent - visible.descent) <= 0.001)
            #expect(height(visible) > 3 * em)
            #expect(Rendering(visible).bounds(.red) != nil)
            #expect(Rendering(hidden).bounds(.red) != nil)
            assertBoxCoversInk(visible, "wrapped decorated span \(direction)")
            assertBoxCoversInk(hidden, "wrapped phantom span \(direction)")
            let exact = try MathLayout(formula(false), style: style, maximumWidth: visible.widestUnbreakableWidth)
            #expect(exact.width <= visible.widestUnbreakableWidth + 0.001)
        }
    }
}
