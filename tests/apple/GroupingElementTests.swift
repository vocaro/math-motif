import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// The elements that group or adjust other content (MathML 3, 3.3 and 3.7): `math`, `mrow`,
/// `mstyle`, `mpadded`, `mphantom`, `mfenced`, `menclose`, `merror`, `maction`, `semantics`.
@Suite(.timeLimit(.minutes(10))) struct GroupingElementTests {
    private let pixel: CGFloat = 0.6

    private func assertSameBox(_ a: String, _ b: String, display: Bool = false, _ message: String = "",
                               sourceLocation: SourceLocation = #_sourceLocation) throws {
        let first = try innerBox(a, display: display), second = try innerBox(b, display: display)
        let label = message.isEmpty ? "\(a) vs \(b)" : message
        #expect(abs(first.width - second.width) <= 0.01, "width: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.ascent - second.ascent) <= 0.01, "ascent: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.descent - second.descent) <= 0.01, "descent: \(label)", sourceLocation: sourceLocation)
    }

    // MARK: Rows

    @Test("testARowSetsItsChildrenOnOneBaseline") @MainActor func testARowSetsItsChildrenOnOneBaseline() throws {
        let found = try inks("<mi mathcolor=\"red\">x</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi mathcolor=\"blue\">x</mi><mn>2</mn></msup><msqrt><mi mathcolor=\"lime\">x</mi></msqrt>",
                             display: true)
        let first = try #require(found[.red]), second = try #require(found[.blue]), third = try #require(found[.green])
        #expect(abs(first.minY - second.minY) <= 0.01); #expect(abs(first.minY - third.minY) <= 0.01)
        #expect(first.maxX < second.minX); #expect(second.maxX < third.minX)
        // A row's box is the sum of its children's advances and the union of their extents.
        let parts = try ["<mi>x</mi>", "<mfrac><mn>1</mn><mn>2</mn></mfrac>", "<msqrt><mi>y</mi></msqrt>", "<mspace width=\"1em\" height=\"3em\" depth=\"2em\"/>"].map { try innerBox($0) }
        let row = try innerBox("<mi>x</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mi>y</mi></msqrt><mspace width=\"1em\" height=\"3em\" depth=\"2em\"/>")
        #expect(abs(row.width - (parts.reduce(0) { $0 + $1.width })) <= 0.01)
        #expect(abs(row.ascent - parts.map(\.ascent).max()!) <= 0.01)
        #expect(abs(row.descent - parts.map(\.descent).max()!) <= 0.01)
    }

    @Test("testGroupingIsTransparent") @MainActor func testGroupingIsTransparent() throws {
        let flat = "<mi>a</mi><mo>+</mo><mi>b</mi>"
        for wrapped in ["<mrow>\(flat)</mrow>", "<mrow><mrow>\(flat)</mrow></mrow>", "<mstyle>\(flat)</mstyle>", "<mrow><mrow><mi>a</mi></mrow><mo>+</mo><mrow><mi>b</mi></mrow></mrow>",
                        "<semantics><mrow>\(flat)</mrow></semantics>", "<maction>\(flat.isEmpty ? "" : "<mrow>\(flat)</mrow>")</maction>", "<mpadded>\(flat)</mpadded>"] {
            try assertSameBox(wrapped, flat)
        }
        let empty = try innerBox("")
        #expect([empty.width, empty.ascent, empty.descent] == [0, 0, 0])
        for body in ["<mrow/>", "<mrow><mrow/><mrow/></mrow>", "<mstyle/>", "<mphantom/>", "<mpadded/>", "<semantics/>", "<maction/>", "<none/>", "<mprescripts/>",
                     "<malignmark/>", "<maligngroup/>", "<mi/>", "<mn/>", "<mo/>", "<mtext/>", "<mspace/>"] {
            let box = try innerBox(body)
            #expect([box.width, box.ascent, box.descent] == [0, 0, 0], Comment(rawValue: body))
            #expect(box.inkBounds == nil, Comment(rawValue: body))
        }
    }

    @Test("testElementsWithAnInferredRowMatchAnExplicitOne") @MainActor func testElementsWithAnInferredRowMatchAnExplicitOne() throws {
        let children = "<mi>a</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><mo>(</mo><mi>b</mi><mo>)</mo>"
        for element in ["msqrt", "mstyle", "merror", "mpadded", "mphantom", "menclose", "mtd", "mrow"] {
            for display in [false, true] {
                try assertSameBox("<\(element)>\(children)</\(element)>", "<\(element)><mrow>\(children)</mrow></\(element)>", display: display, element)
            }
        }
    }

    // MARK: The math element

    @Test("testDisplayAttributeSelectsDisplayStyle") @MainActor func testDisplayAttributeSelectsDisplayStyle() throws {
        let fraction = MathMLNode(name: "mfrac", children: [mi("a"), mi("b")])
        func height(_ attributes: [String: String], isDisplay: Bool = false) throws -> CGFloat {
            let layout = try MathLayout(MathMLNode(name: "math", attributes: attributes, children: [fraction]),
                                        style: MathStyle(fontSize: em, color: black, isDisplay: isDisplay))
            return layout.ascent + layout.descent
        }
        let text = try height([:]), display = try height(["display": "block"])
        #expect(display > text + 2)
        #expect(try height(["display": "inline"]) == text)
        #expect(try height([:], isDisplay: true) == display, "the style asks for display")
        #expect(try height(["displaystyle": "true"]) == display)
        #expect(try height(["display": "block", "displaystyle": "false"]) == text, "displaystyle overrides display")
        #expect(try height(["display": "bogus"]) == text)
        // Attributes that say nothing about layout are ignored.
        #expect(try height(["alttext": "a over b", "id": "eq1", "class": "c", "style": "color: red", "dir": "ltr", "href": "#", "xmlns": "x",
                                   "overflow": "scroll", "altimg": "a.png"]) == text)
        // The deprecated spelling, which `display` overrides, whatever it says.
        #expect(try height(["mode": "display"]) == display)
        #expect(try height(["mode": "inline"]) == text)
        #expect(try height(["mode": "display", "display": "inline"]) == text)
        #expect(try height(["mode": "display", "display": "bogus"]) == text)
    }

    /// MathML Core 2.1.2 and 3.1: `display` and the other enumerated attributes match ASCII
    /// case-insensitively, as the engine already does for `displaystyle`, `form` and `columnalign`.
    @Test("testEnumeratedAttributesIgnoreCaseAndSurroundingSpace") @MainActor func testEnumeratedAttributesIgnoreCaseAndSurroundingSpace() throws {
        func height(_ display: String) throws -> CGFloat {
            let layout = try MathLayout(MathMLNode(name: "math", attributes: ["display": display], children: [MathMLNode(name: "mfrac", children: [mi("a"), mi("b")])]),
                                        style: MathStyle(fontSize: em, color: black))
            return layout.ascent + layout.descent
        }
        let block = try height("block")
        #expect(try height("BLOCK") == block, "display=\"BLOCK\"")
        #expect(try height("Block") == block, "display=\"Block\"")
        #expect(try height(" block ") == block, "display=\" block \"")
        // mtable's side, likewise.
        let labeled = "<mlabeledtr><mtd><mtext mathcolor=\"red\">(1)</mtext></mtd><mtd><mspace width=\"3em\" height=\"1em\" mathbackground=\"blue\"/></mtd></mlabeledtr>"
        let left = try #require(try inks("<mtable side=\"left\">\(labeled)</mtable>")[.red])
        #expect(try abs(#require(try inks("<mtable side=\" left \">\(labeled)</mtable>")[.red]).minX - left.minX) <= pixel, "side=\" left \"")
    }

    // MARK: mpadded

    /// The box of a 10 × (6 + 4) px space padded with `attributes`.
    private func padded(_ attributes: String) throws -> MathBox {
        try innerBox("<mpadded \(attributes)><mspace width=\"10px\" height=\"6px\" depth=\"4px\"/></mpadded>")
    }

    @Test("testPaddedDimensions") @MainActor func testPaddedDimensions() throws {
        let plain = try padded("")
        #expect([plain.width, plain.ascent, plain.descent] == [10, 6, 4], "no attributes: the content's own box")
        let widths: [(String, CGFloat)] = [("20px", 20), ("1em", 20), ("+5px", 15), ("-4px", 6), ("200%", 20), ("+50%", 15), ("-50%", 5), ("2", 20), ("0", 0), ("0px", 0),
                                           ("2width", 20), ("1.5height", 9), ("50%depth", 2), ("+1width", 20), ("-0.5width", 5), ("+2height", 22),
                                           ("thickmathspace", 5 * em / 18), (" 20px ", 20), ("bogus", 10), ("", 10)]
        for (value, expected) in widths { #expect(try abs(padded("width=\"\(value)\"").width - expected) <= 0.01, "width=\(value)") }
        let heights: [(String, CGFloat)] = [("9px", 9), ("+2px", 8), ("-2px", 4), ("50%", 3), ("+100%", 12), ("2depth", 8), ("1width", 10), ("0", 0), ("bogus", 6)]
        for (value, expected) in heights { #expect(try abs(padded("height=\"\(value)\"").ascent - expected) <= 0.01, "height=\(value)") }
        let depths: [(String, CGFloat)] = [("1px", 1), ("+1px", 5), ("-1px", 3), ("150%", 6), ("1height", 6), ("0.5width", 5), ("0", 0)]
        for (value, expected) in depths { #expect(try abs(padded("depth=\"\(value)\"").descent - expected) <= 0.01, "depth=\(value)") }
        // Each attribute leaves the other dimensions alone, and they combine.
        let all = try padded("width=\"30px\" height=\"+4px\" depth=\"200%\"")
        #expect([all.width, all.ascent, all.descent] == [30, 10, 8])
        #expect(try padded("width=\"30px\"").ascent == 6); #expect(try padded("height=\"30px\"").width == 10)
    }

    /// MathML 3, 3.3.6.2: "specifying a decrement that would produce a net negative value …
    /// has the same effect as setting the attribute to zero … the effective bounding box of an
    /// mpadded element always has non-negative dimensions."
    @Test("testPaddedDimensionsNeverGoNegative") @MainActor func testPaddedDimensionsNeverGoNegative() throws {
        #expect(try abs(padded("width=\"-25px\"").width - 0) <= 0.01, "width decremented past zero")
        #expect(try abs(padded("height=\"-25px\"").ascent - 0) <= 0.01, "height decremented past zero")
        #expect(try abs(padded("depth=\"-25px\"").descent - 0) <= 0.01, "depth decremented past zero")
        #expect(try abs(padded("width=\"-300%\"").width - 0) <= 0.01)
        // What follows a padded box is never placed before where it began.
        let found = try inks("<mspace width=\"2em\" height=\"1em\" mathbackground=\"red\"/><mpadded width=\"-5em\"><mspace width=\"1em\"/></mpadded><mspace width=\"1em\" height=\"1em\" mathbackground=\"blue\"/>")
        #expect(try #require(found[.blue]).minX >= #require(found[.red]).maxX - pixel)
    }

    @Test("testPaddedOffsetsMoveTheContentWithoutResizingTheBox") @MainActor func testPaddedOffsetsMoveTheContentWithoutResizingTheBox() throws {
        func content(_ attributes: String) throws -> (box: MathBox, ink: CGRect) {
            let box = try innerBox("<mpadded \(attributes)><mspace width=\"10px\" height=\"6px\" depth=\"4px\" mathbackground=\"red\"/></mpadded>")
            return (box, try #require(box.inkBounds))
        }
        let cases: [(String, CGFloat, CGFloat)] = [("", 0, -4), ("lspace=\"5px\"", 5, -4), ("lspace=\"-3px\"", -3, -4), ("lspace=\"0.5width\"", 5, -4),
                                                   ("lspace=\"50%\"", 5, -4), ("voffset=\"3px\"", 0, -1), ("voffset=\"-3px\"", 0, -7), ("voffset=\"1height\"", 0, 2),
                                                   ("lspace=\"2px\" voffset=\"2px\"", 2, -2), ("lspace=\"bogus\" voffset=\"bogus\"", 0, -4)]
        for (attributes, x, y) in cases {
            let found = try content(attributes)
            #expect(abs(found.ink.minX - x) <= 0.01, Comment(rawValue: attributes)); #expect(abs(found.ink.minY - y) <= 0.01, Comment(rawValue: attributes))
            #expect([found.box.width, found.box.ascent, found.box.descent] == [10, 6, 4], "\(attributes) does not resize the box")
        }
        // The usual idiom: room on both sides.
        let both = try content("width=\"+10px\" lspace=\"5px\"")
        #expect(both.box.width == 20); #expect(both.ink.minX == 5); #expect(both.ink.maxX == 15)
        // A smashed box: content drawn, nothing reserved.
        let smashed = try content("width=\"0\" height=\"0\" depth=\"0\"")
        #expect([smashed.box.width, smashed.box.ascent, smashed.box.descent] == [0, 0, 0]); #expect(smashed.ink.width == 10)
    }

    // MARK: mphantom

    @Test("testPhantomsReserveRoomAndDrawNothing") @MainActor func testPhantomsReserveRoomAndDrawNothing() throws {
        for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", "<msqrt><mi>x</mi></msqrt>", "<mo>(</mo><mi>x</mi><mo>)</mo>",
                        "<mtable frame=\"solid\"><mtr><mtd><mi>a</mi></mtd></mtr></mtable>", "<menclose notation=\"box\"><mi>x</mi></menclose>",
                        "<mi mathbackground=\"red\">x</mi>", "<merror><mi>x</mi></merror>"] {
            for display in [false, true] {
                try assertSameBox("<mphantom>\(content)</mphantom>", content, display: display)
                #expect(try innerBox("<mphantom>\(content)</mphantom>", display: display).inkBounds == nil, Comment(rawValue: content))
            }
        }
        // A phantom fence still stretches, and a phantom strut still stretches real fences.
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        try assertSameBox("<mphantom><mo>(</mo></mphantom>\(tall)<mo>)</mo>", "<mo>(</mo>\(tall)<mo>)</mo>", display: true)
        try assertSameBox("<mo>(</mo><mi>x</mi><mphantom>\(tall)</mphantom><mo>)</mo>", "<mo>(</mo><mi>x</mi>\(tall)<mo>)</mo>", display: true)
    }

    // MARK: mfenced

    @Test("testFencedIsTheRowItAbbreviates") @MainActor func testFencedIsTheRowItAbbreviates() throws {
        // MathML 3, 3.3.8.2.
        let a = "<mi>a</mi>", b = "<mi>b</mi>", c = "<mi>c</mi>"
        func comma(_ text: String = ",") -> String { "<mo separator=\"true\">\(text)</mo>" }
        func row(_ open: String, _ inner: String, _ close: String) -> String {
            "<mrow><mo fence=\"true\" form=\"prefix\">\(open)</mo>\(inner)<mo fence=\"true\" form=\"postfix\">\(close)</mo></mrow>"
        }
        for display in [false, true] {
            try assertSameBox("<mfenced>\(a)\(b)</mfenced>", row("(", "<mrow>\(a)\(comma())\(b)</mrow>", ")"), display: display)
            try assertSameBox("<mfenced>\(a)</mfenced>", row("(", a, ")"), display: display, "one child needs no inner row")
            try assertSameBox("<mfenced>\(a)\(b)\(c)</mfenced>", row("(", "<mrow>\(a)\(comma())\(b)\(comma())\(c)</mrow>", ")"), display: display)
            try assertSameBox("<mfenced open=\"[\" close=\"]\">\(a)\(b)</mfenced>", row("[", "<mrow>\(a)\(comma())\(b)</mrow>", "]"), display: display)
            try assertSameBox("<mfenced open=\"{\" close=\"\">\(a)</mfenced>", "<mrow><mo fence=\"true\" form=\"prefix\">{</mo>\(a)</mrow>", display: display,
                              "an empty close draws no fence")
            try assertSameBox("<mfenced open=\"\" close=\"\">\(a)\(b)</mfenced>", "<mrow><mrow>\(a)\(comma())\(b)</mrow></mrow>", display: display)
            try assertSameBox("<mfenced separators=\";\">\(a)\(b)\(c)</mfenced>", row("(", "<mrow>\(a)\(comma(";"))\(b)\(comma(";"))\(c)</mrow>", ")"), display: display,
                              "the last separator repeats")
            try assertSameBox("<mfenced separators=\" ; , \">\(a)\(b)\(c)</mfenced>", row("(", "<mrow>\(a)\(comma(";"))\(b)\(comma())\(c)</mrow>", ")"), display: display,
                              "space in separators is ignored")
            try assertSameBox("<mfenced separators=\";,|\">\(a)\(b)</mfenced>", row("(", "<mrow>\(a)\(comma(";"))\(b)</mrow>", ")"), display: display,
                              "extra separators are unused")
            try assertSameBox("<mfenced separators=\"\">\(a)\(b)\(c)</mfenced>", row("(", "<mrow>\(a)\(b)\(c)</mrow>", ")"), display: display, "no separators")
            try assertSameBox("<mfenced open=\"|\" close=\"|\">\(a)</mfenced>", row("|", a, "|"), display: display)
            try assertSameBox("<mfenced open=\"⟨\" close=\"⟩\" separators=\"|\">\(a)\(b)</mfenced>", row("⟨", "<mrow>\(a)\(comma("|"))\(b)</mrow>", "⟩"), display: display)
        }
        // Its fences stretch like any others.
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        try assertSameBox("<mfenced>\(tall)</mfenced>", "<mrow><mo>(</mo>\(tall)<mo>)</mo></mrow>", display: true)
        try assertSameBox("<mfenced open=\"[\" close=\"]\"><mtable><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr></mtable></mfenced>",
                          "<mrow><mo>[</mo><mtable><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr></mtable><mo>]</mo></mrow>")
        #expect(try innerBox("<mfenced/>").width > 0.4 * em, "an empty mfenced is a pair of parentheses")
    }

    // MARK: menclose

    /// An enclosure around a red 2em × (1em + 0.5em) block: the box, the notation's own ink, and
    /// where the content went.
    private func enclosed(_ notation: String?) throws -> (box: MathBox, lines: CGRect?, content: CGRect) {
        let attribute = notation.map { "notation=\"\($0)\"" } ?? ""
        let body = "<menclose \(attribute)><mspace width=\"2em\" height=\"1em\" depth=\"0.5em\" mathbackground=\"red\"/></menclose>"
        let found = try inks(body)
        return (try innerBox(body), found[.black], try #require(found[.red]))
    }

    @Test("testStrikesAndUnknownNotationsDoNotResizeTheContent") @MainActor func testStrikesAndUnknownNotationsDoNotResizeTheContent() throws {
        for notation in ["horizontalstrike", "verticalstrike", "updiagonalarrow", "northeastarrow", "no-such-notation", ""] {
            let found = try enclosed(notation)
            #expect([found.box.width, found.box.ascent, found.box.descent] == [2 * em, em, 0.5 * em], Comment(rawValue: notation))
            #expect(abs(found.content.minX - 0) <= pixel, Comment(rawValue: notation))
        }
        for notation in ["no-such-notation", "", "Phasorangle", "Box"] { #expect(try enclosed(notation).lines == nil, "\(notation) draws nothing") }
        // A diagonal strike passes the content's corners by 0.2em along its slope, 0.12em of it up or
        // down, where the box makes room for it, and 0.16em to the side, where it does not.
        for notation in ["updiagonalstrike", "downdiagonalstrike", "updiagonalstrike downdiagonalstrike"] {
            let box = try enclosed(notation).box
            #expect(abs(box.width - 2 * em) <= 0.01, Comment(rawValue: notation))
            #expect(abs(box.ascent - 1.12 * em) <= 0.01, Comment(rawValue: notation)); #expect(abs(box.descent - 0.62 * em) <= 0.01, Comment(rawValue: notation))
        }
        // Each strike crosses the content the way its name says.
        let up = try #require(try inks("<menclose notation=\"updiagonalstrike\"><mspace width=\"2em\" height=\"1em\" depth=\"0.5em\"/></menclose>")[.black])
        #expect(abs(up.width - (2.32 * em)) <= 1.5); #expect(abs(up.height - (1.74 * em)) <= 1.5)
        let horizontal = try #require(try inks("<menclose notation=\"horizontalstrike\"><mspace width=\"2em\" height=\"1em\" depth=\"0.5em\"/></menclose>")[.black])
        #expect(abs(horizontal.midY - (0.25 * em)) <= pixel, "through the middle of the content")
        #expect(abs(horizontal.width - (2 * em)) <= 1.5); #expect(horizontal.height < 3)
        let vertical = try #require(try inks("<menclose notation=\"verticalstrike\"><mspace width=\"2em\" height=\"1em\" depth=\"0.5em\"/></menclose>")[.black])
        #expect(abs(vertical.midX - em) <= pixel); #expect(abs(vertical.height - (1.5 * em)) <= 1.5); #expect(vertical.width < 3)
    }

    @Test("testFramesPadTheContentAndDrawAtTheBoxEdge") @MainActor func testFramesPadTheContentAndDrawAtTheBoxEdge() throws {
        for notation in ["box", "roundedbox", "circle"] {
            let found = try enclosed(notation), lines = try #require(found.lines, Comment(rawValue: notation))
            #expect(found.box.width > 2 * em + 4, Comment(rawValue: notation))
            #expect(found.box.ascent > em + 2, Comment(rawValue: notation)); #expect(found.box.descent > 0.5 * em + 2, Comment(rawValue: notation))
            // The frame is the box's outline, and the content is centered inside it with clearance.
            #expect(abs(lines.minX - 0) <= pixel, Comment(rawValue: notation)); #expect(abs(lines.maxX - found.box.width) <= pixel, Comment(rawValue: notation))
            #expect(abs(lines.maxY - found.box.ascent) <= pixel, Comment(rawValue: notation)); #expect(abs(lines.minY - (-found.box.descent)) <= pixel, Comment(rawValue: notation))
            #expect(abs(found.content.midX - (found.box.width / 2)) <= pixel, Comment(rawValue: notation))
            #expect(found.content.minX > 2, Comment(rawValue: notation)); #expect(found.content.maxY < found.box.ascent - 2, Comment(rawValue: notation))
            #expect(abs(found.content.minY - (-0.5 * em)) <= pixel, "the content stays on its baseline: \(notation)")
        }
        let box = try enclosed("box").box, circle = try enclosed("circle").box
        #expect(circle.width > box.width + 4, "an ellipse around the padded box is larger than it")
        #expect(circle.height > box.height + 4)
    }

    @Test("testSideNotationsDrawOnTheirSides") @MainActor func testSideNotationsDrawOnTheirSides() throws {
        let frame = try enclosed("box")
        func lines(_ notation: String) throws -> CGRect {
            let found = try enclosed(notation)
            #expect(abs(found.box.width - frame.box.width) <= 0.01, "\(notation) pads like a box")
            return try #require(found.lines, Comment(rawValue: notation))
        }
        let width = frame.box.width, top = frame.box.ascent, bottom = -frame.box.descent
        let left = try lines("left"), right = try lines("right"), both = try lines("top bottom")
        #expect(abs(left.midX - 0) <= 1.5); #expect(left.width < 3); #expect(abs(left.height - (top - bottom)) <= 1.5)
        #expect(abs(right.midX - width) <= 1.5); #expect(right.width < 3)
        #expect(abs(both.maxY - top) <= pixel); #expect(abs(both.minY - bottom) <= pixel)
        // A line that no upright side meets stops 0.04em short of the box's edge.
        let short = 0.04 * em
        #expect(abs(both.minX - short) <= pixel); #expect(abs(both.maxX - (width - short)) <= pixel)
        // Combinations: all four sides are the box; actuarial is top and right and madruwb bottom and right, and
        // their lines are as long as the box.
        #expect(try lines("left right top bottom") == #require(frame.lines))
        for (named, sides) in [("actuarial", "top right"), ("madruwb", "bottom right")] {
            let whole = try lines(named), open = try lines(sides)
            #expect([whole.maxX, whole.minY, whole.maxY] == [open.maxX, open.minY, open.maxY], Comment(rawValue: named))
            #expect(abs(whole.minX) <= pixel); #expect(abs(open.minX - short) <= pixel, Comment(rawValue: sides))
        }
        #expect(try lines("  top \n left  ") == lines("left top"), "notations are separated by any white space")
        // Alone, a line over or under the content is the bar of mover or munder.
        let content = "<mspace width=\"2em\" height=\"1em\" depth=\"0.5em\"/>"
        for (notation, bar) in [("top", "<mover>\(content)<mo>¯</mo></mover>"), ("bottom", "<munder>\(content)<mo>_</mo></munder>")] {
            let line = "<menclose notation=\"\(notation)\">\(content)</menclose>"
            try assertSameBox(line, bar)
            #expect(try inks(line) == inks(bar), Comment(rawValue: notation))
        }
        // Long division: a bar over and a curve at the left. It is also the default notation.
        let division = try enclosed("longdiv"), fallback = try enclosed(nil)
        #expect(fallback.box.width == division.box.width); #expect(fallback.lines == division.lines)
        #expect(division.box.width > frame.box.width, "room for the curve")
        #expect(try abs(#require(division.lines).maxY - top) <= pixel)
        #expect(try division.content.maxX < #require(division.lines).maxX)
    }

    @Test("testEveryNotationKeepsItsInkInsideItsBox") @MainActor func testEveryNotationKeepsItsInkInsideItsBox() throws {
        let notations = ["box", "roundedbox", "circle", "left", "right", "top", "bottom", "longdiv", "actuarial", "madruwb", "radical",
                         "updiagonalstrike", "downdiagonalstrike", "horizontalstrike", "verticalstrike", "box updiagonalstrike", "circle horizontalstrike",
                         "radical box", "longdiv circle", "phasorangle", "phasorangle box", "phasorangle circle", "phasorangle longdiv"]
        for notation in notations {
            for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", "<mn>1234567</mn>"] {
                let box = try innerBox("<menclose notation=\"\(notation)\">\(content)</menclose>")
                let ink = try #require(box.inkBounds), label = "\(notation) around \(content)"
                // A diagonal strike passes its content by up to 0.2em at the sides.
                #expect(ink.minX >= -0.2 * em, "left: \(label)"); #expect(ink.maxX <= box.width + 0.2 * em, "right: \(label)")
                #expect(ink.maxY <= box.ascent + 0.01, "top: \(label)"); #expect(ink.minY >= -box.descent - 0.01, "bottom: \(label)")
            }
        }
    }

    /// The arrowhead of `updiagonalarrow` is part of the enclosure: it must not be drawn outside
    /// the box, over whatever is next to it.
    @Test("testTheDiagonalArrowStaysInsideItsBox") @MainActor func testTheDiagonalArrowStaysInsideItsBox() throws {
        // Content wide, tall and ordinary, and content smaller than the head: a period, a minus sign, a bar.
        let contents = ["<mspace width=\"3em\" height=\"0.5em\"/>", "<mspace width=\"0.5em\" height=\"3em\"/>", "<mi>x</mi>", "<mn>1234567</mn>",
                        "<mo>.</mo>", "<mo>−</mo>", "<mo>|</mo>"]
        for notation in ["updiagonalarrow", "updiagonalstrike updiagonalarrow", "box updiagonalarrow", "circle updiagonalarrow"] {
            for content in contents {
                let box = try innerBox("<menclose notation=\"\(notation)\">\(content)</menclose>"), label = "\(notation) around \(content)"
                let ink = try #require(box.inkBounds)
                #expect(ink.maxX <= box.width + 0.01, "right: \(label)"); #expect(ink.maxY <= box.ascent + 0.01, "top: \(label)")
                #expect(ink.minX >= -0.01, "left: \(label)"); #expect(ink.minY >= -box.descent - 0.01, "bottom: \(label)")
            }
        }
    }

    /// The box makes room for the head where the head needs it, and the arrow is drawn as it was:
    /// from corner to corner of the content, and so is the strike that converters write with it.
    @Test("testTheDiagonalArrowGrowsItsBoxByItsHead") @MainActor func testTheDiagonalArrowGrowsItsBoxByItsHead() throws {
        let barb = 0.25 * em
        func enclosure(_ notation: String, _ content: String) throws -> (box: MathBox, lines: CGRect) {
            let body = "<menclose notation=\"\(notation)\">\(content)</menclose>"
            return (try innerBox(body), try #require(try inks(body)[.black], Comment(rawValue: body)))
        }
        // Wide content: the upper barb passes the top, and nothing else moves.
        let wide = "<mspace width=\"3em\" height=\"0.5em\"/>"
        let over = try enclosure("updiagonalarrow", wide)
        #expect([over.box.width, over.box.descent] == [3 * em, 0], "room above only")
        #expect(over.box.ascent > 0.5 * em + 1); #expect(over.box.ascent < 0.5 * em + barb / 2, "less than half a barb")
        #expect(try abs(over.box.ascent - #require(over.box.inkBounds).maxY) <= 0.01, "what the head needs and no more")
        #expect(abs(over.lines.minX) <= 1.5); #expect(abs(over.lines.minY) <= 1.5)
        #expect(abs(over.lines.maxX - 3 * em) <= 1.5, "the tip is the content's corner")
        // Tall content: the lower barb passes the right side.
        let tall = "<mspace width=\"0.5em\" height=\"3em\"/>"
        let beside = try enclosure("updiagonalarrow", tall)
        #expect([beside.box.ascent, beside.box.descent] == [3 * em, 0], "room at the right only")
        #expect(beside.box.width > 0.5 * em + 1); #expect(beside.box.width < 0.5 * em + barb / 2)
        #expect(try abs(beside.box.width - #require(beside.box.inkBounds).maxX) <= 0.01)
        #expect(abs(beside.lines.minX) <= 1.5); #expect(abs(beside.lines.maxY - 3 * em) <= 1.5)
        // With the strike the box is the arrow's, and with a frame the room is outside the frame.
        try assertSameBox("<menclose notation=\"updiagonalstrike updiagonalarrow\">\(wide)</menclose>", "<menclose notation=\"updiagonalarrow\">\(wide)</menclose>")
        let framed = try innerBox("<menclose notation=\"box\">\(wide)</menclose>"), both = try innerBox("<menclose notation=\"box updiagonalarrow\">\(wide)</menclose>")
        #expect([both.width, both.descent] == [framed.width, framed.descent]); #expect(both.ascent > framed.ascent + 0.5)
        // Content narrower than the head is long has a barb past its left side too, and moves along to make room.
        let narrow = "<menclose notation=\"updiagonalarrow\"><mspace width=\"0.1em\" height=\"1em\" mathbackground=\"red\"/></menclose>"
        let thin = try innerBox(narrow), content = try #require(try inks(narrow)[.red])
        #expect(content.minX > 1, "room at the left"); #expect(thin.width > content.maxX + 1, "and at the right")
        #expect([thin.ascent, thin.descent] == [em, 0])
    }

    @Test("testTheNortheastArrowIsTheUpDiagonalArrowDrawnOnce") @MainActor func testTheNortheastArrowIsTheUpDiagonalArrowDrawnOnce() throws {
        for content in ["<mi>x</mi>", "<mspace width=\"0.5em\" height=\"3em\"/>"] {
            for names in ["northeastarrow", "updiagonalarrow northeastarrow", "northeastarrow northeastarrow"] {
                try assertSameBox("<menclose notation=\"\(names)\">\(content)</menclose>",
                                               "<menclose notation=\"updiagonalarrow\">\(content)</menclose>")
                #expect(try inks("<menclose notation=\"\(names)\">\(content)</menclose>") == inks("<menclose notation=\"updiagonalarrow\">\(content)</menclose>"))
            }
        }
    }

    @Test("testThePhasorAngleStandsClearOfItsContent") @MainActor func testThePhasorAngleStandsClearOfItsContent() throws {
        // Content of no height, ordinary content, and content far taller than the angle is wide.
        for (width, height) in [(2.0, 0.0), (2.0, 1.0), (0.5, 8.0)] {
            let body = "<menclose notation=\"phasorangle\"><mspace width=\"\(width)em\" height=\"\(height)em\" depth=\"0.5em\" mathbackground=\"red\"/></menclose>"
            let found = try inks(body), lines = try #require(found[.black]), content = try #require(found[.red]), box = try innerBox(body)
            #expect(abs(lines.minX) <= pixel); #expect(abs(lines.maxX - box.width) <= pixel, "the line runs under the content")
            #expect(lines.minY < content.minY - 2, "and clear of it")
            #expect(content.minX > 0.25 * em, "the slanted side is before the content")
            #expect(lines.height >= 0.6 * em - 1.5, "content with little height still gets an angle")
        }
    }

    // MARK: merror, maction, semantics

    @Test("testErrorsAreFramedInRed") @MainActor func testErrorsAreFramedInRed() throws {
        let found = try inks("<merror><mtext>bad input</mtext></merror>")
        let frame = try #require(found[.red]), text = try #require(found[.black])
        #expect(frame.insetBy(dx: 1, dy: 1).contains(text), "\(frame) should frame \(text)")
        let box = try innerBox("<merror><mtext>bad input</mtext></merror>"), plain = try innerBox("<mtext>bad input</mtext>")
        #expect(box.width > plain.width + 2); #expect(box.ascent > plain.ascent + 1); #expect(box.descent > plain.descent + 1)
        #expect(abs(frame.maxX - box.width) <= pixel)
    }

    @Test("testActionShowsItsSelectedChild") @MainActor func testActionShowsItsSelectedChild() throws {
        let children = "<mi>a</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mi>c</mi></msqrt>"
        let shown = ["<mi>a</mi>", "<mfrac><mn>1</mn><mn>2</mn></mfrac>", "<msqrt><mi>c</mi></msqrt>"]
        try assertSameBox("<maction>\(children)</maction>", shown[0], "the first child by default")
        for (selection, expected) in [("1", 0), ("2", 1), ("3", 2), (" 2 ", 1), ("0", 0), ("4", 0), ("-1", 0), ("bogus", 0), ("", 0), ("99999999999999999999", 0)] {
            try assertSameBox("<maction actiontype=\"toggle\" selection=\"\(selection)\">\(children)</maction>", shown[expected], "selection=\(selection)")
        }
        for actiontype in ["tooltip", "statusline", "input", "no-such-type"] {
            try assertSameBox("<maction actiontype=\"\(actiontype)\">\(children)</maction>", shown[0], actiontype)
        }
    }

    @Test("testSemanticsShowsItsPresentationChild") @MainActor func testSemanticsShowsItsPresentationChild() throws {
        let annotations = "<annotation encoding=\"application/x-tex\">\\frac{1}{2}</annotation>"
            + "<annotation-xml encoding=\"MathML-Content\"><apply><divide/><cn>1</cn><cn>2</cn></apply></annotation-xml>"
            + "<annotation-xml encoding=\"application/xhtml+xml\"><span xmlns=\"http://www.w3.org/1999/xhtml\">½</span></annotation-xml>"
        let fraction = "<mfrac><mn>1</mn><mn>2</mn></mfrac>"
        for display in [false, true] {
            try assertSameBox("<semantics>\(fraction)\(annotations)</semantics>", fraction, display: display)
            try assertSameBox("<semantics>\(annotations)\(fraction)</semantics>", fraction, display: display, "annotations first")
        }
        let none = try innerBox("<semantics>\(annotations)</semantics>")
        #expect([none.width, none.ascent, none.descent] == [0, 0, 0], "only annotations: nothing to show")
        // Content MathML is drawn and read as its presentation annotation, past any other.
        for encoding in ["MathML-Presentation", " application/MathML-Presentation+xml "] {
            let content = "<semantics><apply><divide/><cn>1</cn><cn>2</cn></apply>\(annotations)<annotation-xml encoding=\"\(encoding)\">\(fraction)</annotation-xml></semantics>"
            try assertSameBox(content, fraction, encoding)
            #expect(try mathML(content).accessibilityDescription == mathML(fraction).accessibilityDescription)
        }
        // Without one it is drawn itself.
        try assertSameBox("<semantics><ci>x</ci>\(annotations)</semantics>", "<mi>x</mi>")
        // No other annotation's content is laid out, whatever it holds.
        #expect(throws: Never.self) { try typeset("<semantics><mi>x</mi><annotation-xml><no-such-element><mfrac/></no-such-element></annotation-xml></semantics>") }
    }

    /// What is read aloud is what is drawn: the selected child of an action, and the
    /// presentation child of `semantics`, whichever position it is in.
    @Test("testTheSpokenReadingFollowsTheChildThatIsDrawn") @MainActor func testTheSpokenReadingFollowsTheChildThatIsDrawn() throws {
        #expect(try mathML("<maction selection=\"1\"><mi>a</mi><mi>b</mi></maction>").accessibilityDescription == "a")
        #expect(try mathML("<maction actiontype=\"toggle\" selection=\"2\"><mi>a</mi><mi>b</mi></maction>").accessibilityDescription == "b", "selection=2 draws b")
        for actiontype in ["tooltip", "statusline"] {
            #expect(try mathML("<maction actiontype=\"\(actiontype)\" selection=\"2\"><mi>a</mi><mi>b</mi></maction>").accessibilityDescription == "a", "b is the message")
        }
        #expect(try mathML("<semantics><mi>x</mi><annotation encoding=\"TeX\">x</annotation></semantics>").accessibilityDescription == "x")
        #expect(try mathML("<semantics><annotation encoding=\"TeX\">x</annotation><mi>x</mi></semantics>").accessibilityDescription == "x", "the annotation comes first, and x is drawn")
    }

    /// The core converts Content MathML, so the tree that it is handed must have all that it parsed:
    /// the text of a `cn` and the places of its `sep`s.
    @Test("testContentMarkupIsDrawnAndReadAsPresentationMarkup") @MainActor func testContentMarkupIsDrawnAndReadAsPresentationMarkup() throws {
        for (content, presentation) in [
            ("<apply><plus/><ci>é</ci><cn type=\"rational\">1<sep/>2</cn></apply>", "<mi>é</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac>"),
            ("<apply><root/><ci><msub><mi>x</mi><mn>1</mn></msub></ci></apply>", "<msqrt><msub><mi>x</mi><mn>1</mn></msub></msqrt>"),
            ("<apply><csymbol cd=\"arith1\">divide</csymbol><ci>a</ci><ci>b</ci></apply>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>"),
        ] {
            try assertSameBox(content, presentation)
            #expect(try mathML(content).accessibilityDescription == mathML(presentation).accessibilityDescription)
        }
    }

    // MARK: What is not MathML

    @Test("testUnknownElementsThrowUnsupportedWithTheirName") @MainActor func testUnknownElementsThrowUnsupportedWithTheirName() {
        for name in ["foo", "div", "span", "svg", "mspan", "mmath", "MI", "Mrow"] {
            #expect(throws: MathLayoutError.unsupported(name), Comment(rawValue: name)) { try typeset("<\(name)/>") }
            #expect(throws: MathLayoutError.unsupported(name), "\(name), nested") {
                try typeset("<mrow><mi>x</mi><mfrac><mi>a</mi><\(name)><mi>b</mi></\(name)></mfrac></mrow>")
            }
        }
        // The first unsupported element in document order is the one reported.
        #expect(throws: MathLayoutError.unsupported("foo")) { try typeset("<foo/><bar/>") }
        // Hidden content is still checked: a phantom or an unselected action child is not laid out twice.
        #expect(throws: MathLayoutError.unsupported("foo")) { try typeset("<mphantom><foo/></mphantom>") }
        #expect(throws: Never.self, "only the selected child is laid out") { try typeset("<maction selection=\"1\"><mi>x</mi><foo/></maction>") }
    }
}
