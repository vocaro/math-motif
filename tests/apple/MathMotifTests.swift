import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct MathMotifTests: MathTestCase {
    @Test("testUsesThePlatformMathFont") @MainActor func testUsesThePlatformMathFont() {
        let font = MathFont.named(nil)
        #expect(CTFontCopyPostScriptName(font.base) as String == "STIXTwoMath-Regular")
        #expect(CTFontHasTable(font.base, CTFontTableTag(kCTFontTableMATH)))
        #expect(FontConstants(font.base).scriptPercentScaleDown == 70)
    }

    @Test("testFractionIsTallerThanItsRowAndStraddlesTheAxis") @MainActor func testFractionIsTallerThanItsRowAndStraddlesTheAxis() throws {
        let row = try layout("<mi>a</mi><mo>+</mo><mi>b</mi>")
        let fraction = try layout("<mfrac><mi>a</mi><mi>b</mi></mfrac>")
        #expect(fraction.ascent > row.ascent)
        #expect(fraction.descent > row.descent)
        let display = try layout("<mfrac><mi>a</mi><mi>b</mi></mfrac>", display: true)
        #expect(height(display) > height(fraction), "display style uses full-size parts and larger shifts")
        // Text-style parts are a script level down.
        #expect(fraction.width < display.width)
    }

    @Test("testLineThicknessZeroStacksWithoutARule") @MainActor func testLineThicknessZeroStacksWithoutARule() throws {
        let stack = try layout("<mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac>", display: true)
        let fraction = try layout("<mfrac><mi>n</mi><mi>k</mi></mfrac>", display: true)
        #expect(height(stack) > 0)
        let thick = try layout("<mfrac linethickness=\"thick\"><mi>n</mi><mi>k</mi></mfrac>", display: true)
        #expect(height(thick) >= height(fraction))
    }

    @Test("testSuperscriptIsRaisedAndShrunk") @MainActor func testSuperscriptIsRaisedAndShrunk() throws {
        let base = try layout("<mi>x</mi>")
        let power = try layout("<msup><mi>x</mi><mn>2</mn></msup>")
        let two = try layout("<mn>2</mn>")
        #expect(power.ascent > base.ascent + 0.2 * two.ascent)
        let scriptWidth = power.width - base.width - FontConstants.named(nil).spaceAfterScript * 20
        #expect(abs((scriptWidth / two.width) - 0.7) <= 0.05)
        let subscripted = try layout("<msub><mi>x</mi><mn>2</mn></msub>")
        #expect(subscripted.descent > base.descent + 0.2 * two.ascent)
        #expect(subscripted.ascent < power.ascent)
    }

    @Test("testSubAndSuperscriptsKeepTheirGap") @MainActor func testSubAndSuperscriptsKeepTheirGap() throws {
        let both = try layout("<msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup>")
        let power = try layout("<msup><mi>x</mi><mn>2</mn></msup>")
        let sub = try layout("<msub><mi>x</mi><mi>i</mi></msub>")
        #expect(both.ascent >= power.ascent - 0.01)
        #expect(both.descent >= sub.descent - 0.01)
    }

    @Test("testScriptSizesShrinkToAMinimum") @MainActor func testScriptSizesShrinkToAMinimum() throws {
        func size(_ level: Int) throws -> CGFloat {
            let box = try innerBox("<mstyle scriptlevel=\"\(level)\"><mi>x</mi></mstyle>", size: 17)
            guard case .glyphs(let run) = try #require(box.items.first) else { return 0 }
            return CTFontGetSize(run.font)
        }
        #expect(try abs(size(1) - (17 * 0.7)) <= 0.001)
        #expect(try abs(size(2) - (17 * 0.6)) <= 0.001, "STIX's 55% is clamped to 60%")
        #expect(try abs(size(5) - (17 * 0.6)) <= 0.001)
        #expect(try abs(size(0) - 17) <= 0.001)
    }

    @Test("testRadicalCoversItsRadicand") @MainActor func testRadicalCoversItsRadicand() throws {
        let radicand = try layout("<mfrac><mi>a</mi><mi>b</mi></mfrac>")
        let root = try layout("<msqrt><mfrac><mi>a</mi><mi>b</mi></mfrac></msqrt>")
        #expect(root.ascent > radicand.ascent)
        #expect(root.descent >= radicand.descent)
        #expect(root.width > radicand.width)
        let indexed = try layout("<mroot><mi>x</mi><mn>3</mn></mroot>")
        let square = try layout("<msqrt><mi>x</mi></msqrt>")
        #expect(indexed.width > square.width - 0.01)
    }

    @Test("testStretchyFencesGrowWithTheirRow") @MainActor func testStretchyFencesGrowWithTheirRow() throws {
        let plain = try layout("<mo>(</mo><mi>x</mi><mo>)</mo>")
        let tall = try layout("<mo>(</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac><mo>)</mo>", display: true)
        let content = try layout("<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>", display: true)
        #expect(height(tall) > height(plain) * 1.5)
        #expect(height(tall) >= height(content) * 0.9)
        let unstretched = try layout("<mo stretchy=\"false\">(</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac><mo stretchy=\"false\">)</mo>",
                                     display: true)
        #expect(abs(height(unstretched) - height(content)) <= 0.01)
    }

    @Test("testVeryTallFencesUseGlyphAssemblies") @MainActor func testVeryTallFencesUseGlyphAssemblies() throws {
        let rows = (1...12).map { "<mtr><mtd><mn>\($0)</mn></mtd></mtr>" }.joined()
        let table = try layout("<mtable>\(rows)</mtable>")
        let fenced = try layout("<mo>{</mo><mtable>\(rows)</mtable><mo>}</mo>")
        #expect(height(fenced) >= height(table) * 0.9)
        let brace = try stretchedBox("{", ascent: 200, descent: 190)
        #expect(abs(brace.height - max(390 * 0.901, 390 - 10)) <= 6, "TeX's delimiter factor and shortfall")
        #expect(abs(((brace.ascent - brace.descent) / 2) - constant(\.axisHeight)) <= 0.5, "symmetric fences center on the math axis")
    }

    @Test("testHorizontalStretchCoversTheBase") @MainActor func testHorizontalStretchCoversTheBase() throws {
        let label = try layout("<mstyle scriptlevel=\"1\"><mtext>a long arrow label</mtext></mstyle>")
        let arrow = try layout("<mover><mo>→</mo><mtext>a long arrow label</mtext></mover>")
        #expect(arrow.width >= label.width - 0.01)
        let brace = try layout("<munder><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mo>⏟</mo></munder>")
        let row = try layout("<mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi>")
        #expect(brace.descent > row.descent + 2)
        #expect(abs(brace.width - row.width) <= 1)
    }

    @Test("testLimitsGoUnderAndOverInDisplayStyleOnly") @MainActor func testLimitsGoUnderAndOverInDisplayStyleOnly() throws {
        let sum = "<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover>"
        let display = try layout(sum, display: true)
        let inline = try layout(sum)
        let bare = try layout("<mo>∑</mo>", display: true)
        #expect(display.ascent > bare.ascent)
        #expect(display.descent > bare.descent)
        #expect(height(display) > height(inline))
        // In text style the limits become scripts beside the operator.
        let operatorWidth = try layout("<mo>∑</mo>").width
        #expect(inline.width > operatorWidth + 5)
        #expect(display.width < inline.width + operatorWidth)
        // Integrals do not take movable limits, and are larger in display style.
        let integral = try layout("<mo>∫</mo>", display: true), small = try layout("<mo>∫</mo>")
        #expect(height(integral) > height(small) * 1.3)
    }

    @Test("testAccentSitsOnItsBase") @MainActor func testAccentSitsOnItsBase() throws {
        let base = try layout("<mi>x</mi>")
        let hat = try layout("<mover><mi>x</mi><mo>^</mo></mover>")
        #expect(hat.ascent > base.ascent)
        #expect(hat.ascent < base.ascent * 2.2)
        let wide = try layout("<mover><mrow><mi>x</mi><mi>y</mi><mi>z</mi></mrow><mo>^</mo></mover>")
        let row = try layout("<mi>x</mi><mi>y</mi><mi>z</mi>")
        #expect(wide.ascent > row.ascent)
        #expect(wide.width >= row.width - 0.01)
    }

    @Test("testOperatorSpacingFollowsTheDictionaryAndForm") @MainActor func testOperatorSpacingFollowsTheDictionaryAndForm() throws {
        let a = try layout("<mi>a</mi>").width, b = try layout("<mi>b</mi>").width
        let plus = try layout("<mo>+</mo>").width
        let sum = try layout("<mi>a</mi><mo>+</mo><mi>b</mi>").width
        #expect(abs((sum - (a + b + plus)) - (2 * 20 * 4 / 18)) <= 0.5, "medium space each side of a binary operator")
        let relation = try layout("<mi>a</mi><mo>=</mo><mi>b</mi>").width - a - b - (try layout("<mo>=</mo>").width)
        #expect(abs(relation - (2 * 20 * 5 / 18)) <= 0.5)
        // A prefix minus, and a minus after a relation or an opening fence, are unary.
        let minus = try layout("<mo>−</mo>").width, three = try layout("<mn>3</mn>").width
        #expect(try abs(layout("<mo>−</mo><mn>3</mn>").width - (minus + three)) <= 0.5)
        let equals = try layout("<mi>x</mi><mo>=</mo><mo>−</mo><mn>3</mn>").width
        #expect(try abs(equals - layout("<mi>x</mi><mo>=</mo><mrow><mo>−</mo><mn>3</mn></mrow>").width) <= 0.01)
        #expect(try abs(layout("<mo>-</mo>").width - minus) <= 0.01, "hyphen-minus draws as the minus sign")
    }

    /// `mtext` is space-like, so an operator between two is its row's only in-flow child: the
    /// row is an embellished operator, and with no enclosing row it must space the operator itself.
    @Test("testOperatorBetweenTextOperandsKeepsItsSpacing") @MainActor func testOperatorBetweenTextOperandsKeepsItsSpacing() throws {
        let relation: CGFloat = 2 * 20 * 5 / 18
        /// The laid-out width less the widths of the parts laid out alone, as the report measured.
        func space(_ parts: [String], wrap: (String) -> String = { $0 }) throws -> CGFloat {
            try layout(wrap(parts.joined())).width - parts.reduce(0) { try $0 + layout(wrap($1)).width }
        }
        let identifiers = try space(["<mi>a</mi>", "<mo>=</mo>", "<mi>b</mi>"])
        let texts = ["<mtext>future value</mtext>", "<mo>=</mo>", "<mtext>principal</mtext>"]
        #expect(abs(identifiers - relation) <= 0.5)
        #expect(try abs(space(texts) - relation) <= 0.01)
        #expect(try abs(space(["<mtext>future value</mtext>", "<mo>=</mo>", "<mi>b</mi>"]) - identifiers) <= 0.5)
        #expect(try abs(space(texts, wrap: { "<mtable><mtr><mtd>\($0)</mtd></mtr></mtable>" }) - relation) <= 0.01)
        // A binary operator between texts is spaced as one, not drawn as a sign.
        #expect(try abs(space(["<mtext>a</mtext>", "<mo>+</mo>", "<mtext>b</mtext>"]) - (2 * 20 * 4 / 18)) <= 0.01)

        /// The space an `=` gets where `wrap` puts it: the width it adds over an unspaced one.
        func added(_ wrap: (String) -> String) throws -> CGFloat {
            try layout(wrap("<mo>=</mo>")).width - layout(wrap("<mo lspace=\"0\" rspace=\"0\">=</mo>")).width
        }
        let between = { (operator: String) in "<mtext>a</mtext>\(`operator`)<mtext>b</mtext>" }
        // Wrapped in an mrow, in a cell, as a radicand: still no enclosing row to space it.
        #expect(try abs((added { "<mrow>\(between($0))</mrow>" }) - relation) <= 0.01)
        #expect(try abs((added { "<mtable><mtr><mtd><mrow>\(between($0))</mrow></mtd></mtr></mtable>" }) - relation) <= 0.01)
        #expect(try abs((added { "<msqrt>\(between($0))</msqrt>" }) - relation) <= 0.01)
        #expect(try abs((added { "<msqrt><mrow>\(between($0))</mrow></msqrt>" }) - relation) <= 0.01)
        // Split across rows, each side is still spaced exactly once.
        #expect(try abs((added { "<mtext>a</mtext><mrow>\($0)<mtext>b</mtext></mrow>" }) - relation) <= 0.01)
        // An enclosing row spaces an embellished row as a whole, once.
        #expect(try abs((added { "<mi>x</mi><mrow>\(between($0))</mrow><mi>y</mi>" }) - relation) <= 0.01)
        // Space only towards a neighbor: an operator alone, or at an edge, is not padded there.
        #expect(try abs((added { $0 }) - 0) <= 0.01)
        #expect(try abs((added { "<mrow>\($0)</mrow>" }) - 0) <= 0.01)
        #expect(try abs((added { "<mtext>a</mtext>\($0)" }) - (relation / 2)) <= 0.01)
        // Scripts drop relation spacing, as before.
        #expect(try abs((added { "<msub><mi>x</mi><mrow>\(between($0))</mrow></msub>" }) - 0) <= 0.01)
    }

    /// With two operators the row is no embellished operator, and each takes its form from its
    /// place among the in-flow children, which the texts are not. They are operands all the same.
    @Test("testEveryOperatorOfAWordEquationIsSpaced") @MainActor func testEveryOperatorOfAWordEquationIsSpaced() throws {
        let medium: CGFloat = 2 * 20 * 4 / 18, thick: CGFloat = 2 * 20 * 5 / 18, product = 2 * 20 * productSpace
        /// The space `symbol` gets in `body`, where `OP` marks it: the width it adds over an unspaced one.
        func added(_ symbol: String, in body: String) throws -> CGFloat {
            try layout(body.replacingOccurrences(of: "OP", with: "<mo>\(symbol)</mo>")).width
                - layout(body.replacingOccurrences(of: "OP", with: "<mo lspace=\"0\" rspace=\"0\">\(symbol)</mo>")).width
        }
        let value = "<mtext>future value</mtext>", principal = "<mtext>principal</mtext>", rate = "<mtext>rate</mtext>"
        // A product after a relation, a sum before one, and a relation last among the operators.
        #expect(try abs(added("×", in: "\(value)<mo>=</mo>\(principal)OP\(rate)") - product) <= 0.01)
        #expect(try abs(added("=", in: "\(value)OP\(principal)<mo>×</mo>\(rate)") - thick) <= 0.01)
        #expect(try abs(added("−", in: "\(value)OP\(principal)<mo>=</mo>\(rate)") - medium) <= 0.01)
        #expect(try abs(added("+", in: "\(value)OP\(principal)<mo>=</mo>\(rate)") - medium) <= 0.01)
        #expect(try abs(added("=", in: "\(value)<mo>−</mo>\(principal)OP\(rate)") - thick) <= 0.01)
        // Text on one side is operand enough for a product, whatever is on the other.
        #expect(try abs(added("×", in: "\(value)<mo>=</mo>\(principal)OP<msup><mrow><mo>(</mo><mn>1</mn><mo>+</mo><mi>r</mi><mo>)</mo></mrow><mi>n</mi></msup>") - product) <= 0.01)
        #expect(try abs(added("×", in: "\(value)OP<mi>b</mi><mo>=</mo><mi>c</mi>") - product) <= 0.01)
        #expect(try abs(added("+", in: "<mn>5</mn><mtext> apples </mtext>OP<mn>3</mn><mtext> pears</mtext>") - medium) <= 0.01)
        // Wrapped text is text; an image glyph and its alt are too.
        #expect(try abs(added("×", in: "<mi>y</mi><mo>=</mo><mstyle mathcolor=\"red\">\(principal)</mstyle>OP<mrow>\(rate)</mrow>") - product) <= 0.01)
        #expect(try abs(added("×", in: "<mi>y</mi><mo>=</mo><mglyph alt=\"principal\"/>OP<mi>r</mi>") - product) <= 0.01)
        // A sign stays a sign: before a number or an identifier MathML's forms decide, text or no text,
        // and white space is not an operand.
        #expect(try abs(added("−", in: "<mtext>if </mtext>OP<mi>x</mi><mo>&gt;</mo><mn>0</mn>") - 0) <= 0.01)
        #expect(try abs(added("−", in: "<mtext>Total: </mtext>OP<mn>5</mn>") - 0) <= 0.01)
        #expect(try abs(added("−", in: "<mi>x</mi><mo>=</mo><mtext> </mtext>OP<mn>3</mn>") - 0) <= 0.01)
        #expect(try abs(added("−", in: "<mi>x</mi><mo>=</mo><mspace width=\"1em\"/>OP<mn>3</mn>") - 0) <= 0.01)
        #expect(try abs(added("−", in: "<mi>x</mi><mo>=</mo>OP<mtext>rate</mtext>") - 0) <= 0.01)
        #expect(try abs(added("+", in: "<mi>x</mi>OP") - 0) <= 0.01)
    }

    @Test("testMathVariants") @MainActor func testMathVariants() throws {
        for (variant, text, styled) in [
            ("italic", "x", "𝑥"), ("italic", "h", "ℎ"), ("italic", "α", "𝛼"), ("double-struck", "RZ1", "ℝℤ𝟙"), ("bold", "v2", "𝐯𝟐"),
            ("fraktur", "gH", "𝔤ℌ"), ("script", "L", "ℒ"), ("sans-serif-bold-italic", "ω", "𝟂"), ("bold-italic", "x", "𝒙"),
        ] {
            let drawn = try drawnGlyphs(partBox(MathMLNode(name: "mtext", attributes: ["mathvariant": variant], text: text)))
            #expect(try drawn == drawnGlyphs(partBox(MathMLNode(name: "mtext", text: styled))), "\(variant) \(text)")
            #expect(try drawn != drawnGlyphs(partBox(MathMLNode(name: "mtext", text: text))), "\(variant) \(text)")
        }
    }

    @Test("testSingleLetterIdentifiersAreItalic") @MainActor func testSingleLetterIdentifiersAreItalic() throws {
        let italic = try layout("<mi>x</mi>"), upright = try layout("<mi mathvariant=\"normal\">x</mi>")
        #expect(italic.width != upright.width)
        let function = try layout("<mi>sin</mi>"), text = try layout("<mtext>sin</mtext>")
        #expect(abs(function.width - text.width) <= 0.01, "multi-letter identifiers are upright")
    }

    @Test("testTablesAlignOnTheAxisAndGrow") @MainActor func testTablesAlignOnTheAxisAndGrow() throws {
        let one = try layout("<mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr></mtable>")
        let two = try layout("<mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable>")
        #expect(height(two) > height(one) * 1.8)
        let axis = FontConstants.named(nil).axisHeight * 20
        #expect(abs(((two.ascent - two.descent) / 2) - axis) <= 0.5)
        let labeled = try layout("<mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>x</mi></mtd></mlabeledtr></mtable>")
        #expect(try labeled.width > layout("<mtext>(1)</mtext>").width + (try layout("<mi>x</mi>").width))
    }

    @Test("testRemainingElementsLayOut") @MainActor func testRemainingElementsLayOut() throws {
        let bodies = [
            "<menclose notation=\"box circle roundedbox updiagonalstrike downdiagonalstrike longdiv top bottom left right actuarial madruwb horizontalstrike verticalstrike unknown\"><mi>x</mi></menclose>",
            "<mpadded width=\"+1em\" height=\"2ex\" depth=\"50%\" lspace=\"0.2em\" voffset=\"-0.1em\"><mi>x</mi></mpadded>",
            "<mphantom><mi>x</mi></mphantom>", "<mspace width=\"1em\" height=\"1ex\" depth=\"0.5ex\"/>",
            "<mfenced open=\"[\" close=\"]\" separators=\";,\"><mi>a</mi><mi>b</mi><mi>c</mi></mfenced>",
            "<semantics><mi>x</mi><annotation encoding=\"TeX\">x</annotation></semantics>",
            "<maction actiontype=\"toggle\" selection=\"2\"><mi>a</mi><mi>b</mi></maction>",
            "<merror><mtext>error</mtext></merror>", "<ms>text</ms>",
            "<mstyle mathcolor=\"red\" mathbackground=\"#ff08\" mathsize=\"big\" scriptlevel=\"+1\" displaystyle=\"true\"><mi>x</mi></mstyle>",
            "<mmultiscripts><mi>C</mi><mi>k</mi><none/><mprescripts/><mi>n</mi><none/></mmultiscripts>",
            "<mfrac bevelled=\"true\"><mn>1</mn><mn>2</mn></mfrac>",
            "<munder accentunder=\"true\"><mi>x</mi><mo>_</mo></munder>",
            "<mtable frame=\"dashed\" rowlines=\"solid\" columnlines=\"dashed\" columnalign=\"left right\" align=\"baseline 1\"><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd columnalign=\"center\"><mi>d</mi></mtd></mtr></mtable>",
            "<mi>sin</mi><mo>\u{2061}</mo><mi>x</mi><mo>\u{2062}</mo><mi>y</mi>",
        ]
        for body in bodies {
            let result = try layout(body)
            #expect(result.width > 0, Comment(rawValue: body))
            #expect(result.ascent.isFinite && result.descent.isFinite, Comment(rawValue: body))
        }
        #expect(try abs(layout("<mphantom><mi>x</mi></mphantom>").width - layout("<mi>x</mi>").width) <= 0.01)
        #expect(ink(try layout("<mphantom><mi>x</mi></mphantom>")) == nil, "phantoms take space but draw nothing")
    }

    @Test("testUnsupportedAndInvalidMarkupThrow") @MainActor func testUnsupportedAndInvalidMarkupThrow() throws {
        #expect(throws: MathLayoutError.unsupported("mnosuch")) { try layout("<mrow><mi>x</mi><mnosuch/></mrow>") }
        #expect(throws: MathLayoutError.invalidMarkup("mfrac")) { try layout("<mfrac><mi>x</mi></mfrac>") }
        #expect(throws: (any Error).self) { try MathMLNode.parse(xml: Data("<math><mi>x</math>".utf8)) }
        #expect(throws: (any Error).self) { try MathMLNode.parse(xml: Data(#"<!DOCTYPE m [<!ENTITY a "aaaa">]><math><mi>&a;</mi></math>"#.utf8)) }
    }

    @Test("testUntrustedInputIsBounded") @MainActor func testUntrustedInputIsBounded() throws {
        let deep = String(repeating: "<mrow>", count: 100) + "<mi>x</mi>" + String(repeating: "</mrow>", count: 100)
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try layout(deep) }
        let deepNode = (0..<10_000).reduce(MathMLNode(name: "mi", text: "x")) { inner, _ in MathMLNode(name: "mrow", children: [inner]) }
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try MathLayout(deepNode, style: MathStyle(fontSize: 17, color: black)) }
        let wide = MathMLNode(name: "math", children: Array(repeating: MathMLNode(name: "mi", text: "x"), count: 30_000))
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(wide, style: MathStyle(fontSize: 17, color: black)) }
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try layout("<mspace width=\"1e9em\"/><mspace width=\"999em\"/><mspace width=\"999em\"/><mspace width=\"999em\"/>") }
        let long = try layout("<mtext>\(String(repeating: "a", count: 40_000))</mtext>", size: 1)
        #expect(long.width <= MathLimits.extent)
        #expect(throws: (any Error).self) { try layout("<mtext>\(String(repeating: "a", count: 60_000))</mtext>", size: 1) }
        // Hostile stretch requests stay bounded.
        let rows = String(repeating: "<mtr><mtd><mn>1</mn></mtd></mtr>", count: 400)
        let tall = try layout("<mo>(</mo><mtable>\(rows)</mtable><mo>)</mo>", size: 4)
        #expect(height(tall) < MathLimits.extent)
    }

    @Test("testBoxCoversItsInk") @MainActor func testBoxCoversItsInk() throws {
        let bodies = [
            "<mi>f</mi>", "<msup><mi>f</mi><mn>2</mn></msup>", "<mo>∫</mo>", "<mi>j</mi>",
            "<msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup>", "<mover><mi>A</mi><mo>~</mo></mover>",
            "<msqrt><mfrac><mi>a</mi><mi>b</mi></mfrac></msqrt>", "<menclose notation=\"circle\"><mi>x</mi></menclose>",
        ]
        for body in bodies {
            for display in [false, true] {
                let result = try layout(body, display: display)
                guard let ink = ink(result) else { Issue.record(Comment(rawValue: body)); continue }
                #expect(ink.minX >= -0.5, Comment(rawValue: body))
                #expect(ink.maxX <= result.width + 0.5, Comment(rawValue: body))
                #expect(ink.maxY <= result.ascent + 0.5, Comment(rawValue: body))
                #expect(ink.minY >= -result.descent - 0.5, Comment(rawValue: body))
            }
        }
    }

    @Test("testLayoutIsDeterministicAndThreadSafe") @MainActor func testLayoutIsDeterministicAndThreadSafe() throws {
        let body = "<mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac>"
        let parsed = try node(body, display: true)
        let reference = try MathLayout(parsed, style: MathStyle(fontSize: 19, color: black, isDisplay: true))
        let results = UnsafeMutableBufferPointer<CGFloat>.allocate(capacity: 64 * 3)
        defer { results.deallocate() }
        let sendable = SendableBuffer(buffer: results)
        DispatchQueue.concurrentPerform(iterations: 64) { index in
            let layout = try? MathLayout(parsed, style: MathStyle(fontSize: 19, color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1),
                                                                  isDisplay: true))
            sendable.buffer[index * 3] = layout?.width ?? -1
            sendable.buffer[index * 3 + 1] = layout?.ascent ?? -1
            sendable.buffer[index * 3 + 2] = layout?.descent ?? -1
        }
        for index in 0..<64 {
            #expect(results[index * 3] == reference.width)
            #expect(results[index * 3 + 1] == reference.ascent)
            #expect(results[index * 3 + 2] == reference.descent)
        }
        let again = try MathLayout(parsed, style: MathStyle(fontSize: 19, color: black, isDisplay: true))
        #expect(ink(again) == ink(reference))
    }

    @Test("testFallsBackWithoutAMathFont") @MainActor func testFallsBackWithoutAMathFont() throws {
        let missing = try layout("<mfrac><mi>a</mi><mi>b</mi></mfrac>", font: "NoSuchFont-Regular")
        let standard = try layout("<mfrac><mi>a</mi><mi>b</mi></mfrac>")
        #expect(missing.width == standard.width, "an unknown font name uses the platform's math font")
        // A text font has no MATH table: fallback constants and drawn fences.
        let plain = try layout("<mo>(</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac><mo>)</mo><msqrt><mi>x</mi></msqrt>",
                               display: true, font: "Helvetica")
        let content = try layout("<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>", display: true, font: "Helvetica")
        #expect(height(plain) >= height(content) * 0.9)
        #expect(ink(plain) != nil)
    }

    @Test("testParsesNamespacesTokensAndReferences") @MainActor func testParsesNamespacesTokensAndReferences() throws {
        let parsed = try MathMLNode.parse(xml: Data("""
        <m:math xmlns:m="http://www.w3.org/1998/Math/MathML" alttext="x"><m:mrow><m:mi> x </m:mi><m:mo>&#x2212;</m:mo><m:mtext>a<m:malignmark/>b</m:mtext></m:mrow></m:math>
        """.utf8))
        #expect(parsed.name == "math")
        #expect(parsed.attributes["alttext"] == "x")
        let row = parsed.children[0]
        #expect(row.children.map(\.name) == ["mi", "mo", "mtext"])
        #expect(row.children[1].text == "\u{2212}")
        #expect(row.children[2].text == "ab")
        #expect(row.children[2].children.map(\.name) == ["malignmark"])
    }

    @Test("testAccessibilityDescription") @MainActor func testAccessibilityDescription() throws {
        #expect(try node("<msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn>").accessibilityDescription == "x squared plus 1")
        #expect(try node("<mfrac><mi>a</mi><mi>b</mi></mfrac>").accessibilityDescription == "a over b")
        #expect(try node("<mfrac><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mi>c</mi></mfrac>").accessibilityDescription == "start fraction a plus b over c end fraction")
        #expect(try node("<msqrt><mi>x</mi></msqrt>").accessibilityDescription == "the square root of x")
        #expect(try node("<msub><mi>x</mi><mn>1</mn></msub><mo>=</mo><mo>−</mo><mn>3</mn>").accessibilityDescription == "x sub 1 equals minus 3")
    }

    /// The README's Swift example, which `drawReadmeExample` has verbatim, and the statements of
    /// doc/examples/Drawing.swift, so they keep compiling.
    @Test("testReadmeExample") @MainActor func testReadmeExample() throws {
        let context = try #require(CGContext(data: nil, width: 400, height: 200, bitsPerComponent: 8, bytesPerRow: 0,
                                              space: CGColorSpaceCreateDeviceRGB(),
                                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        let shown = try readmeSwiftExample(), tested = try testedReadmeExample()
        #expect(shown == tested, """
            The Swift example under "Quick start" in README.md is not the one that is tested. Make the imports \
            and the statements between the marks in tests/apple/ReadmeExample.swift the same as README.md's.
            """)
        let readme = try drawReadmeExample(in: context)
        #expect(readme.layout.width > 0)
        #expect(readme.formula.accessibilityDescription == "start fraction a over b squared end fraction")

        let markup = #"<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"#
        let formula = try MathMLNode.parse(xml: Data(markup.utf8))
        let layout = try MathLayout(formula, style: MathStyle(
            fontSize: 17, color: CGColor(gray: 0, alpha: 1), isDisplay: true))
        layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
        #expect(layout.width > 0)
        #expect(layout.ascent > 0)
        #expect(layout.descent > 0)
        #expect(formula.accessibilityDescription == "start fraction a over b squared end fraction")
    }

    /// The Swift examples in doc/examples for line breaking, images and readings, verbatim.
    @Test("testReadmeFeatureExamples") @MainActor func testReadmeFeatureExamples() throws {
        func drawBroken(_ formula: MathMLNode, style: MathStyle, in context: CGContext) throws {
            // A display formula in a 320-point column: every row, stacked under the first row's baseline.
            let block = try MathLayout(formula, style: style, maximumWidth: 320)
            block.draw(in: context, baselineOrigin: CGPoint(x: 0, y: block.descent))

            // An inline formula that starts where 90 points are left on its text line. Each row is a
            // fragment with its own box: place one on each following text line and draw it there.
            let inline = try MathLayout(formula, style: style, maximumWidth: 320, firstRowMaximumWidth: 90)
            var baseline = CGPoint(x: 230, y: 400)
            for row in inline.rows {
                row.draw(in: context, baselineOrigin: baseline)
                baseline = CGPoint(x: 0, y: baseline.y - 24)
            }
        }

        func style(images: [String: CGImage]) -> MathStyle {
            let provider = MathImageProvider { source in images[source] }
            return MathStyle(fontSize: 17, color: CGColor(gray: 0, alpha: 1), imageProvider: provider)
        }

        func reading(of formula: MathMLNode) -> String {
            let reading = formula.accessibilityDescription(locale: Locale(identifier: "fr-CA"))
            // reading.language is "fr": speak reading.text with a French voice.
            return reading.text // "début de fraction a sur b au carré fin de fraction"
        }

        let context = try #require(CGContext(data: nil, width: 400, height: 500, bitsPerComponent: 8, bytesPerRow: 0,
                                              space: CGColorSpaceCreateDeviceRGB(),
                                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        let image = try #require(context.makeImage())
        let sum = (1...16).map { "<mi>term\($0)</mi>" }.joined(separator: "<mo>+</mo>") + "<mo>+</mo><mi><mglyph src=\"a.png\" alt=\"a\"/></mi>"
        let long = try node("<mi>y</mi><mo>=</mo>" + sum)
        try drawBroken(long, style: style(images: ["a.png": image]), in: context)
        let inline = try MathLayout(long, style: style(images: [:]), maximumWidth: 320, firstRowMaximumWidth: 90)
        #expect(inline.rows.count > 2)
        #expect(inline.rows[0].width <= 90)
        let markup = #"<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"#
        #expect(reading(of: try MathMLNode.parse(xml: Data(markup.utf8))) == "début de fraction a sur b au carré fin de fraction")
        #expect(MathReading.languages == ["en", "fr", "de", "es", "it"])
    }
}

private struct SendableBuffer: @unchecked Sendable {
    let buffer: UnsafeMutableBufferPointer<CGFloat>

}

