import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// `mtable`, `mtr`, `mtd` and `mlabeledtr` (MathML 3, 3.5), measured with cells of known sizes.
@Suite(.timeLimit(.minutes(10))) struct TableTests {
    private let pixel: CGFloat = 0.6
    private let axis = constant(\.axisHeight)
    private var ex: CGFloat { (try? innerBox("<mspace width=\"1ex\"/>").width) ?? 0 }

    /// A colored cell of exact size, in ems.
    private func cell(_ width: CGFloat, _ height: CGFloat, _ depth: CGFloat, _ color: String, attributes: String = "") -> String {
        "<mtd \(attributes)><mspace width=\"\(width)em\" height=\"\(height)em\" depth=\"\(depth)em\" mathbackground=\"\(color)\"/></mtd>"
    }

    /// Two rows of two cells. Columns are 3em and 2em wide; both rows are 1.5em tall, the first
    /// with a 1em ascent and the second with a 0.5em ascent.
    ///
    ///     red   1 × (1 + 0.5)        blue  2 × (0.5 + 0.25)
    ///     lime  3 × (0.5 + 1)        black 1 × (0.25 + 0.25)
    private func grid(_ attributes: String = "", firstRow: String = "", lastCell: String = "") -> String {
        "<mtable \(attributes)><mtr \(firstRow)>\(cell(1, 1, 0.5, "red"))\(cell(2, 0.5, 0.25, "blue"))</mtr>"
            + "<mtr>\(cell(3, 0.5, 1, "lime"))\(cell(1, 0.25, 0.25, "black", attributes: lastCell))</mtr></mtable>"
    }

    private func cells(_ body: String, display: Bool = false) throws -> (red: CGRect, blue: CGRect, green: CGRect, black: CGRect) {
        let found = try inks(body, display: display)
        return (try #require(found[.red]), try #require(found[.blue]), try #require(found[.green]), try #require(found[.black]))
    }

    // MARK: The grid

    @Test("testDefaultGridGeometry") @MainActor func testDefaultGridGeometry() throws {
        let box = try innerBox(grid()), height = 3 * em + ex
        #expect(abs(box.width - (3 * em + 0.8 * em + 2 * em)) <= 0.01, "columns as wide as their widest cells, 0.8em apart")
        #expect(abs(box.height - height) <= 0.01, "rows as tall as their tallest cells, 1ex apart")
        #expect(abs(((box.ascent - box.descent) / 2) - axis) <= 0.01, "centered on the math axis")
        let found = try cells(grid()), top = box.ascent
        // Cells are centered in their columns.
        #expect(abs(found.red.midX - (1.5 * em)) <= pixel)
        #expect(abs(found.green.minX - 0) <= pixel)
        #expect(abs(found.blue.minX - (3.8 * em)) <= pixel)
        #expect(abs(found.black.midX - (4.8 * em)) <= pixel)
        // Rows align on their baselines: the first is 1em below the top.
        #expect(abs(found.red.maxY - top) <= pixel)
        #expect(abs(found.blue.maxY - (top - 0.5 * em)) <= pixel)
        #expect(abs(found.red.minY - (top - 1.5 * em)) <= pixel)
        #expect(abs(found.green.maxY - (top - 1.5 * em - ex)) <= pixel)
        #expect(abs(found.black.maxY - (top - 1.5 * em - ex - 0.25 * em)) <= pixel)
        #expect(abs(found.green.minY - (-box.descent)) <= pixel)
    }

    @Test("testCellsOfRealContentShareBaselinesAndColumns") @MainActor func testCellsOfRealContentShareBaselinesAndColumns() throws {
        let body = "<mtable><mtr><mtd><mi mathcolor=\"red\">a</mi></mtd><mtd><mfrac mathcolor=\"blue\"><mn>1</mn><mn>2</mn></mfrac></mtd></mtr>"
            + "<mtr><mtd><mi mathcolor=\"lime\">a</mi><mi mathcolor=\"lime\">a</mi><mi mathcolor=\"lime\">a</mi></mtd><mtd><mi>a</mi></mtd></mtr></mtable>"
        let found = try cells(body)
        #expect(abs(found.red.midX - found.green.midX) <= 1, "one column")
        #expect(abs(found.blue.midX - found.black.midX) <= 1)
        #expect(abs(found.green.minY - found.black.minY) <= 0.3, "one baseline")
        #expect(found.red.minY > found.green.maxY, "rows do not overlap")
        #expect(found.blue.minY > found.black.maxY)
        #expect(found.blue.minX > found.green.maxX + 0.7 * em)
        // The letter beside a fraction sits on the fraction's baseline, not its middle.
        let letter = try #require(try inks("<mi mathcolor=\"red\">a</mi><mfrac mathcolor=\"blue\"><mn>1</mn><mn>2</mn></mfrac>")[.red])
        let fraction = try #require(try inks("<mi mathcolor=\"red\">a</mi><mfrac mathcolor=\"blue\"><mn>1</mn><mn>2</mn></mfrac>")[.blue])
        #expect(abs((found.red.minY - found.blue.minY) - (letter.minY - fraction.minY)) <= 0.5)
    }

    @Test("testColumnAlign") @MainActor func testColumnAlign() throws {
        #expect(try abs(cells(grid("columnalign=\"left\"")).red.minX - 0) <= pixel)
        #expect(try abs(cells(grid("columnalign=\"left\"")).black.minX - (3.8 * em)) <= pixel, "one value applies to every column")
        #expect(try abs(cells(grid("columnalign=\"right\"")).red.maxX - (3 * em)) <= pixel)
        #expect(try abs(cells(grid("columnalign=\"right\"")).black.maxX - (5.8 * em)) <= pixel)
        let mixed = try cells(grid("columnalign=\" Right  left \""))
        #expect(abs(mixed.red.maxX - (3 * em)) <= pixel); #expect(abs(mixed.black.minX - (3.8 * em)) <= pixel)
        #expect(try abs(cells(grid("columnalign=\"center\"")).red.midX - (1.5 * em)) <= pixel)
        // A row's value beats the table's, and a cell's beats the row's.
        let byRow = try cells(grid("columnalign=\"right\"", firstRow: "columnalign=\"left\""))
        #expect(abs(byRow.red.minX - 0) <= pixel); #expect(abs(byRow.black.maxX - (5.8 * em)) <= pixel)
        let byCell = try cells(grid("columnalign=\"right\"", lastCell: "columnalign=\"left\""))
        #expect(abs(byCell.black.minX - (3.8 * em)) <= pixel); #expect(abs(byCell.red.maxX - (3 * em)) <= pixel)
        #expect(try abs(cells(grid("columnalign=\"bogus\"")).red.midX - (1.5 * em)) <= pixel, "an unknown value centers")
    }

    @Test("testRowAndColumnSpacing") @MainActor func testRowAndColumnSpacing() throws {
        let tight = try innerBox(grid("rowspacing=\"0\" columnspacing=\"0\""))
        #expect(abs(tight.width - (5 * em)) <= 0.01); #expect(abs(tight.height - (3 * em)) <= 0.01)
        let loose = try innerBox(grid("rowspacing=\"1em\" columnspacing=\"2em\""))
        #expect(abs(loose.width - (7 * em)) <= 0.01); #expect(abs(loose.height - (4 * em)) <= 0.01)
        #expect(try abs(innerBox(grid("rowspacing=\"2ex\" columnspacing=\"10px\"")).height - (3 * em + 2 * ex)) <= 0.01)
        #expect(try abs(innerBox(grid("rowspacing=\"2ex\" columnspacing=\"10px\"")).width - (5 * em + 10)) <= 0.01)
        #expect(try abs(innerBox(grid("rowspacing=\"-1em\" columnspacing=\"-1em\"")).width - (5 * em)) <= 0.01, "negative spacing is none")
        #expect(try abs(innerBox(grid("rowspacing=\"bogus\" columnspacing=\"bogus\"")).width - (5.8 * em)) <= 0.01, "invalid spacing is the default")
        #expect(try abs(innerBox(grid("columnspacing=\"thickmathspace\"")).width - (5 * em + 5 * em / 18)) <= 0.01)
        // One value per gap; the last repeats.
        let three = "<mtable columnspacing=\"1em 2em\" rowspacing=\"0\"><mtr>\(cell(1, 1, 0, "red"))\(cell(1, 1, 0, "blue"))\(cell(1, 1, 0, "lime"))\(cell(1, 1, 0, "black"))</mtr></mtable>"
        let found = try cells(three)
        #expect(abs((found.blue.minX - found.red.maxX) - em) <= pixel)
        #expect(abs((found.green.minX - found.blue.maxX) - (2 * em)) <= pixel)
        #expect(abs((found.black.minX - found.green.maxX) - (2 * em)) <= pixel)
    }

    // MARK: Frame and lines

    /// The grid with cells that draw nothing, so the only ink is the table's own lines.
    private func lines(_ attributes: String) throws -> (ink: CGRect?, box: MathBox) {
        let body = grid(attributes).replacingOccurrences(of: " mathbackground=\"red\"", with: "").replacingOccurrences(of: " mathbackground=\"blue\"", with: "")
            .replacingOccurrences(of: " mathbackground=\"lime\"", with: "").replacingOccurrences(of: " mathbackground=\"black\"", with: "")
        return (Rendering(try typeset(body)).bounds(), try innerBox(body))
    }

    @Test("testFrame") @MainActor func testFrame() throws {
        #expect(try lines("").ink == nil)
        #expect(try lines("frame=\"none\"").ink == nil)
        for style in ["solid", "dashed"] {
            let (ink, box) = try lines("frame=\"\(style)\"")
            let frame = try #require(ink, Comment(rawValue: style))
            #expect(abs(box.width - (5.8 * em + 2 * 0.4 * em)) <= 0.01, "default framespacing is 0.4em each side")
            #expect(abs(box.height - (3 * em + ex + 2 * 0.5 * ex)) <= 0.01, "and 0.5ex above and below")
            #expect(abs(frame.minX - 0) <= pixel, Comment(rawValue: style)); #expect(abs(frame.maxX - box.width) <= pixel, Comment(rawValue: style))
            #expect(abs(frame.maxY - box.ascent) <= pixel, Comment(rawValue: style)); #expect(abs(frame.minY - (-box.descent)) <= pixel, Comment(rawValue: style))
        }
        let spaced = try lines("frame=\"solid\" framespacing=\"1em 2ex\"").box
        #expect(abs(spaced.width - (5.8 * em + 2 * em)) <= 0.01); #expect(abs(spaced.height - (3 * em + ex + 4 * ex)) <= 0.01)
        #expect(try abs(lines("framespacing=\"1em 2ex\"").box.width - (5.8 * em)) <= 0.01, "framespacing needs a frame")
        // The framed cells are inset by the frame spacing.
        #expect(try abs(cells(grid("frame=\"solid\" columnalign=\"left\"")).green.minX - (0.4 * em)) <= pixel)
    }

    @Test("testFrameSpacingOfZero") @MainActor func testFrameSpacingOfZero() throws {
        let tight = try lines("frame=\"solid\" framespacing=\"0 0\"").box
        #expect(abs(tight.width - (5.8 * em)) <= 0.01, "framespacing=\"0 0\" puts the frame against the cells")
        #expect(abs(tight.height - (3 * em + ex)) <= 0.01)
        #expect(try abs(lines("frame=\"solid\" framespacing=\"0em 0ex\"").box.width - (5.8 * em)) <= 0.01)
    }

    @Test("testRowAndColumnLines") @MainActor func testRowAndColumnLines() throws {
        let box = try innerBox(grid()), top = box.ascent
        for style in ["solid", "dashed"] {
            let row = try #require(try lines("rowlines=\"\(style)\"").ink, Comment(rawValue: style))
            #expect(abs(row.midY - (top - 1.5 * em - ex / 2)) <= pixel, "a row line is half-way through the gap")
            #expect(abs(row.minX - 0) <= 1.5, Comment(rawValue: style)); #expect(abs(row.maxX - box.width) <= 1.5, Comment(rawValue: style))
            #expect(row.height < 3)
            let column = try #require(try lines("columnlines=\"\(style)\"").ink, Comment(rawValue: style))
            #expect(abs(column.midX - (3.4 * em)) <= pixel, "a column line is half-way through the gap")
            #expect(abs(column.maxY - top) <= 1.5, Comment(rawValue: style)); #expect(abs(column.minY - (-box.descent)) <= 1.5, Comment(rawValue: style))
            #expect(column.width < 3)
        }
        #expect(try lines("rowlines=\"none\" columnlines=\"none\"").ink == nil)
        // One value per gap; the last repeats. Three rows: no line, then a line.
        let rows = (0..<4).map { _ in "<mtr><mtd><mspace width=\"2em\" height=\"1em\"/></mtd></mtr>" }.joined()
        let partial = try #require(Rendering(try typeset("<mtable rowlines=\"none solid\" rowspacing=\"1em\">\(rows)</mtable>")).bounds())
        let table = try innerBox("<mtable rowlines=\"none solid\" rowspacing=\"1em\">\(rows)</mtable>")
        #expect(abs(partial.maxY - (table.ascent - 3.5 * em)) <= 1, "the first gap has no line")
        #expect(abs(partial.minY - (table.ascent - 5.5 * em)) <= 1, "the second and third do")
    }

    // MARK: align

    @Test("testAlign") @MainActor func testAlign() throws {
        let height = 3 * em + ex
        func extents(_ align: String) throws -> (ascent: CGFloat, descent: CGFloat) {
            let box = try innerBox(grid("align=\"\(align)\""))
            #expect(abs(box.height - height) <= 0.01, Comment(rawValue: align))
            return (box.ascent, box.descent)
        }
        #expect(try abs(extents("axis").ascent - (height / 2 + axis)) <= 0.01)
        #expect(try abs(extents("center").ascent - (height / 2)) <= 0.01)
        #expect(try abs(extents("baseline").ascent - (height / 2)) <= 0.01, "baseline, without a row, is the center (MathML 3)")
        #expect(try abs(extents("top").ascent - 0) <= 0.01, "the table hangs from the baseline")
        #expect(try abs(extents("bottom").descent - 0) <= 0.01, "the table stands on the baseline")
        #expect(try abs(extents(" TOP ").ascent - 0) <= 0.01)
        #expect(try abs(extents("bogus").ascent - (height / 2 + axis)) <= 0.01, "an unknown value is the default")
        // With a row number, that row takes the place: row 1 is 1em + 0.5em, row 2 is 0.5em + 1em.
        #expect(try abs(extents("baseline 1").ascent - em) <= 0.01)
        #expect(try abs(extents("baseline 2").ascent - (1.5 * em + ex + 0.5 * em)) <= 0.01)
        #expect(try abs(extents("baseline -1").ascent - (1.5 * em + ex + 0.5 * em)) <= 0.01, "negative numbers count from the bottom")
        #expect(try abs(extents("baseline -2").ascent - em) <= 0.01)
        #expect(try abs(extents("top 2").ascent - (1.5 * em + ex)) <= 0.01)
        #expect(try abs(extents("bottom 1").ascent - (1.5 * em)) <= 0.01)
        #expect(try abs(extents("center 1").ascent - (0.75 * em)) <= 0.01)
        #expect(try abs(extents("center 2").ascent - (1.5 * em + ex + 0.75 * em)) <= 0.01)
        #expect(try abs(extents("baseline 0").ascent - (height / 2)) <= 0.01, "row 0 does not exist: ignored")
        #expect(try abs(extents("baseline x").ascent - (height / 2)) <= 0.01)
        // A row-aligned table of text reads along the line: x = [a; b] with the first row on the baseline.
        let found = try inks("<mi mathcolor=\"red\">x</mi><mtable align=\"baseline 1\"><mtr><mtd><mi mathcolor=\"blue\">x</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd></mtr></mtable>")
        #expect(try abs(#require(found[.red]).minY - #require(found[.blue]).minY) <= 0.01)
    }

    /// MathML 3, 3.5.1.2: with a row number, "axis" aligns that row's axis with the
    /// environment's, which puts the row's baseline on the baseline; and a row number that is
    /// out of range is ignored.
    @Test("testAlignWithARowNumberFollowsMathML3") @MainActor func testAlignWithARowNumberFollowsMathML3() throws {
        func ascent(_ align: String) throws -> CGFloat { try innerBox(grid("align=\"\(align)\"")).ascent }
        #expect(try abs(ascent("axis 1") - ascent("baseline 1")) <= 0.01, "axis 1: row 1's axis on the axis")
        #expect(try abs(ascent("axis 2") - ascent("baseline 2")) <= 0.01, "axis 2")
        #expect(try abs(ascent("axis -1") - ascent("baseline 2")) <= 0.01, "axis -1")
        #expect(try abs(ascent("top 9") - ascent("top")) <= 0.01, "an out-of-range row number is ignored")
        #expect(try abs(ascent("bottom -9") - ascent("bottom")) <= 0.01)
        // The grid has two rows: 2 and -2 are the last numbers that name one.
        #expect(try abs(ascent("top 3") - ascent("top")) <= 0.01, "top 3")
        #expect(try abs(ascent("bottom -3") - ascent("bottom")) <= 0.01, "bottom -3")
        #expect(try abs(ascent("bottom -2") - ascent("bottom 1")) <= 0.01, "bottom -2")
        for align in ["axis", "center", "baseline"] {
            #expect(try abs(ascent("\(align) 3") - ascent(align)) <= 0.01, "\(align) 3")
            #expect(try abs(ascent("\(align) -9223372036854775808") - ascent(align)) <= 0.01, "\(align) with the least integer")
        }
        // A row of text set on the line by its axis is on the line: x = [x; x] with `axis 1`.
        let found = try inks("<mi mathcolor=\"red\">x</mi><mtable align=\"axis 1\"><mtr><mtd><mi mathcolor=\"blue\">x</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd></mtr></mtable>")
        #expect(try abs(#require(found[.red]).minY - #require(found[.blue]).minY) <= 0.01)
    }

    // MARK: Style in cells

    private let fractionCell = "<mfrac><mi>a</mi><mi>b</mi></mfrac>"

    @Test("testCellsAreInTextStyleByDefault") @MainActor func testCellsAreInTextStyleByDefault() throws {
        // MathML Core 3.5.1: displaystyle is false in a table whatever surrounds it.
        let text = try innerBox(fractionCell), display = try innerBox(fractionCell, display: true)
        #expect(display.height > text.height + 2)
        for outer in [false, true] {
            #expect(try abs(innerBox("<mtable><mtr><mtd>\(fractionCell)</mtd></mtr></mtable>", display: outer).height - text.height) <= 0.01)
        }
        // displaystyle on a row or a cell, or an mstyle in the cell, turns it on.
        for body in ["<mtable><mtr displaystyle=\"true\"><mtd>\(fractionCell)</mtd></mtr></mtable>",
                     "<mtable><mtr><mtd displaystyle=\"true\">\(fractionCell)</mtd></mtr></mtable>",
                     "<mtable><mtr><mtd><mstyle displaystyle=\"true\">\(fractionCell)</mstyle></mtd></mtr></mtable>"] {
            #expect(try abs(innerBox(body).height - display.height) <= 0.01, Comment(rawValue: body))
        }
        // The script level is the surroundings': a cell's em is the table's.
        #expect(try abs(innerBox("<mtable><mtr><mtd><mspace width=\"1em\"/></mtd></mtr></mtable>").width - em) <= 0.01)
        #expect(try abs(innerBox("<mstyle scriptlevel=\"1\"><mtable><mtr><mtd><mspace width=\"1em\"/></mtd></mtr></mtable></mstyle>").width - (0.7 * em)) <= 0.01)
    }

    /// MathML 3, 3.5.1.2 and MathML Core 3.5.1: `<mtable displaystyle="true">` sets its cells in
    /// display style. LaTeX converters write aligned equations and `cases` this way.
    @Test("testDisplayStyleOnTheTableReachesItsCells") @MainActor func testDisplayStyleOnTheTableReachesItsCells() throws {
        let display = try innerBox(fractionCell, display: true), text = try innerBox(fractionCell)
        for outer in [false, true] {
            let table = try innerBox("<mtable displaystyle=\"true\"><mtr><mtd>\(fractionCell)</mtd></mtr></mtable>", display: outer)
            #expect(abs(table.height - display.height) <= 0.01, "mtable displaystyle=true, outer display \(outer)")
            #expect(abs(table.width - display.width) <= 0.01)
        }
        #expect(try abs(innerBox("<mtable displaystyle=\"false\"><mtr><mtd>\(fractionCell)</mtd></mtr></mtable>", display: true).height - text.height) <= 0.01)
        #expect(try abs(innerBox("<mtable displaystyle=\" TRUE \"><mtr><mtd>\(fractionCell)</mtd></mtr></mtable>").height - display.height) <= 0.01)
        // A row or a cell may still say otherwise, and a row's label is in the style of its cells.
        for body in ["<mtable displaystyle=\"true\"><mtr displaystyle=\"false\"><mtd>\(fractionCell)</mtd></mtr></mtable>",
                     "<mtable displaystyle=\"true\"><mtr><mtd displaystyle=\"false\">\(fractionCell)</mtd></mtr></mtable>"] {
            #expect(try abs(innerBox(body).height - text.height) <= 0.01, Comment(rawValue: body))
        }
        #expect(try abs(innerBox("<mtable displaystyle=\"true\"><mlabeledtr><mtd>\(fractionCell)</mtd><mtd><mi>x</mi></mtd></mlabeledtr></mtable>").height - display.height) <= 0.01, "a label")
        // A sum in an aligned display keeps its limits above and below.
        let stacked = try innerBox("<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>", display: true)
        #expect(try abs(innerBox("<mtable displaystyle=\"true\"><mtr><mtd><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover></mtd></mtr></mtable>").height - stacked.height) <= 0.01)
    }

    @Test("testStyleAttributesOnRowsAndCellsAreInherited") @MainActor func testStyleAttributesOnRowsAndCellsAreInherited() throws {
        let body = "<mtable><mtr mathcolor=\"red\"><mtd><mi>a</mi></mtd><mtd mathcolor=\"blue\"><mi>b</mi></mtd></mtr>"
            + "<mtr><mtd mathvariant=\"bold\" mathcolor=\"lime\"><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>"
        let found = try cells(body)
        #expect(found.red.maxX < found.blue.minX)
        #expect(found.green.maxY < found.red.minY)
        let bold = try innerBox("<mtable><mtr><mtd mathvariant=\"bold\"><mi>c</mi></mtd></mtr></mtable>").width
        #expect(try abs(bold - innerBox("<mi mathvariant=\"bold\">c</mi>").width) <= 0.01)
        #expect(try abs(innerBox("<mtable mathsize=\"40px\"><mtr><mtd><mspace width=\"1em\"/></mtd></mtr></mtable>").width - 40) <= 0.01)
    }

    // MARK: Labels

    @Test("testLabeledRows") @MainActor func testLabeledRows() throws {
        func labeled(_ attributes: String = "") -> String {
            "<mtable \(attributes)><mlabeledtr><mtd><mtext mathcolor=\"red\">(1)</mtext></mtd>\(cell(3, 1, 0.5, "blue"))</mlabeledtr><mtr>\(cell(2, 1, 0.5, "lime"))</mtr></mtable>"
        }
        let label = try innerBox("<mtext>(1)</mtext>").width
        let right = try inks(labeled()), box = try innerBox(labeled())
        #expect(abs(box.width - (3 * em + 0.8 * em + label)) <= 0.01, "grid, minlabelspacing of 0.8em, label")
        #expect(try abs(#require(right[.red]).minX - (3.8 * em)) <= 1.5, "the label is at the right by default")
        #expect(try abs(#require(right[.blue]).minX - 0) <= pixel)
        #expect(try abs(#require(right[.green]).midX - (1.5 * em)) <= pixel, "the label is not a column: unlabeled rows keep the grid")
        // The label is on its row's baseline: a parenthesis descends below it.
        #expect(try #require(right[.red]).minY < #require(right[.blue]).minY + 0.5 * em)
        #expect(try #require(right[.red]).minY > #require(right[.blue]).minY - 0.2 * em)
        for side in ["left", "LEFT"] {
            let left = try inks(labeled("side=\"\(side)\""))
            #expect(try abs(#require(left[.blue]).minX - (label + 0.8 * em)) <= pixel, Comment(rawValue: side))
            #expect(try #require(left[.red]).maxX < label + 1, Comment(rawValue: side))
        }
        let narrow = try MathLayout(mathML(labeled("side=\"leftoverlap\"")), style: MathStyle(fontSize: em, color: black), maximumWidth: 3 * em)
        let overlap = Rendering(narrow)
        #expect(try abs(#require(overlap.bounds(.blue)).minX - 0) <= pixel)
        #expect(abs(narrow.width - 3 * em) <= 0.01)
        #expect(try #require(overlap.bounds(.red)).maxY < #require(overlap.bounds(.blue)).minY)
        #expect(try abs(innerBox(labeled("side=\"leftoverlap\"")).width - box.width) <= 0.01, "beside the table where the line has room")
        #expect(try abs(innerBox(labeled("minlabelspacing=\"2em\"")).width - (5 * em + label)) <= 0.01)
        #expect(try abs(innerBox(labeled("side=\"right\" minlabelspacing=\"0\"")).width - (3 * em + label)) <= 0.01)
        // A labeled row with only its label, and one with no children at all.
        #expect(throws: Never.self) { try typeset("<mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd></mlabeledtr><mlabeledtr/></mtable>") }
    }

    // MARK: Irregular tables

    private func assertSameBox(_ a: String, _ b: String, _ message: String = "", sourceLocation: SourceLocation = #_sourceLocation) throws {
        let first = try innerBox(a), second = try innerBox(b), label = message.isEmpty ? "\(a) vs \(b)" : message
        #expect(abs(first.width - second.width) <= 0.01, "width: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.ascent - second.ascent) <= 0.01, "ascent: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.descent - second.descent) <= 0.01, "descent: \(label)", sourceLocation: sourceLocation)
    }

    @Test("testRowsAndCellsAreInferred") @MainActor func testRowsAndCellsAreInferred() throws {
        let table = "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>"
        try assertSameBox("<mtable><mtr><mi>a</mi><mi>b</mi></mtr><mtr><mi>c</mi><mi>d</mi></mtr></mtable>", table, "cells without mtd")
        let column = "<mtable><mtr><mtd><mi>a</mi></mtd></mtr><mtr><mtd><mi>b</mi></mtd></mtr></mtable>"
        try assertSameBox("<mtable><mi>a</mi><mi>b</mi></mtable>", column, "rows without mtr")
        try assertSameBox("<mtable><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtable>", column, "an mtd directly in a table is a row")
        try assertSameBox("<mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>", "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
                          "a row outside a table")
        try assertSameBox("<mtd><mi>a</mi><mo>+</mo><mi>b</mi></mtd>", "<mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow>", "a cell outside a table is a row")
        try assertSameBox("<mtable><mtr><mtd><mi>a</mi><mo>+</mo><mi>b</mi></mtd></mtr></mtable>",
                          "<mtable><mtr><mtd><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></mtd></mtr></mtable>", "a cell infers a row")
    }

    @Test("testRaggedAndEmptyTables") @MainActor func testRaggedAndEmptyTables() throws {
        // A short row leaves its missing cells empty; the grid is as wide as the longest row.
        let ragged = "<mtable columnspacing=\"1em\"><mtr>\(cell(1, 1, 0, "red"))</mtr><mtr>\(cell(1, 1, 0, "blue"))\(cell(1, 1, 0, "lime"))\(cell(1, 1, 0, "black"))</mtr><mtr/></mtable>"
        #expect(try abs(innerBox(ragged).width - (5 * em)) <= 0.01)
        let found = try cells(ragged)
        #expect(abs(found.red.minX - found.blue.minX) <= pixel)
        for body in ["<mtable/>", "<mtable></mtable>", "<mtable><mtr/></mtable>", "<mtable><mtr><mtd/></mtr></mtable>", "<mtable><mtr/><mtr/><mtr/></mtable>",
                     "<mtable frame=\"solid\" rowlines=\"solid\" columnlines=\"solid\"/>", "<mtable align=\"baseline 1\"/>", "<mtr/>", "<mtd/>", "<mlabeledtr/>",
                     "<mtable><mtr><mtd><mtable><mtr/></mtable></mtd></mtr></mtable>"] {
            let layout = try typeset(body)
            #expect(layout.width.isFinite && layout.ascent.isFinite && layout.descent.isFinite, Comment(rawValue: body))
            #expect(layout.width >= 0, Comment(rawValue: body))
        }
        // Malformed spans use one cell. Valid spans have separate grid and geometry coverage.
        try assertSameBox("<mtable><mtr><mtd columnspan=\"invalid\" rowspan=\"-3\"><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
                          "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>")
    }

    private func assertInkInsideBox(_ attributes: String, sourceLocation: SourceLocation = #_sourceLocation) throws {
        let box = try innerBox(grid(attributes))
        let ink = try #require(box.inkBounds, Comment(rawValue: attributes), sourceLocation: sourceLocation)
        #expect(ink.minX >= -0.01, "left: \(attributes)", sourceLocation: sourceLocation)
        #expect(ink.maxX <= box.width + 0.01, "right: \(attributes)", sourceLocation: sourceLocation)
        #expect(ink.maxY <= box.ascent + 0.01, "top: \(attributes)", sourceLocation: sourceLocation)
        #expect(ink.minY >= -box.descent - 0.01, "bottom: \(attributes)", sourceLocation: sourceLocation)
    }

    @Test("testFramesStayInsideTheBox") @MainActor func testFramesStayInsideTheBox() throws {
        for attributes in ["frame=\"solid\"", "frame=\"dashed\"", "frame=\"solid\" framespacing=\"0.1em 0.1ex\"", "side=\"left\" frame=\"solid\"",
                           "frame=\"solid\" align=\"baseline 2\""] {
            try assertInkInsideBox(attributes)
        }
    }

    /// A table's rules end at its edges: they must not stick out of the box, or through a frame.
    @Test("testRowAndColumnLinesStayInsideTheBox") @MainActor func testRowAndColumnLinesStayInsideTheBox() throws {
        for attributes in ["rowlines=\"solid\"", "columnlines=\"solid\"", "rowlines=\"dashed\" columnlines=\"dashed\"",
                           "frame=\"solid\" rowlines=\"solid\" columnlines=\"solid\"", "frame=\"dashed\" framespacing=\"0 0\" rowlines=\"solid\" columnlines=\"dashed\"",
                           "rowlines=\"solid\" columnlines=\"solid\" rowspacing=\"0\" columnspacing=\"0\" align=\"top 2\""] {
            try assertInkInsideBox(attributes)
        }
        // As they are drawn, too: a rule is as long as the table is wide or tall, and no longer.
        let box = try innerBox(grid())
        let row = try #require(try lines("rowlines=\"solid\"").ink), column = try #require(try lines("columnlines=\"solid\"").ink)
        #expect(abs(row.width - box.width) <= pixel); #expect(abs(column.height - box.height) <= pixel)
        #expect(try #require(try lines("rowlines=\"dashed\"").ink).width <= box.width + pixel)
        #expect(try #require(try lines("columnlines=\"dashed\"").ink).height <= box.height + pixel)
    }

    /// A line in a gap of no width at the table's edge is drawn beside the edge, not along it, where
    /// half of it would be outside. A table with no room for a line has none.
    @Test("testLinesOfATableWithEmptyRowsAndColumnsStayInsideTheBox") @MainActor func testLinesOfATableWithEmptyRowsAndColumnsStayInsideTheBox() throws {
        let empty = "<mtd/>", full = "<mtd><mspace width=\"1em\" height=\"1em\"/></mtd>", attributes = "rowlines=\"solid\" columnlines=\"dashed\" rowspacing=\"0\" columnspacing=\"0\""
        for rows in ["<mtr>\(empty)\(empty)</mtr><mtr>\(empty)\(full)</mtr>", "<mtr>\(full)\(empty)</mtr><mtr>\(empty)\(empty)</mtr>",
                     "<mtr>\(empty)\(full)\(empty)</mtr><mtr>\(empty)\(empty)\(empty)</mtr><mlabeledtr>\(full)\(empty)</mlabeledtr>"] {
            for side in ["right", "left"] {
                let box = try innerBox("<mtable \(attributes) side=\"\(side)\">\(rows)</mtable>"), label = "\(side): \(rows)"
                let ink = try #require(box.inkBounds, Comment(rawValue: label))
                #expect(ink.minX >= -0.01, "left, \(label)"); #expect(ink.maxX <= box.width + 0.01, "right, \(label)")
                #expect(ink.maxY <= box.ascent + 0.01, "top, \(label)"); #expect(ink.minY >= -box.descent - 0.01, "bottom, \(label)")
            }
        }
        // The lines are still drawn: one across and one down a table of a single cell's size.
        let drawn = try #require(try innerBox("<mtable \(attributes)><mtr>\(empty)\(empty)</mtr><mtr>\(empty)\(full)</mtr></mtable>").inkBounds)
        #expect(abs(drawn.width - em) <= 0.01); #expect(abs(drawn.height - em) <= 0.01)
        // Nothing to draw a line across, or along.
        for body in ["<mtable rowlines=\"solid\"><mtr/><mtr/></mtable>", "<mtable columnlines=\"solid\"><mtr>\(empty)\(empty)</mtr></mtable>",
                     "<mtable rowlines=\"solid\" columnlines=\"solid\" rowspacing=\"0\" columnspacing=\"0\"><mtr>\(empty)\(empty)</mtr><mtr>\(empty)\(empty)</mtr></mtable>"] {
            #expect(try innerBox(body).inkBounds == nil, Comment(rawValue: body))
        }
    }
}
