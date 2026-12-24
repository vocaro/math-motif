import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// Token elements (MathML 3, 3.2): `mi`, `mn`, `mtext`, `ms`, `mspace`, their whitespace, and
/// the attributes every token takes: `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`.
@Suite(.timeLimit(.minutes(10))) struct TokenTests {
    private func assertSameLayout(_ a: String, _ b: String, display: Bool = false, accuracy: CGFloat = 0.01,
                                  _ message: String = "", sourceLocation: SourceLocation = #_sourceLocation) throws {
        let first = try typeset(a, display: display), second = try typeset(b, display: display)
        let label = message.isEmpty ? "\(a) vs \(b)" : message
        #expect(abs(first.width - second.width) <= accuracy, "width: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.ascent - second.ascent) <= accuracy, "ascent: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.descent - second.descent) <= accuracy, "descent: \(label)", sourceLocation: sourceLocation)
    }

    // MARK: Whitespace (MathML 3, 2.1.7: trimmed at the ends and collapsed inside)

    @Test("testWhitespaceAroundAnIdentifierOrNumberDoesNotChangeIt") @MainActor func testWhitespaceAroundAnIdentifierOrNumberDoesNotChangeIt() throws {
        // A single-letter `mi` is italic however the markup is indented.
        try assertSameLayout("<mi> x </mi>", "<mi>x</mi>")
        try assertSameLayout("<mi>x </mi>", "<mi>x</mi>")
        try assertSameLayout("<mi>\n    x\n  </mi>", "<mi>x</mi>")
        try assertSameLayout("<mn> 12 </mn>", "<mn>12</mn>")
        try assertSameLayout("<msup><mi> x </mi><mn> 2 </mn></msup>", "<msup><mi>x</mi><mn>2</mn></msup>")
    }

    @Test("testWhitespaceAroundAnOperatorDoesNotChangeIt") @MainActor func testWhitespaceAroundAnOperatorDoesNotChangeIt() throws {
        // The operator dictionary is keyed on the trimmed text: spacing, fences and stretching.
        try assertSameLayout("<mi>a</mi><mo> + </mo><mi>b</mi>", "<mi>a</mi><mo>+</mo><mi>b</mi>")
        try assertSameLayout("<mi>a</mi><mo>\n=\n</mo><mi>b</mi>", "<mi>a</mi><mo>=</mo><mi>b</mi>")
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        try assertSameLayout("<mo> ( </mo>\(tall)<mo> ) </mo>", "<mo>(</mo>\(tall)<mo>)</mo>", display: true)
        try assertSameLayout("<munderover><mo> ∑ </mo><mi>i</mi><mi>n</mi></munderover>",
                             "<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>", display: true)
    }

    @Test("testInteriorWhitespaceCollapsesToOneSpace") @MainActor func testInteriorWhitespaceCollapsesToOneSpace() throws {
        let one = try typeset("<mtext>a b</mtext>").width
        #expect(try abs(typeset("<mtext>a   b</mtext>").width - one) <= 0.01)
        #expect(try abs(typeset("<mtext>a\n\t b</mtext>").width - one) <= 0.01)
        #expect(try one > typeset("<mtext>ab</mtext>").width + 2)
        #expect(try typeset("<mtext>a&#xA0;&#xA0;&#xA0;b</mtext>").width > one + 4, "no-break spaces do not collapse")
    }

    // MARK: Identifiers and numbers

    @Test("testSingleCharacterIdentifiersUseMathItalic") @MainActor func testSingleCharacterIdentifiersUseMathItalic() throws {
        try assertSameLayout("<mi>x</mi>", "<mi mathvariant=\"italic\">x</mi>")
        try assertSameLayout("<mi>x</mi>", "<mi mathvariant=\"normal\">𝑥</mi>", "the italic x is U+1D465")
        try assertSameLayout("<mi>h</mi>", "<mi mathvariant=\"normal\">ℎ</mi>", "italic h is the Planck constant")
        try assertSameLayout("<mi>α</mi>", "<mi mathvariant=\"normal\">𝛼</mi>")
        try assertSameLayout("<mi>Γ</mi>", "<mi mathvariant=\"normal\">𝛤</mi>")
        // Characters with no italic form are unchanged.
        try assertSameLayout("<mi>∞</mi>", "<mi mathvariant=\"normal\">∞</mi>")
        try assertSameLayout("<mi>ℝ</mi>", "<mi mathvariant=\"normal\">ℝ</mi>")
    }

    @Test("testMultiCharacterIdentifiersAndNumbersAreUpright") @MainActor func testMultiCharacterIdentifiersAndNumbersAreUpright() throws {
        try assertSameLayout("<mi>sin</mi>", "<mi mathvariant=\"normal\">sin</mi>")
        try assertSameLayout("<mi>sin</mi>", "<mtext>sin</mtext>")
        try assertSameLayout("<mn>3.14</mn>", "<mtext>3.14</mtext>")
        #expect(try typeset("<mi mathvariant=\"italic\">sin</mi>").width != typeset("<mi>sin</mi>").width)
    }

    @Test("testEveryMathVariantIsDrawnWithItsUnicodeStyle") @MainActor func testEveryMathVariantIsDrawnWithItsUnicodeStyle() throws {
        let styled: [(String, String)] = [
            ("bold", "𝐑"), ("italic", "𝑅"), ("bold-italic", "𝑹"), ("double-struck", "ℝ"), ("bold-fraktur", "𝕽"),
            ("script", "ℛ"), ("bold-script", "𝓡"), ("fraktur", "ℜ"), ("sans-serif", "𝖱"), ("bold-sans-serif", "𝗥"),
            ("sans-serif-italic", "𝘙"), ("sans-serif-bold-italic", "𝙍"), ("monospace", "𝚁"),
        ]
        for (variant, literal) in styled {
            try assertSameLayout("<mi mathvariant=\"\(variant)\">R</mi>", "<mi mathvariant=\"normal\">\(literal)</mi>", variant)
        }
        try assertSameLayout("<mn mathvariant=\"bold\">12</mn>", "<mn>𝟏𝟐</mn>")
        try assertSameLayout("<mi mathvariant=\" Bold \">R</mi>", "<mi mathvariant=\"bold\">R</mi>", "trimmed and case-insensitive")
        try assertSameLayout("<mi mathvariant=\"no-such-variant\">x</mi>", "<mi>x</mi>", "an unknown value is ignored")
        for legacy in ["initial", "tailed", "looped", "stretched"] {
            try assertSameLayout("<mi mathvariant=\"\(legacy)\">R</mi>", "<mi mathvariant=\"normal\">R</mi>", legacy)
        }
        // No font macOS comes with has these forms of seen, so the letter is drawn.
        for variant in ["initial", "tailed", "looped", "stretched", "double-struck"] {
            try assertSameLayout("<mi mathvariant=\"\(variant)\">س</mi>", "<mi mathvariant=\"normal\">س</mi>", variant)
        }
    }

    @Test("testMathVariantIsInherited") @MainActor func testMathVariantIsInherited() throws {
        try assertSameLayout("<mstyle mathvariant=\"bold\"><mi>x</mi><mn>1</mn></mstyle>",
                             "<mi mathvariant=\"bold\">x</mi><mn mathvariant=\"bold\">1</mn>")
        try assertSameLayout("<mstyle mathvariant=\"bold\"><mi mathvariant=\"normal\">x</mi></mstyle>", "<mi mathvariant=\"normal\">x</mi>",
                             "a token's own value wins")
        try assertSameLayout("<math mathvariant=\"double-struck\"><mi>R</mi></math>", "<mi mathvariant=\"double-struck\">R</mi>")
    }

    @Test("testDeprecatedFontAttributesMapToVariants") @MainActor func testDeprecatedFontAttributesMapToVariants() throws {
        try assertSameLayout("<mi fontweight=\"bold\">x</mi>", "<mi mathvariant=\"bold\">x</mi>")
        try assertSameLayout("<mi fontstyle=\"italic\">sin</mi>", "<mi mathvariant=\"italic\">sin</mi>")
        try assertSameLayout("<mi fontweight=\"bold\" fontstyle=\"italic\">x</mi>", "<mi mathvariant=\"bold-italic\">x</mi>")
        try assertSameLayout("<mi fontstyle=\"normal\">x</mi>", "<mi mathvariant=\"normal\">x</mi>")
        try assertSameLayout("<mi fontweight=\"bold\" mathvariant=\"script\">L</mi>", "<mi mathvariant=\"script\">L</mi>", "mathvariant wins")
        try assertSameLayout("<mi fontsize=\"40px\">x</mi>", "<mi mathsize=\"40px\">x</mi>")
        #expect(Rendering(try typeset("<mi color=\"red\">x</mi>")).bounds(.black) == nil)
    }

    // MARK: Strings and spaces

    @Test("testStringLiteralsAreQuoted") @MainActor func testStringLiteralsAreQuoted() throws {
        try assertSameLayout("<ms>ab</ms>", "<mtext>\"ab\"</mtext>")
        try assertSameLayout("<ms lquote=\"«\" rquote=\"»\">ab</ms>", "<mtext>«ab»</mtext>")
        try assertSameLayout("<ms lquote=\"\" rquote=\"\">ab</ms>", "<mtext>ab</mtext>")
    }

    @Test("testSpaceHasExactlyItsAttributesAndNoInk") @MainActor func testSpaceHasExactlyItsAttributesAndNoInk() throws {
        let space = try typeset("<mspace width=\"10px\" height=\"6px\" depth=\"4px\"/>")
        #expect(abs(space.width - 10) <= 0.001)
        #expect(abs(space.ascent - 6) <= 0.001)
        #expect(abs(space.descent - 4) <= 0.001)
        #expect(Rendering(space).bounds() == nil)
        let empty = try typeset("<mspace/>")
        #expect([empty.width, empty.ascent, empty.descent] == [0, 0, 0])
        #expect(try abs(typeset("<mspace width=\"2em\"/>").width - (2 * em)) <= 0.001)
        #expect(try abs(typeset("<mspace width=\"2em\"/>", size: 11).width - 22) <= 0.001)
        #expect(try abs(typeset("<mspace width=\"12pt\"/>").width - 16) <= 0.001, "a CSS point is 4/3 px")
        #expect(try abs(typeset("<mspace width=\"thickmathspace\"/>").width - (5 * em / 18)) <= 0.001)
        #expect(try abs(typeset("<mspace width=\" 1em \"/>").width - em) <= 0.001, "surrounding space is trimmed")
        #expect(height(try typeset("<mspace width=\"bogus\" height=\"1e3px\"/>")) == 0, "invalid lengths are ignored")
        // An ex is the font's x-height; an em follows the current size.
        let ex = try typeset("<mspace width=\"1ex\"/>").width
        #expect(try abs(ex - typeset("<mi mathvariant=\"normal\">x</mi>").ascent) <= 1)
        #expect(try abs(typeset("<mstyle scriptlevel=\"1\"><mspace width=\"1em\"/></mstyle>").width - (0.7 * em)) <= 0.01)
        #expect(try abs(typeset("<mstyle mathsize=\"30px\"><mspace width=\"1em\"/></mstyle>").width - 30) <= 0.01)
        // Space separates its neighbors by exactly its width.
        let a = try innerBox("<mi>a</mi>").width, b = try innerBox("<mi>b</mi>").width
        #expect(try abs(innerBox("<mi>a</mi><mspace width=\"7px\"/><mi>b</mi>").width - (a + 7 + b)) <= 0.001)
    }

    // MARK: Size

    @Test("testMathSizeScalesTheToken") @MainActor func testMathSizeScalesTheToken() throws {
        let x = try innerBox("<mi>x</mi>").width
        for (value, factor) in [("200%", 2.0), ("2em", 2), ("40px", 2), ("30pt", 2), ("2", 2), ("normal", 1), ("big", 1.2), ("small", 1 / 1.2),
                                (" BIG ", 1.2)] {
            #expect(try abs(innerBox("<mi mathsize=\"\(value)\">x</mi>").width - (x * factor)) <= 0.03, "mathsize=\(value)")
        }
        for ignored in ["", "huge", "-2em", "0", "0px", "1e2px", "12 px px"] {
            #expect(try abs(innerBox("<mi mathsize=\"\(ignored)\">x</mi>").width - x) <= 0.001, "mathsize=\(ignored) is ignored")
        }
        // The size is inherited, and percentages compound.
        #expect(try abs(innerBox("<mstyle mathsize=\"200%\"><mi mathsize=\"50%\">x</mi></mstyle>").width - x) <= 0.03)
        #expect(try abs(innerBox("<mstyle mathsize=\"40px\"><mi>x</mi></mstyle>").width - (2 * x)) <= 0.03)
    }

    @Test("testLayoutScalesWithTheFontSize") @MainActor func testLayoutScalesWithTheFontSize() throws {
        let bodies = ["<mi>x</mi><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac>", "<msqrt><mi>a</mi><mo>+</mo><mi>b</mi></msqrt>",
                      "<msup><mi>x</mi><mn>2</mn></msup>", "<mo>(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo>"]
        for body in bodies {
            for display in [false, true] {
                let small = try typeset(body, size: 20, display: display), large = try typeset(body, size: 40, display: display)
                #expect(abs(large.width - (2 * small.width)) <= 0.02 * large.width, Comment(rawValue: body))
                #expect(abs(large.ascent - (2 * small.ascent)) <= 0.02 * height(large), Comment(rawValue: body))
                #expect(abs(large.descent - (2 * small.descent)) <= 0.02 * height(large), Comment(rawValue: body))
            }
        }
    }

    // MARK: Color

    @Test("testMathColorPaintsTheInk") @MainActor func testMathColorPaintsTheInk() throws {
        for color in ["red", "#f00", "#FF0000", "#ff0000ff"] {
            let rendering = Rendering(try typeset("<mi mathcolor=\"\(color)\">x</mi>"))
            #expect(rendering.bounds(.red) != nil, Comment(rawValue: color))
            #expect(rendering.bounds(.black) == nil, Comment(rawValue: color))
        }
        // Inherited, overridden, and an invalid value keeps the inherited color.
        let mixed = Rendering(try typeset("<mstyle mathcolor=\"red\"><mi>a</mi><mi mathcolor=\"blue\">b</mi><mi mathcolor=\"nope\">c</mi></mstyle>"))
        let red = try #require(mixed.bounds(.red)), blue = try #require(mixed.bounds(.blue))
        #expect(mixed.bounds(.black) == nil)
        #expect(red.minX < blue.minX)
        #expect(red.maxX > blue.maxX, "c, after b, is red again")
        // The style's color is the default.
        let styled = try MathLayout(mathML("<mi>x</mi>"), style: MathStyle(fontSize: em, color: CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)))
        #expect(Rendering(styled).bounds(.blue) != nil)
        #expect(Rendering(styled).bounds(.black) == nil)
        #expect(Rendering(try typeset("<mi mathcolor=\"transparent\">x</mi>")).bounds() == nil)
    }

    @Test("testRulesAndDrawnPartsTakeTheirElementsColor") @MainActor func testRulesAndDrawnPartsTakeTheirElementsColor() throws {
        // A fraction's bar, a radical's sign and bar, an enclosure and table lines.
        for body in ["<mfrac mathcolor=\"red\"><mspace width=\"1em\"/><mspace width=\"1em\"/></mfrac>",
                     "<msqrt mathcolor=\"red\"><mspace width=\"1em\" height=\"1ex\"/></msqrt>",
                     "<menclose notation=\"box\" mathcolor=\"red\"><mspace width=\"1em\" height=\"1ex\"/></menclose>",
                     "<mtable frame=\"solid\" mathcolor=\"red\"><mtr><mtd><mspace width=\"1em\" height=\"1ex\"/></mtd></mtr></mtable>",
                     "<mrow mathcolor=\"red\"><mo>(</mo><mspace width=\"1em\" height=\"3em\" depth=\"2em\"/><mo>)</mo></mrow>"] {
            let rendering = Rendering(try typeset(body))
            #expect(rendering.bounds(.red) != nil, Comment(rawValue: body))
            #expect(rendering.bounds(.black) == nil, Comment(rawValue: body))
        }
        let fraction = Rendering(try typeset("<mfrac><mi mathcolor=\"red\">a</mi><mi mathcolor=\"blue\">b</mi></mfrac>"))
        #expect(fraction.bounds(.black) != nil, "the bar keeps the fraction's color")
    }

    @Test("testMathBackgroundFillsTheElementsBox") @MainActor func testMathBackgroundFillsTheElementsBox() throws {
        let filled = Rendering(try typeset("<mspace width=\"2em\" height=\"1em\" depth=\"0.5em\" mathbackground=\"blue\"/>"))
        let blue = try #require(filled.bounds(.blue))
        #expect(abs(blue.minX - 0) <= 0.5); #expect(abs(blue.width - (2 * em)) <= 0.75)
        #expect(abs(blue.maxY - em) <= 0.5); #expect(abs(blue.minY - (-0.5 * em)) <= 0.5)
        // The background is behind the element's ink and covers it.
        let behind = Rendering(try typeset("<mi mathbackground=\"lime\" mathcolor=\"red\">x</mi>"))
        let green = try #require(behind.bounds(.green)), red = try #require(behind.bounds(.red))
        #expect(green.insetBy(dx: -1.5, dy: -0.5).contains(red), "\(green) should contain \(red)")
        // It does not change the layout, and an invalid or transparent one draws nothing.
        try assertSameLayout("<mi mathbackground=\"lime\">x</mi>", "<mi>x</mi>", accuracy: 0.5)
        for none in ["transparent", "bogus", "#00f0"] {
            #expect(Rendering(try typeset("<mspace width=\"1em\" height=\"1em\" mathbackground=\"\(none)\"/>")).bounds() == nil, Comment(rawValue: none))
        }
        let translucent = Rendering(try typeset("<mspace width=\"1em\" height=\"1em\" mathbackground=\"#ff000080\"/>"))
        #expect(abs(translucent.color(at: CGPoint(x: em / 2, y: em / 2)).alpha - 0.5) <= 0.02)
        // A phantom still shows its own background, but nothing of its content.
        let phantom = Rendering(try typeset("<mphantom mathbackground=\"blue\"><mi mathcolor=\"red\">x</mi></mphantom>"))
        #expect(phantom.bounds(.blue) != nil); #expect(phantom.bounds(.red) == nil)
    }

    // MARK: Lengths
}
