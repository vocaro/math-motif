import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// `mfrac`, `msqrt` and `mroot` (MathML 3, 3.3.2–3.3.3; MathML Core 3.3.2–3.3.3): where the
/// bar, the parts, the radical sign and the index go, measured from their ink.
@Suite(.timeLimit(.minutes(10))) struct FractionAndRadicalTests {
    private let axis = constant(\.axisHeight)
    private let rule = constant(\.fractionRuleThickness)
    /// Half a pixel of the rendering, and a little antialiasing.
    private let pixel: CGFloat = 0.6

    // MARK: The bar

    /// A fraction whose parts have no ink, so its only ink is the bar.
    private func bar(_ attributes: String = "", display: Bool = true) throws -> CGRect? {
        let body = "<mfrac \(attributes)><mspace width=\"2em\" height=\"1ex\"/><mspace width=\"1em\" height=\"1ex\"/></mfrac>"
        return Rendering(try typeset(body, display: display)).bounds()
    }

    @Test("testTheBarLiesOnTheAxisAndSpansTheWiderPart") @MainActor func testTheBarLiesOnTheAxisAndSpansTheWiderPart() throws {
        for display in [false, true] {
            let fraction = try typeset("<mfrac><mspace width=\"2em\" height=\"1ex\"/><mspace width=\"1em\" height=\"1ex\"/></mfrac>", display: display)
            let bar = try #require(Rendering(fraction).bounds())
            #expect(abs(bar.midY - axis) <= 0.3, "display \(display)")
            #expect(abs(bar.height - rule) <= 0.5, "display \(display)")
            // In text style the parts are a script level down, so their em is smaller.
            #expect(abs(bar.width - (display ? 2 * em : 2 * constant(\.scriptPercentScaleDown) / 100)) <= pixel, "display \(display)")
            #expect(abs(bar.midX - (fraction.width / 2)) <= 0.3, "the bar is centered in the box")
            #expect(bar.minX > 0.5, "with a little room each side")
        }
    }

    @Test("testLineThickness") @MainActor func testLineThickness() throws {
        func thickness(_ value: String) throws -> CGFloat { try #require(try bar("linethickness=\"\(value)\""), Comment(rawValue: value)).height }
        let standard = try #require(try bar()).height
        #expect(abs(standard - rule) <= 0.4)
        #expect(try abs(thickness("medium") - standard) <= 0.01)
        #expect(try abs(thickness("thin") - (rule / 2)) <= 0.4)
        #expect(try abs(thickness("thick") - (rule * 2)) <= 0.4)
        #expect(try abs(thickness(" Thick ") - (rule * 2)) <= 0.4)
        #expect(try abs(thickness("3px") - 3) <= 0.4)
        #expect(try abs(thickness("0.25em") - 5) <= 0.4)
        #expect(try abs(thickness("300%") - (3 * rule)) <= 0.4, "a percentage of the default")
        #expect(try abs(thickness("3") - (3 * rule)) <= 0.4, "a bare number multiplies the default (MathML 3)")
        #expect(try abs(thickness("bogus") - standard) <= 0.01, "an invalid value is ignored")
        #expect(try abs(thickness("50em") - em) <= 0.5, "bounded by the font size")
        for value in ["thin", "thick", "5px"] {
            #expect(try abs(#require(try bar("linethickness=\"\(value)\"")).midY - axis) <= 0.3, "\(value) stays centered on the axis")
        }
        for none in ["0", "0px", "0em", "0%", "-2px"] { #expect(try bar("linethickness=\"\(none)\"") == nil, "linethickness=\(none) draws no bar") }
    }

    // MARK: The parts

    private func parts(_ numerator: String, _ denominator: String, attributes: String = "", display: Bool)
        throws -> (numerator: CGRect, denominator: CGRect, bar: CGRect?) {
        let found = try inks("<mfrac \(attributes)><mrow mathcolor=\"red\">\(numerator)</mrow><mrow mathcolor=\"blue\">\(denominator)</mrow></mfrac>",
                             display: display)
        return (try #require(found[.red]), try #require(found[.blue]), found[.black])
    }

    @Test("testPartsClearTheBarByTheFontsGaps") @MainActor func testPartsClearTheBarByTheFontsGaps() throws {
        // Deep numerators and tall denominators, the cases the minimum gaps exist for.
        let pairs = [("<mi>a</mi>", "<mi>b</mi>"), ("<mi>g</mi>", "<mi>f</mi>"), ("<mi>y</mi><mo>+</mo><mi>j</mi>", "<mi>d</mi><mi>h</mi>"),
                     ("<msub><mi>x</mi><mi>j</mi></msub>", "<msup><mi>b</mi><mi>f</mi></msup>"),
                     ("<mfrac><mi>p</mi><mi>q</mi></mfrac>", "<mfrac><mi>d</mi><mi>f</mi></mfrac>")]
        for display in [false, true] {
            let numeratorGap = display ? constant(\.fractionNumDisplayStyleGapMin) : constant(\.fractionNumeratorGapMin)
            let denominatorGap = display ? constant(\.fractionDenomDisplayStyleGapMin) : constant(\.fractionDenominatorGapMin)
            for (numerator, denominator) in pairs {
                let found = try parts(numerator, denominator, display: display)
                let label = "\(numerator) over \(denominator), display \(display)"
                #expect(found.numerator.minY >= axis + rule / 2 + numeratorGap - pixel, "numerator gap: \(label)")
                #expect(found.denominator.maxY <= axis - rule / 2 - denominatorGap + pixel, "denominator gap: \(label)")
            }
        }
    }

    @Test("testAPartThatWouldTouchTheBarIsMovedByExactlyTheGap") @MainActor func testAPartThatWouldTouchTheBarIsMovedByExactlyTheGap() throws {
        // A numerator 1em deep and a denominator 2em tall: the standard shifts are too small.
        let deep = "<mspace width=\"1em\" height=\"1ex\" depth=\"1em\" mathbackground=\"red\"/>"
        let high = "<mspace width=\"1em\" height=\"2em\" depth=\"1ex\" mathbackground=\"blue\"/>"
        for display in [false, true] {
            let found = try inks("<mfrac>\(deep)\(high)</mfrac>", display: display)
            let numerator = try #require(found[.red]), denominator = try #require(found[.blue])
            #expect(abs(numerator.minY - (axis + rule / 2 + (display ? constant(\.fractionNumDisplayStyleGapMin) : constant(\.fractionNumeratorGapMin)))) <= pixel, "display \(display)")
            #expect(abs(denominator.maxY - (axis - rule / 2 - (display ? constant(\.fractionDenomDisplayStyleGapMin) : constant(\.fractionDenominatorGapMin)))) <= pixel, "display \(display)")
        }
    }

    @Test("testShortPartsUseTheFontsStandardShifts") @MainActor func testShortPartsUseTheFontsStandardShifts() throws {
        // Digits have no depth, so the numerator's baseline is its ink's bottom.
        for display in [false, true] {
            let found = try parts("<mn>1</mn>", "<mn>1</mn>", display: display)
            let up = display ? constant(\.fractionNumeratorDisplayStyleShiftUp) : constant(\.fractionNumeratorShiftUp)
            let down = display ? constant(\.fractionDenominatorDisplayStyleShiftDown) : constant(\.fractionDenominatorShiftDown)
            #expect(abs(found.numerator.minY - up) <= 1, "display \(display)")
            #expect(abs(found.denominator.minY - (-down)) <= 1, "display \(display)")
        }
    }

    @Test("testPartsAreCenteredUnlessAligned") @MainActor func testPartsAreCenteredUnlessAligned() throws {
        let wide = "<mn>1000000</mn>", narrow = "<mn>1</mn>"
        for display in [false, true] {
            let centered = try parts(narrow, wide, display: display)
            #expect(abs(centered.numerator.midX - centered.denominator.midX) <= 1)
            #expect(try abs(#require(centered.bar).midX - centered.denominator.midX) <= 1)
            #expect(try #require(centered.bar).width >= centered.denominator.width - pixel, "the bar spans the wider part")
            let left = try parts(narrow, wide, attributes: "numalign=\"left\"", display: display)
            #expect(abs(left.numerator.minX - left.denominator.minX) <= 1)
            let right = try parts(narrow, wide, attributes: "numalign=\"right\"", display: display)
            #expect(abs(right.numerator.maxX - right.denominator.maxX) <= 1)
            let below = try parts(wide, narrow, attributes: "denomalign=\" Right \"", display: display)
            #expect(abs(below.denominator.maxX - below.numerator.maxX) <= 1)
            #expect(try abs(parts(wide, narrow, attributes: "denomalign=\"left\"", display: display).denominator.minX - below.numerator.minX) <= 1)
        }
    }

    @Test("testPartsShrinkInTextStyleOnly") @MainActor func testPartsShrinkInTextStyleOnly() throws {
        let digit = try #require(Rendering(try typeset("<mn>1</mn>")).bounds()).height
        let scale = constant(\.scriptPercentScaleDown, size: 1) / 100
        #expect(try abs(parts("<mn>1</mn>", "<mn>1</mn>", display: true).numerator.height - digit) <= pixel)
        #expect(try abs(parts("<mn>1</mn>", "<mn>1</mn>", display: false).numerator.height - (digit * scale)) <= 1)
        #expect(try abs(parts("<mn>1</mn>", "<mn>1</mn>", display: false).denominator.height - (digit * scale)) <= 1)
        // displaystyle on the fraction itself, either way.
        #expect(try abs(parts("<mn>1</mn>", "<mn>1</mn>", attributes: "displaystyle=\"true\"", display: false).numerator.height - digit) <= pixel)
        #expect(try abs(parts("<mn>1</mn>", "<mn>1</mn>", attributes: "displaystyle=\"false\"", display: true).numerator.height - (digit * scale)) <= 1)
        // A fraction inside a display fraction is in text style: its parts shrink.
        let nested = try parts("<mfrac><mn>1</mn><mn>1</mn></mfrac>", "<mn>1</mn>", display: true)
        #expect(nested.numerator.height < 2 * digit + 4 * rule + 8, "nested parts are a script level down")
        #expect(abs(nested.denominator.height - digit) <= pixel)
    }

    @Test("testNestedFractionsStopShrinkingAtTheMinimumSize") @MainActor func testNestedFractionsStopShrinkingAtTheMinimumSize() throws {
        // Script level 1 is 70%; levels 2 and 3 would be 55% and 39%, but stop at 60% of the size.
        func deepest(_ levels: Int) throws -> CGFloat {
            var body = "<mspace width=\"1em\" height=\"1ex\" mathbackground=\"red\"/>"
            for _ in 0..<levels { body = "<mfrac>\(body)<mn>1</mn></mfrac>" }
            return try #require(try inks(body)[.red]).width
        }
        #expect(try abs(deepest(1) - (0.7 * em)) <= pixel)
        #expect(try abs(deepest(2) - (0.6 * em)) <= pixel)
        #expect(try abs(deepest(3) - (0.6 * em)) <= pixel)
        #expect(try abs(deepest(6) - (0.6 * em)) <= pixel)
    }

    // MARK: Stacks and beveled fractions

    @Test("testAStackWithoutABarKeepsTheMinimumGap") @MainActor func testAStackWithoutABarKeepsTheMinimumGap() throws {
        for display in [false, true] {
            let minimum = display ? constant(\.stackDisplayStyleGapMin) : constant(\.stackGapMin)
            for (top, bottom) in [("<mi>n</mi>", "<mi>k</mi>"), ("<mi>g</mi>", "<mi>f</mi>"),
                                  ("<mfrac><mi>a</mi><mi>g</mi></mfrac>", "<mfrac><mi>f</mi><mi>b</mi></mfrac>")] {
                let found = try parts(top, bottom, attributes: "linethickness=\"0\"", display: display)
                #expect(found.bar == nil, "no bar")
                #expect(found.numerator.minY - found.denominator.maxY >= minimum - pixel, "\(top) atop \(bottom), display \(display)")
            }
            // Parts that would collide are moved apart equally, to exactly the minimum.
            let deep = "<mspace width=\"1em\" height=\"1ex\" depth=\"1em\" mathbackground=\"red\"/>"
            let high = "<mspace width=\"1em\" height=\"1em\" depth=\"1ex\" mathbackground=\"blue\"/>"
            let forced = try inks("<mfrac linethickness=\"0\">\(deep)\(high)</mfrac>", display: display)
            let upper = try #require(forced[.red]), lower = try #require(forced[.blue])
            #expect(abs((upper.minY - lower.maxY) - minimum) <= pixel, "display \(display)")
        }
        // A binomial coefficient: the stack between stretched parentheses.
        let binomial = try inks("<mo>(</mo><mfrac linethickness=\"0\"><mi mathcolor=\"red\">n</mi><mi mathcolor=\"blue\">k</mi></mfrac><mo>)</mo>", display: true)
        let fences = try #require(binomial[.black])
        #expect(try fences.maxY >= #require(binomial[.red]).maxY - em / 2)
        #expect(try fences.minY <= #require(binomial[.blue]).minY + em / 2)
    }

    @Test("testBeveledFractionsPutTheNumeratorUpAndLeftOfASlash") @MainActor func testBeveledFractionsPutTheNumeratorUpAndLeftOfASlash() throws {
        for display in [false, true] {
            for (numerator, denominator) in [("<mn>1</mn>", "<mn>2</mn>"), ("<mi>a</mi><mo>+</mo><mi>b</mi>", "<mi>c</mi>"),
                                             ("<mfrac><mi>a</mi><mi>b</mi></mfrac>", "<mfrac><mi>c</mi><mi>d</mi></mfrac>")] {
                let found = try parts(numerator, denominator, attributes: "bevelled=\"true\"", display: display)
                let slash = try #require(found.bar), label = "\(numerator) / \(denominator), display \(display)"
                #expect(found.numerator.maxX < found.denominator.minX + pixel, "numerator left of denominator: \(label)")
                #expect(found.numerator.midY > found.denominator.midY, "numerator raised: \(label)")
                #expect(slash.midX > found.numerator.midX, Comment(rawValue: label))
                #expect(slash.midX < found.denominator.midX, Comment(rawValue: label))
                #expect(slash.height > slash.width, "a slash, not a bar: \(label)")
                #expect(slash.maxY > found.denominator.maxY - pixel, Comment(rawValue: label))
                #expect(slash.minY < found.numerator.minY + pixel, Comment(rawValue: label))
            }
        }
        // bevelled="false" is an ordinary fraction.
        let plain = try typeset("<mfrac><mn>1</mn><mn>2</mn></mfrac>"), unbeveled = try typeset("<mfrac bevelled=\"false\"><mn>1</mn><mn>2</mn></mfrac>")
        #expect(plain.width == unbeveled.width); #expect(height(plain) == height(unbeveled))
    }

    @Test("testAFractionBoxCoversItsPartsAndBar") @MainActor func testAFractionBoxCoversItsPartsAndBar() throws {
        for attributes in ["", "linethickness=\"0\"", "linethickness=\"thick\"", "bevelled=\"true\"", "numalign=\"left\""] {
            for display in [false, true] {
                let box = try innerBox("<mfrac \(attributes)><mrow><mi>g</mi><mo>+</mo><mi>f</mi></mrow><mrow><mi>j</mi><mi>f</mi></mrow></mfrac>", display: display)
                let ink = try #require(box.inkBounds)
                #expect(ink.maxY <= box.ascent + 0.01, "\(attributes) display \(display)")
                #expect(ink.minY >= -box.descent - 0.01, "\(attributes) display \(display)")
                #expect(ink.maxX <= box.width + 0.15 * em, "\(attributes) display \(display)")
                #expect(ink.minX >= -0.15 * em, "\(attributes) display \(display)")
            }
        }
    }

    @Test("testFractionsNeedExactlyTwoChildren") @MainActor func testFractionsNeedExactlyTwoChildren() {
        for body in ["<mfrac/>", "<mfrac><mi>a</mi></mfrac>", "<mfrac><mi>a</mi><mi>b</mi><mi>c</mi></mfrac>"] {
            #expect(throws: MathLayoutError.invalidMarkup("mfrac"), Comment(rawValue: body)) { try typeset(body) }
        }
        for body in ["<mroot/>", "<mroot><mi>a</mi></mroot>", "<mroot><mi>a</mi><mi>b</mi><mi>c</mi></mroot>"] {
            #expect(throws: MathLayoutError.invalidMarkup("mroot"), Comment(rawValue: body)) { try typeset(body) }
        }
    }

    // MARK: Radicals

    private func radical(_ content: String, index: String? = nil, display: Bool, font: String? = nil)
        throws -> (sign: CGRect, radicand: CGRect, index: CGRect?, layout: MathLayout) {
        let radicand = "<mrow mathcolor=\"red\">\(content)</mrow>"
        let body = index.map { "<mroot>\(radicand)<mrow mathcolor=\"blue\">\($0)</mrow></mroot>" } ?? "<msqrt>\(radicand)</msqrt>"
        let layout = try typeset(body, display: display, font: font)
        let rendering = Rendering(layout)
        return (try #require(rendering.bounds(.black)), try #require(rendering.bounds(.red)), rendering.bounds(.blue), layout)
    }

    private let radicands = ["<mi>x</mi>", "<mi>a</mi><mo>+</mo><mi>b</mi>", "<mi>f</mi><mi>g</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>",
                             "<msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi>",
                             "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>",
                             "<mtable><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd></mtr></mtable>"]

    @Test("testTheSignAndOverbarCoverTheRadicand") @MainActor func testTheSignAndOverbarCoverTheRadicand() throws {
        for display in [false, true] {
            let gap = display ? constant(\.radicalDisplayStyleVerticalGap) : constant(\.radicalVerticalGap)
            let thickness = constant(\.radicalRuleThickness)
            for content in radicands {
                let found = try radical(content, display: display), label = "√(\(content)), display \(display)"
                #expect(found.sign.maxY >= found.radicand.maxY + gap + thickness - pixel, "the bar clears the radicand: \(label)")
                #expect(found.sign.minY <= found.radicand.minY + pixel, "the sign reaches the radicand's depth: \(label)")
                #expect(found.sign.maxX >= found.radicand.maxX - 0.15 * em, "the bar reaches the radicand's end: \(label)")
                #expect(found.sign.minX < found.radicand.minX - 0.3 * em, "the sign is left of the radicand: \(label)")
                #expect(abs(found.layout.ascent - (found.sign.maxY + constant(\.radicalExtraAscender))) <= pixel, "extra ascender: \(label)")
                #expect(abs(found.sign.maxX - found.layout.width) <= 0.15 * em, "the bar ends the box: \(label)")
            }
        }
    }

    @Test("testTheRadicalGrowsWithItsRadicand") @MainActor func testTheRadicalGrowsWithItsRadicand() throws {
        var last: CGFloat = 0
        for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", radicands[5], "<mspace width=\"1em\" height=\"4em\" depth=\"3em\" mathbackground=\"red\"/>",
                        "<mspace width=\"1em\" height=\"9em\" depth=\"8em\" mathbackground=\"red\"/>"] {
            let found = try radical(content, display: true)
            #expect(found.sign.height > last, Comment(rawValue: content))
            #expect(found.sign.height >= found.radicand.height, Comment(rawValue: content))
            #expect(found.sign.height < found.radicand.height + 1.2 * em, "no taller than it needs to be: \(content)")
            last = found.sign.height
        }
        let outer = try typeset("<msqrt><msqrt><msqrt><mi>x</mi></msqrt></msqrt></msqrt>"), inner = try typeset("<msqrt><mi>x</mi></msqrt>")
        #expect(outer.ascent > inner.ascent + 2)
        #expect(outer.width > inner.width + em)
    }

    @Test("testSquareRootInfersARow") @MainActor func testSquareRootInfersARow() throws {
        let inferred = try innerBox("<msqrt><mi>a</mi><mo>+</mo><mi>b</mi></msqrt>")
        let explicit = try innerBox("<msqrt><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></msqrt>")
        #expect(abs(inferred.width - explicit.width) <= 0.001)
        #expect(abs(inferred.ascent - explicit.ascent) <= 0.001)
        #expect(abs(inferred.descent - explicit.descent) <= 0.001)
        // An empty square root is a sign and nothing else.
        let empty = try typeset("<msqrt/>")
        #expect(empty.width > 0.3 * em); #expect(empty.ascent > 0)
        // menclose's radical notation is the same drawing.
        let enclosed = try typeset("<menclose notation=\"radical\"><mi>x</mi></menclose>"), root = try typeset("<msqrt><mi>x</mi></msqrt>")
        #expect(abs(enclosed.width - root.width) <= 0.001); #expect(abs(enclosed.ascent - root.ascent) <= 0.001)
    }

    /// MathML Core's `math-shift: compact`, TeX's cramped style: a superscript sits lower under
    /// a radical, in a denominator, in a subscript and under an accent, and nowhere else.
    @Test("testCrampedContextsLowerSuperscripts") @MainActor func testCrampedContextsLowerSuperscripts() throws {
        let power = "<msup><mi mathcolor=\"blue\">x</mi><mn mathcolor=\"red\">2</mn></msup>"
        func raise(_ body: String, size: CGFloat = em) throws -> CGFloat {
            let found = try inks(body, size: size, display: true)
            return try #require(found[.red], Comment(rawValue: body)).minY - (try #require(found[.blue], Comment(rawValue: body))).minY
        }
        let delta = constant(\.superscriptShiftUp) - constant(\.superscriptShiftUpCramped)
        #expect(delta > 0.75, "the font distinguishes the two shifts")
        let open = try raise(power)
        for cramped in ["<msqrt>\(power)</msqrt>", "<mroot>\(power)<mn>3</mn></mroot>", "<mfrac><mn>1</mn>\(power)</mfrac>",
                        "<mover accent=\"true\">\(power)<mo>¯</mo></mover>", "<msqrt><mrow><mstyle>\(power)</mstyle></mrow></msqrt>"] {
            #expect(abs((open - (try raise(cramped))) - delta) <= 0.5, Comment(rawValue: cramped))
        }
        for normal in ["<mrow>\(power)</mrow>", "<mfrac>\(power)<mn>1</mn></mfrac>", "<mover>\(power)<mi>a</mi></mover>",
                       "<munder>\(power)<mi>a</mi></munder>", "<mo>(</mo>\(power)<mo>)</mo>"] {
            #expect(try abs(raise(normal) - open) <= 0.3, Comment(rawValue: normal))
        }
        // A subscript is cramped and a superscript is not, both at script size. A base of some height
        // keeps its superscript from sinking, and a font's `x` for scripts can be as tall as that.
        // Drawn large, as the difference is little more than the pixels it is measured in.
        let large = 4 * em, script = large * constant(\.scriptPercentScaleDown, size: 1) / 100
        let ascent = try typeset("<mstyle scriptlevel=\"1\"><mi>x</mi></mstyle>", size: large).ascent
        let least = ascent - constant(\.superscriptBaselineDropMax, size: script)
        let expected = max(constant(\.superscriptShiftUp, size: script), least) - max(constant(\.superscriptShiftUpCramped, size: script), least)
        let inSuperscript = try raise("<msup><mi>y</mi>\(power)</msup>", size: large), inSubscript = try raise("<msub><mi>y</mi>\(power)</msub>", size: large)
        #expect(abs((inSuperscript - inSubscript) - expected) <= 0.5, "ascent \(ascent), least \(least), expected \(expected)")
        #expect(expected > 2, "the font distinguishes the two shifts at script size")
        // And exactly, by the boxes: a radicand is cramped, and its sign clears it by the same gap.
        func top(_ body: String) throws -> CGFloat { try innerBox(body).ascent }
        let tall = "<mspace height=\"5em\"/>", plain = "<msup><mi>x</mi><mspace height=\"5em\"/></msup>"
        let gap = try top("<msqrt>\(tall)</msqrt>") - 5 * em
        #expect(try abs((top(plain) - (top("<msqrt>\(plain)</msqrt>") - gap)) - delta) <= 0.01)
    }

    // MARK: Indexed roots

    @Test("testTheIndexSitsInTheCrookOfTheSign") @MainActor func testTheIndexSitsInTheCrookOfTheSign() throws {
        let digit = try #require(Rendering(try typeset("<mn>3</mn>")).bounds()).height
        for display in [false, true] {
            for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", radicands[5]] {
                let found = try radical(content, index: "<mn>3</mn>", display: display), label = "∛(\(content)), display \(display)"
                let index = try #require(found.index)
                #expect(index.maxX < found.radicand.minX, "index left of the radicand: \(label)")
                #expect(index.minX >= -pixel, Comment(rawValue: label))
                // It is over the tail, which ends below where RadicalDegreeBottomRaisePercent puts the index
                // on a tall sign.
                let raise = FontConstants.named(nil).radicalDegreeBottomRaisePercent / 100
                #expect(index.minY > found.sign.minY + 0.3 * found.sign.height, "index height: \(label)")
                #expect(index.minY < found.sign.minY + raise * found.sign.height + 1.5, "index height: \(label)")
                // Two script levels down, which is the minimum size here.
                #expect(abs(index.height - (0.6 * digit)) <= 1, "index size: \(label)")
                #expect(index.maxY <= found.layout.ascent + pixel, Comment(rawValue: label))
            }
        }
    }

    @Test("testIndexedRootsMatchSquareRootsApartFromTheIndex") @MainActor func testIndexedRootsMatchSquareRootsApartFromTheIndex() throws {
        for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>"] {
            let square = try radical(content, display: true), cube = try radical(content, index: "<mn>3</mn>", display: true)
            #expect(abs(cube.sign.height - square.sign.height) <= pixel, Comment(rawValue: content))
            #expect(abs(cube.radicand.minY - square.radicand.minY) <= 0.01, Comment(rawValue: content))
            #expect(cube.layout.width >= square.layout.width - 0.01, Comment(rawValue: content))
            let wide = try radical(content, index: "<mi>n</mi><mo>+</mo><mn>1</mn>", display: true)
            #expect(wide.layout.width > cube.layout.width + 0.5 * em, "a wide index pushes the sign right")
            #expect(try #require(wide.index).maxX < wide.radicand.minX)
        }
        // A tall index raises the box to cover it.
        let tall = try innerBox("<mroot><mi>x</mi><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac></mroot>")
        let ink = try #require(tall.inkBounds)
        #expect(ink.maxY <= tall.ascent + 0.01)
        #expect(ink.minY >= -tall.descent - 0.01)
    }

    /// CoreText's outline of the sign puts the index in the gap over the tail, and joins the sign to its bar.
    @Test @MainActor func aShortIndexAddsNoWidthAndClearsTheTail() throws {
        for content in ["<mi>x</mi>", radicands[5]] {
            let square = try radical(content, display: true), cube = try radical(content, index: "<mn>3</mn>", display: true)
            let index = try #require(cube.index)
            #expect(abs(cube.layout.width - square.layout.width) <= 0.01, Comment(rawValue: content))
            #expect(index.minX > cube.sign.minX + 0.1 * em, "over the gap: \(content)")
        }
    }

    @Test @MainActor func aSignAndItsBarAreOnePath() throws {
        for body in ["<msqrt><mi>x</mi></msqrt>", "<mroot><mi>x</mi><mn>3</mn></mroot>", "<msqrt><mspace width=\"1em\" height=\"9em\" depth=\"8em\"/></msqrt>"] {
            var paths = 0, bars = 0
            func count(_ items: [MathItem]) {
                for item in items {
                    switch item {
                    case .path(_, _, _, let fill): paths += fill ? 1 : 0
                    case .rect: bars += 1
                    default: break
                    }
                }
            }
            count(try innerBox(body).items)
            #expect(paths == 1 && bars == 0, "\(paths) paths and \(bars) bars: \(body)")
        }
    }

    @Test("testRadicalsAreDrawnWithoutAMathFont") @MainActor func testRadicalsAreDrawnWithoutAMathFont() throws {
        // Helvetica has no MATH table: fallback constants and a drawn sign.
        for content in ["<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", radicands[5]] {
            for index in [nil, "<mn>3</mn>"] {
                let found = try radical(content, index: index, display: true, font: "Helvetica"), label = "\(content) index \(index ?? "none")"
                #expect(found.sign.maxY >= found.radicand.maxY + pixel, Comment(rawValue: label))
                #expect(found.sign.minY <= found.radicand.minY + 1, Comment(rawValue: label))
                #expect(found.sign.maxX >= found.radicand.maxX - 0.15 * em, Comment(rawValue: label))
                #expect(found.sign.minX < found.radicand.minX, Comment(rawValue: label))
                if let index = found.index { #expect(index.maxX < found.radicand.minX, Comment(rawValue: label)) }
                assertBoxCoversInk(found.layout, label)
            }
        }
    }
}
