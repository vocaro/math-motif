import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// Scripts and limits (MathML 3, 3.4; MathML Core 3.4): `msub`, `msup`, `msubsup`,
/// `mmultiscripts`, `munder`, `mover` and `munderover`, measured from their ink.
@Suite(.timeLimit(.minutes(10))) struct ScriptAndLimitTests {
    private let horizontalArrows = "←→↔↚↛↮↜↝↞↠↢↣↤↦↩↪↫↬↭↼↽⇀⇁⇄⇆⇇⇉⇋⇌⇍⇎⇏⇐⇒⇔⇚⇛⟵⟶⟷⟸⟹⟺⟻⟼⟽⟾"

    private let pixel: CGFloat = 0.6
    private let scriptScale = constant(\.scriptPercentScaleDown, size: 1) / 100

    private func assertSameBox(_ a: String, _ b: String, display: Bool = false, _ message: String = "",
                               sourceLocation: SourceLocation = #_sourceLocation) throws {
        let first = try innerBox(a, display: display), second = try innerBox(b, display: display)
        let label = message.isEmpty ? "\(a) vs \(b)" : message
        #expect(abs(first.width - second.width) <= 0.01, "width: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.ascent - second.ascent) <= 0.01, "ascent: \(label)", sourceLocation: sourceLocation)
        #expect(abs(first.descent - second.descent) <= 0.01, "descent: \(label)", sourceLocation: sourceLocation)
    }

    // MARK: Sub- and superscripts

    @Test("testScriptsAreAScriptLevelSmaller") @MainActor func testScriptsAreAScriptLevelSmaller() throws {
        let digit = try #require(Rendering(try typeset("<mn>2</mn>")).bounds())
        for body in ["<msup><mi>x</mi><mn mathcolor=\"red\">2</mn></msup>", "<msub><mi>x</mi><mn mathcolor=\"red\">2</mn></msub>",
                     "<msubsup><mi>x</mi><mn mathcolor=\"red\">2</mn><mi>n</mi></msubsup>", "<msubsup><mi>x</mi><mi>n</mi><mn mathcolor=\"red\">2</mn></msubsup>",
                     "<mmultiscripts><mi>x</mi><mprescripts/><mn mathcolor=\"red\">2</mn><none/></mmultiscripts>"] {
            let script = try #require(try inks(body)[.red], Comment(rawValue: body))
            #expect(abs((script.height / digit.height) - scriptScale) <= 0.08, Comment(rawValue: body))
        }
        // A script's own em shrinks with it.
        let space = try #require(try inks("<msup><mi>x</mi><mspace width=\"1em\" height=\"1ex\" mathbackground=\"red\"/></msup>")[.red])
        #expect(abs(space.width - (scriptScale * em)) <= pixel)
    }

    @Test("testScriptLevelsStopShrinkingAtTheMinimumSize") @MainActor func testScriptLevelsStopShrinkingAtTheMinimumSize() throws {
        // x^(y^(z^w)): 70%, then the 60% floor rather than 55% and 39%.
        func width(_ levels: Int) throws -> CGFloat {
            var script = "<mspace width=\"1em\" height=\"1ex\" mathbackground=\"red\"/>"
            for _ in 0..<levels { script = "<msup><mi>x</mi>\(script)</msup>" }
            return try #require(try inks(script)[.red]).width
        }
        #expect(try abs(width(1) - (0.7 * em)) <= pixel)
        #expect(try abs(width(2) - (0.6 * em)) <= pixel)
        #expect(try abs(width(3) - (0.6 * em)) <= pixel)
        // Small text does not shrink below 8 points; text already smaller does not shrink at all.
        func scriptEm(size: CGFloat) throws -> CGFloat {
            try innerBox("<msup><mi>x</mi><msup><mi>x</mi><mspace width=\"1em\"/></msup></msup>", size: size).width
                - (try innerBox("<msup><mi>x</mi><msup><mi>x</mi><mspace width=\"0em\"/></msup></msup>", size: size).width)
        }
        #expect(try abs(scriptEm(size: 10) - 8) <= 0.01)
        #expect(try abs(scriptEm(size: 6) - 6) <= 0.01)
    }

    @Test("testScriptSizeAttributes") @MainActor func testScriptSizeAttributes() throws {
        func scriptEm(_ attributes: String, levels: Int = 1) throws -> CGFloat {
            var script = "<mspace width=\"1em\" height=\"1ex\" mathbackground=\"red\"/>"
            for _ in 0..<levels { script = "<msup><mi>x</mi>\(script)</msup>" }
            return try #require(try inks("<mstyle \(attributes)>\(script)</mstyle>")[.red]).width
        }
        #expect(try abs(scriptEm("scriptminsize=\"18px\"") - 18) <= pixel, "the minimum stops the shrink")
        #expect(try abs(scriptEm("scriptminsize=\"1px\"", levels: 2) - (constant(\.scriptScriptPercentScaleDown) / 100)) <= pixel, "without the floor, level 2 uses the font's ScriptScriptPercentScaleDown")
        #expect(try abs(scriptEm("scriptsizemultiplier=\"0.5\" scriptminsize=\"1px\"") - (0.5 * em)) <= pixel)
        #expect(try abs(scriptEm("scriptsizemultiplier=\"0.5\" scriptminsize=\"1px\"", levels: 2) - (0.25 * em)) <= pixel)
        #expect(try abs(scriptEm("scriptsizemultiplier=\"0.9\"") - (0.9 * em)) <= pixel)
        for ignored in ["scriptsizemultiplier=\"0\"", "scriptsizemultiplier=\"-1\"", "scriptsizemultiplier=\"bogus\"", "scriptminsize=\"bogus\""] {
            #expect(try abs(scriptEm(ignored) - (0.7 * em)) <= pixel, Comment(rawValue: ignored))
        }
        // scriptlevel, absolute and relative.
        #expect(try abs(innerBox("<mstyle scriptlevel=\"1\"><mspace width=\"1em\"/></mstyle>").width - (0.7 * em)) <= 0.01)
        #expect(try abs(innerBox("<mstyle scriptlevel=\"+1\"><mstyle scriptlevel=\"+1\"><mspace width=\"1em\"/></mstyle></mstyle>").width - (0.6 * em)) <= 0.01)
        #expect(try abs(innerBox("<mstyle scriptlevel=\"2\"><mstyle scriptlevel=\"-2\"><mspace width=\"1em\"/></mstyle></mstyle>").width - em) <= 0.01, "back to level 0 is back to the full size, not the clamped size scaled up")
        #expect(try abs((innerBox("<msup><mi>x</mi><mstyle scriptlevel=\"0\"><mspace width=\"1em\"/></mstyle></msup>").width
                       - (try innerBox("<msup><mi>x</mi><mspace width=\"0em\"/></msup>").width)) - em) <= 0.01, "scriptlevel=0 in a script is full size")
        #expect(try abs(innerBox("<mstyle scriptlevel=\"bogus\"><mspace width=\"1em\"/></mstyle>").width - em) <= 0.01)
        #expect(try abs(innerBox("<mstyle scriptlevel=\"-1\"><mspace width=\"1em\"/></mstyle>").width - (em / 0.71)) <= 0.01, "a negative level enlarges, as MathML's math-depth does")
    }

    @Test("testScriptsSitAtTheFontsShifts") @MainActor func testScriptsSitAtTheFontsShifts() throws {
        // A digit's ink starts at its baseline, so its bottom shows the shift.
        let base = try innerBox("<mi>x</mi>")
        let superShift = max(constant(\.superscriptShiftUp), base.ascent - constant(\.superscriptBaselineDropMax), constant(\.superscriptBottomMin))
        let power = try #require(try inks("<msup><mi>x</mi><mn mathcolor=\"red\">1</mn></msup>")[.red])
        #expect(abs(power.minY - superShift) <= 0.75)
        let digit = try innerBox("<mstyle scriptlevel=\"1\"><mn>1</mn></mstyle>")
        let subShift = max(constant(\.subscriptShiftDown), base.descent + constant(\.subscriptBaselineDropMin), digit.ascent - constant(\.subscriptTopMax))
        let index = try #require(try inks("<msub><mi>x</mi><mn mathcolor=\"red\">1</mn></msub>")[.red])
        #expect(abs(index.minY - (-subShift)) <= 0.75)
        // The limits the font sets on any script.
        for script in ["<mn>1</mn>", "<mi>g</mi>", "<mi>f</mi>", "<mi>j</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>", "<mo>′</mo>"] {
            let raised = try #require(try inks("<msup><mi>x</mi><mrow mathcolor=\"red\">\(script)</mrow></msup>")[.red], Comment(rawValue: script))
            #expect(raised.minY >= constant(\.superscriptBottomMin) - pixel, "superscript \(script) keeps SuperscriptBottomMin")
            let lowered = try #require(try inks("<msub><mi>x</mi><mrow mathcolor=\"red\">\(script)</mrow></msub>")[.red], Comment(rawValue: script))
            #expect(lowered.maxY <= constant(\.subscriptTopMax) + pixel, "subscript \(script) keeps SubscriptTopMax")
        }
    }

    @Test("testScriptsFollowATallOrDeepBase") @MainActor func testScriptsFollowATallOrDeepBase() throws {
        let tall = "<mspace width=\"1em\" height=\"3em\" depth=\"2em\"/>"
        let power = try #require(try inks("<msup>\(tall)<mn mathcolor=\"red\">1</mn></msup>")[.red])
        #expect(abs(power.minY - (3 * em - constant(\.superscriptBaselineDropMax))) <= 0.75)
        let index = try #require(try inks("<msub>\(tall)<mn mathcolor=\"red\">1</mn></msub>")[.red])
        #expect(abs(index.minY - (-(2 * em + constant(\.subscriptBaselineDropMin)))) <= 0.75)
        // On a stretched fence: (…)² puts the 2 at the top of the parenthesis.
        let found = try inks("<msup><mrow><mo>(</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac><mo>)</mo></mrow><mn mathcolor=\"red\">2</mn></msup>",
                             display: true)
        let fences = try #require(found[.black]), two = try #require(found[.red])
        #expect(two.minY > fences.maxY - constant(\.superscriptBaselineDropMax) - 0.4 * em)
        #expect(two.minX > fences.maxX - 2)
    }

    @Test("testSubAndSuperscriptKeepTheMinimumGap") @MainActor func testSubAndSuperscriptKeepTheMinimumGap() throws {
        let minimum = constant(\.subSuperscriptGapMin)
        for (sub, sup) in [("<mn>1</mn>", "<mn>2</mn>"), ("<mi>f</mi>", "<mi>g</mi>"), ("<mi>b</mi>", "<mi>j</mi>"),
                           ("<mfrac><mi>a</mi><mi>b</mi></mfrac>", "<mfrac><mi>c</mi><mi>d</mi></mfrac>")] {
            for element in ["msubsup", "mmultiscripts"] {
                let found = try inks("<\(element)><mi>x</mi><mrow mathcolor=\"blue\">\(sub)</mrow><mrow mathcolor=\"red\">\(sup)</mrow></\(element)>")
                let lower = try #require(found[.blue]), upper = try #require(found[.red])
                #expect(upper.minY - lower.maxY >= minimum - pixel, "\(element): \(sub) and \(sup)")
            }
        }
        // Scripts that would collide end exactly the minimum apart.
        let high = "<mspace width=\"1em\" height=\"2em\" mathbackground=\"blue\"/>", deep = "<mspace width=\"1em\" depth=\"2em\" height=\"1ex\" mathbackground=\"red\"/>"
        let forced = try inks("<msubsup><mi>x</mi>\(high)\(deep)</msubsup>")
        #expect(try abs((#require(forced[.red]).minY - (try #require(forced[.blue])).maxY) - minimum) <= pixel)
        // With both scripts neither sits higher or lower than it would alone.
        let both = try inks("<msubsup><mi>x</mi><mn mathcolor=\"blue\">1</mn><mn mathcolor=\"red\">2</mn></msubsup>")
        let power = try #require(try inks("<msup><mi>x</mi><mn mathcolor=\"red\">2</mn></msup>")[.red])
        let index = try #require(try inks("<msub><mi>x</mi><mn mathcolor=\"blue\">1</mn></msub>")[.blue])
        #expect(try #require(both[.red]).minY >= power.minY - 0.01)
        #expect(try #require(both[.blue]).minY <= index.minY + 0.01)
    }

    @Test("testScriptsFollowTheBaseWithItsItalicCorrection") @MainActor func testScriptsFollowTheBaseWithItsItalicCorrection() throws {
        // Compound scripts have zero corner kerning, isolating italic correction here.
        // An upright base: both scripts start where it ends.
        let upright = try inks("<msubsup><mi mathvariant=\"normal\">H</mi><mn mathcolor=\"blue\">11</mn><mn mathcolor=\"red\">11</mn></msubsup>")
        #expect(try abs(#require(upright[.blue]).minX - #require(upright[.red]).minX) <= 0.3)
        #expect(try #require(upright[.blue]).minX > #require(upright[.black]).maxX - 0.3)
        // A slanted base: the subscript tucks in by the italic correction, the superscript does not.
        for base in ["<mi>f</mi>", "<mi>V</mi>", "<mi>T</mi>", "<mrow><mi>f</mi></mrow>"] {
            let found = try inks("<msubsup>\(base)<mn mathcolor=\"blue\">11</mn><mn mathcolor=\"red\">11</mn></msubsup>")
            let correction = try italicCorrection(mathML(base).children[0])
            #expect(correction > 0.2, Comment(rawValue: base))
            #expect(try abs((#require(found[.red]).minX - (try #require(found[.blue])).minX) - correction) <= 0.3, Comment(rawValue: base))
        }
        // An integral's limits as scripts lean with it.
        for display in [false, true] {
            let integral = try inks("<msubsup><mo>∫</mo><mn mathcolor=\"blue\">0</mn><mn mathcolor=\"red\">11</mn></msubsup>", display: display)
            #expect(try #require(integral[.red]).minX > #require(integral[.blue]).minX + 1, "display \(display)")
        }
    }

    @Test("testAScriptedBoxIsItsPartsPlusTheSpaceAfterAScript") @MainActor func testAScriptedBoxIsItsPartsPlusTheSpaceAfterAScript() throws {
        let x = try innerBox("<mi mathvariant=\"normal\">x</mi>").width
        let two = try innerBox("<mstyle scriptlevel=\"1\"><mn>22</mn></mstyle>").width, wide = try innerBox("<mstyle scriptlevel=\"1\"><mn>1000</mn></mstyle>").width
        let space = constant(\.spaceAfterScript)
        let base = "<mi mathvariant=\"normal\">x</mi>"
        #expect(try abs(innerBox("<msup>\(base)<mn>22</mn></msup>").width - (x + two + space)) <= 0.01)
        #expect(try abs(innerBox("<msub>\(base)<mn>22</mn></msub>").width - (x + two + space)) <= 0.01)
        #expect(try abs(innerBox("<msubsup>\(base)<mn>22</mn><mn>1000</mn></msubsup>").width - (x + wide + space)) <= 0.01, "the wider script")
        #expect(try abs(innerBox("<msubsup>\(base)<mn>1000</mn><mn>22</mn></msubsup>").width - (x + wide + space)) <= 0.01)
    }

    // MARK: Multiscripts

    @Test("testMultiscriptsAbbreviateTheOtherScriptElements") @MainActor func testMultiscriptsAbbreviateTheOtherScriptElements() throws {
        let base = "<mi>f</mi>", sub = "<mi>i</mi>", sup = "<mn>2</mn>"
        for display in [false, true] {
            try assertSameBox("<mmultiscripts>\(base)\(sub)\(sup)</mmultiscripts>", "<msubsup>\(base)\(sub)\(sup)</msubsup>", display: display)
            try assertSameBox("<mmultiscripts>\(base)\(sub)<none/></mmultiscripts>", "<msub>\(base)\(sub)</msub>", display: display)
            try assertSameBox("<mmultiscripts>\(base)<none/>\(sup)</mmultiscripts>", "<msup>\(base)\(sup)</msup>", display: display)
            try assertSameBox("<mmultiscripts>\(base)</mmultiscripts>", base, display: display, "a base alone")
            try assertSameBox("<mmultiscripts>\(base)<mprescripts/></mmultiscripts>", base, display: display)
        }
    }

    @Test("testPrescriptsGoBeforeTheBaseAndAlignRight") @MainActor func testPrescriptsGoBeforeTheBaseAndAlignRight() throws {
        // Carbon-14: a wide presuperscript over a narrow presubscript.
        let found = try inks("<mmultiscripts><mi mathvariant=\"normal\">C</mi><mprescripts/><mn mathcolor=\"blue\">6</mn><mn mathcolor=\"red\">14</mn></mmultiscripts>")
        let base = try #require(found[.black]), lower = try #require(found[.blue]), upper = try #require(found[.red])
        #expect(upper.maxX < base.minX + pixel)
        #expect(lower.maxX < base.minX + pixel)
        #expect(abs(lower.maxX - upper.maxX) <= 0.75, "prescripts are right-aligned, against the base")
        #expect(upper.minY > lower.maxY)
        #expect(upper.width > lower.width * 1.5)
        // The same scripts sit at the same heights before the base as after it.
        let after = try inks("<mmultiscripts><mi mathvariant=\"normal\">C</mi><mn mathcolor=\"blue\">6</mn><mn mathcolor=\"red\">14</mn></mmultiscripts>")
        #expect(try abs(#require(after[.blue]).minY - lower.minY) <= 0.3)
        #expect(try abs(#require(after[.red]).minY - upper.minY) <= 0.3)
        #expect(try #require(after[.blue]).minX > #require(after[.black]).maxX - pixel)
    }

    @Test("testTensorIndicesKeepTheirOrder") @MainActor func testTensorIndicesKeepTheirOrder() throws {
        // R with a lower i, then an upper j, then a lower k: each pair after the last.
        let found = try inks("<mmultiscripts><mi>R</mi><mi mathcolor=\"blue\">i</mi><none/><none/><mi mathcolor=\"red\">j</mi><mi mathcolor=\"lime\">k</mi><none/></mmultiscripts>")
        let first = try #require(found[.blue]), second = try #require(found[.red]), third = try #require(found[.green])
        #expect(second.minX >= first.maxX - pixel)
        #expect(third.minX >= second.maxX - pixel)
        #expect(second.midY > first.midY + 0.3 * em, "the upper index is above the lower ones")
        #expect(abs(third.minY - first.minY) <= 1.5, "both subscripts on one line")
        // Scripts on both sides at once.
        let both = try inks("<mmultiscripts><mi mathvariant=\"normal\">X</mi><mn mathcolor=\"red\">1</mn><mn mathcolor=\"red\">2</mn><mprescripts/><mn mathcolor=\"blue\">3</mn><mn mathcolor=\"blue\">4</mn></mmultiscripts>")
        #expect(try #require(both[.blue]).maxX < #require(both[.black]).minX + pixel)
        #expect(try #require(both[.red]).minX > #require(both[.black]).maxX - 3)
    }

    @Test("testScriptElementsNeedTheRightNumberOfChildren") @MainActor func testScriptElementsNeedTheRightNumberOfChildren() {
        let invalid: [(String, String)] = [
            ("<msub/>", "msub"), ("<msub><mi>x</mi></msub>", "msub"), ("<msub><mi>x</mi><mn>1</mn><mn>2</mn></msub>", "msub"),
            ("<msup><mi>x</mi></msup>", "msup"), ("<msup><mi>x</mi><mn>1</mn><mn>2</mn></msup>", "msup"),
            ("<msubsup><mi>x</mi><mn>1</mn></msubsup>", "msubsup"), ("<msubsup><mi>x</mi><mn>1</mn><mn>2</mn><mn>3</mn></msubsup>", "msubsup"),
            ("<mmultiscripts/>", "mmultiscripts"), ("<mmultiscripts><mi>x</mi><mn>1</mn></mmultiscripts>", "mmultiscripts"),
            ("<mmultiscripts><mi>x</mi><mn>1</mn><mn>2</mn><mprescripts/><mn>3</mn></mmultiscripts>", "mmultiscripts"),
            ("<munder><mi>x</mi></munder>", "munder"), ("<munder><mi>x</mi><mi>y</mi><mi>z</mi></munder>", "munder"),
            ("<mover/>", "mover"), ("<mover><mi>x</mi><mi>y</mi><mi>z</mi></mover>", "mover"),
            ("<munderover><mi>x</mi><mi>y</mi></munderover>", "munderover"), ("<munderover><mi>x</mi><mi>y</mi><mi>z</mi><mi>w</mi></munderover>", "munderover"),
        ]
        for (body, element) in invalid {
            #expect(throws: MathLayoutError.invalidMarkup(element), Comment(rawValue: body)) { try typeset(body) }
        }
    }

    // MARK: Limits

    private func limits(_ op: String, attributes: String = "", display: Bool) throws -> (op: CGRect, under: CGRect, over: CGRect) {
        let found = try inks("<munderover><mo \(attributes)>\(op)</mo><mrow mathcolor=\"blue\"><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi mathcolor=\"red\">n</mi></munderover>",
                             display: display)
        return (try #require(found[.black]), try #require(found[.blue]), try #require(found[.red]))
    }

    @Test("testLimitsStackOnLargeOperatorsInDisplayStyle") @MainActor func testLimitsStackOnLargeOperatorsInDisplayStyle() throws {
        for op in ["∑", "∏", "⋃", "⋂", "⨁"] {
            let found = try limits(op, display: true)
            #expect(found.over.minY >= found.op.maxY + constant(\.upperLimitGapMin) - pixel, "\(op) upper gap")
            #expect(found.under.maxY <= found.op.minY - constant(\.lowerLimitGapMin) + pixel, "\(op) lower gap")
            #expect(found.over.minY < found.op.maxY + em, "\(op): the limit stays near its operator")
            #expect(found.under.maxY > found.op.minY - em, Comment(rawValue: op))
            #expect(abs(found.over.midX - found.op.midX) <= 1.5, "\(op) upper limit centered")
            #expect(abs(found.under.midX - found.op.midX) <= 1.5, "\(op) lower limit centered")
        }
        // The limits are script-sized, and their operators keep no spacing.
        let n = try #require(Rendering(try typeset("<mi>n</mi>")).bounds())
        let found = try limits("∑", display: true)
        #expect(abs((found.over.height / n.height) - scriptScale) <= 0.08)
        let unspaced = try #require(try inks("<mstyle scriptlevel=\"1\"><mi>i</mi><mo lspace=\"0\" rspace=\"0\">=</mo><mn>1</mn></mstyle>")[.black])
        #expect(abs(found.under.width - unspaced.width) <= 2 * pixel)
    }

    @Test("testMovableLimitsBecomeScriptsInTextStyle") @MainActor func testMovableLimitsBecomeScriptsInTextStyle() throws {
        for op in ["∑", "∏", "⋃"] {
            let found = try limits(op, display: false)
            #expect(found.over.minX > found.op.maxX - 2, "\(op): the upper limit moves beside the operator")
            #expect(found.under.minX > found.op.maxX - 2, Comment(rawValue: op))
            #expect(found.over.minY > found.under.maxY, Comment(rawValue: op))
            // The same layout as msubsup.
            let limits = "<mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi>"
            try assertSameBox("<munderover><mo>\(op)</mo>\(limits)</munderover>", "<msubsup><mo>\(op)</mo>\(limits)</msubsup>")
            try assertSameBox("<munder><mo>\(op)</mo><mi>i</mi></munder>", "<msub><mo>\(op)</mo><mi>i</mi></msub>")
            try assertSameBox("<mover><mo>\(op)</mo><mi>n</mi></mover>", "<msup><mo>\(op)</mo><mi>n</mi></msup>")
        }
        // displaystyle decides, wherever it is set.
        let stacked = try innerBox("<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>", display: true)
        let beside = try innerBox("<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>")
        #expect(stacked.height > beside.height + 0.5 * em)
        #expect(try abs(innerBox("<mstyle displaystyle=\"true\"><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover></mstyle>").height - stacked.height) <= 0.01)
        #expect(try abs(innerBox("<mstyle displaystyle=\"false\"><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover></mstyle>", display: true).height - beside.height) <= 0.01)
        #expect(try abs(innerBox("<mfrac><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover><mn>2</mn></mfrac>", display: true).width - innerBox("<mfrac><msubsup><mo>∑</mo><mi>i</mi><mi>n</mi></msubsup><mn>2</mn></mfrac>", display: true).width) <= 0.01, "a display fraction's parts are in text style")
    }

    @Test("testMovableLimitsCanBeTurnedOffAndOn") @MainActor func testMovableLimitsCanBeTurnedOffAndOn() throws {
        let fixed = try limits("∑", attributes: "movablelimits=\"false\"", display: false)
        #expect(fixed.over.minY > fixed.op.maxY, "movablelimits=false keeps the limits above and below in text style")
        #expect(fixed.under.maxY < fixed.op.minY)
        #expect(abs(fixed.over.midX - fixed.op.midX) <= 1.5)
        // Integrals do not move their limits in either style.
        for display in [false, true] {
            let integral = try limits("∫", display: display)
            #expect(integral.over.minY > integral.op.maxY, "display \(display)")
            #expect(integral.under.maxY < integral.op.minY, "display \(display)")
            #expect(integral.over.midX >= integral.under.midX - 0.5, "an integral's limits lean with it")
        }
        let moved = try limits("∫", attributes: "movablelimits=\"true\"", display: false)
        #expect(moved.under.minX > moved.op.maxX - 4, "movablelimits=true moves an integral's limits too")
    }

    @Test("testNamedLimitOperators") @MainActor func testNamedLimitOperators() throws {
        for name in ["lim", "max", "min", "sup", "inf", "det", "gcd"] {
            let body = "<munder><mo>\(name)</mo><mrow mathcolor=\"blue\"><mi>x</mi><mo>→</mo><mn>0</mn></mrow></munder>"
            let below = try inks(body, display: true)
            let word = try #require(below[.black]), under = try #require(below[.blue])
            #expect(under.maxY < word.minY, "\(name): the limit goes underneath in display style")
            #expect(abs(under.midX - word.midX) <= 1.5, Comment(rawValue: name))
            let beside = try inks(body)
            #expect(try #require(beside[.blue]).minX > #require(beside[.black]).maxX - 2, "\(name): a subscript in text style")
        }
        // An identifier is not an operator: its underscript stays underneath.
        let identifier = try inks("<munder><mi>lim</mi><mi mathcolor=\"blue\">x</mi></munder>")
        #expect(try #require(identifier[.blue]).maxY < #require(identifier[.black]).minY)
    }

    // MARK: Under and over

    @Test("testUnderAndOverScriptsAreCenteredWithTheFontsGaps") @MainActor func testUnderAndOverScriptsAreCenteredWithTheFontsGaps() throws {
        for base in ["<mi>x</mi>", "<mi>A</mi><mi>B</mi><mi>C</mi>", "<mi>g</mi><mi>f</mi>"] {
            for display in [false, true] {
                let found = try inks("<munderover><mrow>\(base)</mrow><mi mathcolor=\"blue\">b</mi><mi mathcolor=\"red\">a</mi></munderover>", display: display)
                let middle = try #require(found[.black]), under = try #require(found[.blue]), over = try #require(found[.red])
                #expect(abs(over.minY - (middle.maxY + constant(\.overbarVerticalGap))) <= 0.75, "\(base) over gap")
                #expect(abs(under.maxY - (middle.minY - constant(\.underbarVerticalGap))) <= 0.75, "\(base) under gap")
                #expect(abs(over.midX - middle.midX) <= 0.15 * em, "\(base) over centered")
                #expect(abs(under.midX - middle.midX) <= 0.15 * em, "\(base) under centered")
            }
        }
        // munder and mover place their one script where munderover does.
        let both = try inks("<munderover><mi>x</mi><mi mathcolor=\"blue\">b</mi><mi mathcolor=\"red\">a</mi></munderover>")
        #expect(try abs(#require(try inks("<mover><mi>x</mi><mi mathcolor=\"red\">a</mi></mover>")[.red]).minY - #require(both[.red]).minY) <= 0.3)
        #expect(try abs(#require(try inks("<munder><mi>x</mi><mi mathcolor=\"blue\">b</mi></munder>")[.blue]).maxY - #require(both[.blue]).maxY) <= 0.3)
        // A script wider than its base widens the box, and the base stays centered under it.
        let wide = try inks("<mover><mi>x</mi><mtext mathcolor=\"red\">a wide label</mtext></mover>")
        #expect(try abs(#require(wide[.black]).midX - #require(wide[.red]).midX) <= 0.15 * em)
        #expect(try #require(wide[.black]).minX > em)
    }

    @Test("testUnderAndOverScriptsAreScriptSizedUnlessAccents") @MainActor func testUnderAndOverScriptsAreScriptSizedUnlessAccents() throws {
        let letter = try #require(Rendering(try typeset("<mi mathvariant=\"normal\">o</mi>")).bounds())
        let script = "<mi mathvariant=\"normal\" mathcolor=\"red\">o</mi>"
        #expect(try abs((#require(try inks("<mover><mi>x</mi>\(script)</mover>")[.red]).height / letter.height) - scriptScale) <= 0.08)
        #expect(try abs((#require(try inks("<munder><mi>x</mi>\(script)</munder>")[.red]).height / letter.height) - scriptScale) <= 0.08)
        #expect(try abs(#require(try inks("<mover accent=\"true\"><mi>x</mi>\(script)</mover>")[.red]).height - letter.height) <= pixel)
        #expect(try abs(#require(try inks("<munder accentunder=\"true\"><mi>x</mi>\(script)</munder>")[.red]).height - letter.height) <= pixel)
        #expect(try abs(#require(try inks("<munderover accent=\"true\"><mi>x</mi><mi>b</mi>\(script)</munderover>")[.red]).height - letter.height) <= pixel)
        #expect(try abs(#require(try inks("<munderover accentunder=\" TRUE \"><mi>x</mi>\(script)<mi>a</mi></munderover>")[.red]).height - letter.height) <= pixel)
    }

    // MARK: Accents

    @Test("testAccentsSitJustAboveTheirBase") @MainActor func testAccentsSitJustAboveTheirBase() throws {
        for accent in ["^", "~", "¯", "˙", "¨", "ˇ", "˘", "´", "`", "˚"] {
            for base in ["<mi mathvariant=\"normal\">x</mi>", "<mi mathvariant=\"normal\">A</mi>", "<mi mathvariant=\"normal\">b</mi>", "<mi>x</mi>", "<mi>f</mi>"] {
                let found = try inks("<mover>\(base)<mo mathcolor=\"red\">\(accent)</mo></mover>")
                let letter = try #require(found[.black]), mark = try #require(found[.red], "\(accent) over \(base)"), label = "\(accent) over \(base)"
                #expect(mark.minY >= letter.maxY - 0.75, "the accent clears its base: \(label)")
                #expect(mark.minY < letter.maxY + 0.3 * em, "and stays close to it: \(label)")
                #expect(mark.midX > letter.minX, "over the base: \(label)")
                #expect(mark.midX < letter.maxX + 0.1 * em, "over the base: \(label)")
            }
            // Over an upright symmetric letter the accent is centered.
            let centered = try inks("<mover><mi mathvariant=\"normal\">o</mi><mo mathcolor=\"red\">\(accent)</mo></mover>")
            #expect(try abs(#require(centered[.red]).midX - #require(centered[.black]).midX) <= 0.08 * em, "\(accent) over o")
        }
    }

    @Test("testTheAccentAttributeOverridesTheDictionary") @MainActor func testTheAccentAttributeOverridesTheDictionary() throws {
        // A dot is an accent by the dictionary. accent="false" makes it an ordinary, script-sized overscript.
        // It does not stretch, as a hat does to fit the letter whatever its size.
        let natural = try inks("<mover><mi>x</mi><mo mathcolor=\"red\">˙</mo></mover>")
        let explicit = try inks("<mover accent=\"true\"><mi>x</mi><mo mathcolor=\"red\">˙</mo></mover>")
        let script = try inks("<mover accent=\"false\"><mi>x</mi><mo mathcolor=\"red\">˙</mo></mover>")
        #expect(try #require(natural[.red]) == #require(explicit[.red]))
        #expect(try #require(script[.red]).height < #require(natural[.red]).height - 0.4, "a script-sized dot is smaller")
        // The operator's own accent attribute counts when the mover has none, and the mover's wins.
        let viaOperator = try inks("<mover><mi>x</mi><mo accent=\"false\" mathcolor=\"red\">˙</mo></mover>")
        #expect(try #require(viaOperator[.red]) == #require(script[.red]))
        let overridden = try inks("<mover accent=\"true\"><mi>x</mi><mo accent=\"false\" mathcolor=\"red\">˙</mo></mover>")
        #expect(try #require(overridden[.red]) == #require(natural[.red]))
        // An identifier made an accent keeps its size and sits on the base.
        let letter = try inks("<mover accent=\"true\"><mi>x</mi><mi mathcolor=\"red\">a</mi></mover>")
        let ordinary = try inks("<mover><mi>x</mi><mi mathcolor=\"red\">a</mi></mover>")
        #expect(try #require(letter[.red]).height > #require(ordinary[.red]).height * 1.2)
    }

    // MARK: Horizontal stretching

    private let wideBase = "<mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi></mrow>"

    @Test("testStretchyScriptsCoverAWideBase") @MainActor func testStretchyScriptsCoverAWideBase() throws {
        // Bars, arrows and braces have assemblies, so they span the whole base.
        for (element, script) in [("mover", "¯"), ("mover", "‾"), ("mover", "→"), ("mover", "←"), ("mover", "↔"), ("mover", "⏞"), ("mover", "⇒"),
                                  ("munder", "_"), ("munder", "⏟"), ("munder", "→"), ("munder", "‾")] {
            let found = try inks("<\(element)>\(wideBase)<mo mathcolor=\"red\">\(script)</mo></\(element)>")
            let base = try #require(found[.black]), stretched = try #require(found[.red], Comment(rawValue: script)), label = "\(script) in \(element)"
            #expect(stretched.width >= base.width * 0.92, Comment(rawValue: label))
            #expect(stretched.width <= base.width * 1.15 + 2, "not overstretched: \(label)")
            #expect(abs(stretched.midX - base.midX) <= 0.1 * em, Comment(rawValue: label))
            if element == "mover" { #expect(stretched.minY > base.maxY - pixel, Comment(rawValue: label)) } else { #expect(stretched.maxY < base.minY + pixel, Comment(rawValue: label)) }
        }
        // Hats and tildes have a few wider forms: wider than over one letter, as far as the font goes.
        for accent in ["^", "~", "ˇ"] {
            let narrow = try #require(try inks("<mover><mi>x</mi><mo mathcolor=\"red\">\(accent)</mo></mover>")[.red])
            let wide = try #require(try inks("<mover><mrow><mi>x</mi><mi>y</mi><mi>z</mi></mrow><mo mathcolor=\"red\">\(accent)</mo></mover>")[.red])
            #expect(wide.width > narrow.width * 1.5, Comment(rawValue: accent))
        }
        // stretchy="false" keeps the natural glyph.
        let fixed = try #require(try inks("<mover>\(wideBase)<mo stretchy=\"false\" mathcolor=\"red\">→</mo></mover>")[.red])
        #expect(fixed.width < 1.5 * em)
    }

    @Test("testAStretchyBaseCoversItsScripts") @MainActor func testAStretchyBaseCoversItsScripts() throws {
        for arrow in ["→", "←", "↔", "⇒", "⟶", "↦"] {
            for body in ["<mover><mo>\(arrow)</mo><mtext mathcolor=\"red\">a long label</mtext></mover>",
                         "<munder><mo>\(arrow)</mo><mtext mathcolor=\"red\">a long label</mtext></munder>",
                         "<munderover><mo>\(arrow)</mo><mtext mathcolor=\"red\">a long label</mtext><mi mathcolor=\"red\">k</mi></munderover>"] {
                let found = try inks(body)
                let stretched = try #require(found[.black]), label = try #require(found[.red])
                #expect(stretched.width >= label.width * 0.95, Comment(rawValue: body))
                #expect(abs(stretched.midX - label.midX) <= 0.15 * em, Comment(rawValue: body))
            }
        }
        // In a row, the arrow keeps its relation spacing around the whole stack.
        let a = try innerBox("<mi>A</mi>").width, b = try innerBox("<mi>B</mi>").width
        let stack = "<mover><mo>→</mo><mtext>f</mtext></mover>"
        #expect(try abs((innerBox("<mi>A</mi>\(stack)<mi>B</mi>").width - a - b - (try innerBox(stack).width)) - (10 * em / 18)) <= 0.05)
    }

    /// Scripts on a base that stretches horizontally take the MATH table's StretchStack constants
    /// (MathML Core 3.4.2.3 to 3.4.2.5), read as OpenType defines them and as
    /// https://github.com/w3c/mathml-core/issues/121 settled: a script's baseline is the standard
    /// shift from the base's baseline, and further off when the minimum gap from the arrow's ink
    /// needs it. `stretchStackGapAboveMin` is the gap above the arrow and `GapBelowMin` below it.
    @Test("testScriptsOnAStretchyBaseUseTheStretchStackConstants") @MainActor func testScriptsOnAStretchyBaseUseTheStretchStackConstants() throws {
        // A script of known extents: a bar `height` above its baseline and `depth` below it.
        func bar(_ height: CGFloat, _ depth: CGFloat, _ color: String = "red") -> String {
            "<mspace width=\"40px\" height=\"\(height)px\" depth=\"\(depth)px\" mathbackground=\"\(color)\"/>"
        }
        let shiftUp = constant(\.stretchStackTopShiftUp), shiftDown = constant(\.stretchStackBottomShiftDown)
        let gapAbove = constant(\.stretchStackGapAboveMin), gapBelow = constant(\.stretchStackGapBelowMin)
        // Arrows the font assembles, whose boxes end at their ink.
        for arrow in ["→", "←", "⇒", "↔", "⟵", "⟶", "⟷"] {
            // A shallow script keeps the standard shift where the font's is large, as STIX Two
            // Math's are; a deep overscript or a tall underscript is pushed off by the gap.
            for (height, depth) in [(5, 0), (0, 5), (4, 30), (30, 4)] as [(CGFloat, CGFloat)] {
                let label = "\(arrow) with a script \(height) high and \(depth) deep"
                let over = try inks("<mover><mo>\(arrow)</mo>\(bar(height, depth))</mover>")
                let overShaft = try #require(over[.black], Comment(rawValue: label)), above = try #require(over[.red], Comment(rawValue: label))
                #expect(abs((above.minY + depth) - max(shiftUp, overShaft.maxY + gapAbove + depth)) <= pixel, "over \(label)")
                let under = try inks("<munder><mo>\(arrow)</mo>\(bar(height, depth))</munder>")
                let underShaft = try #require(under[.black], Comment(rawValue: label)), below = try #require(under[.red], Comment(rawValue: label))
                #expect(abs((height - below.maxY) - max(shiftDown, gapBelow + height - underShaft.minY)) <= pixel, "under \(label)")
                // munderover places each script where munder and mover do, and its box covers them.
                let stack = "<munderover><mo>\(arrow)</mo>\(bar(height, depth, "blue"))\(bar(height, depth))</munderover>"
                let both = try inks(stack)
                #expect(try abs(#require(both[.red], Comment(rawValue: label)).minY - above.minY) <= 0.3, "munderover, over \(label)")
                #expect(try abs(#require(both[.blue], Comment(rawValue: label)).maxY - below.maxY) <= 0.3, "munderover, under \(label)")
                let box = try innerBox(stack), ink = try #require(box.inkBounds, Comment(rawValue: label))
                #expect(ink.maxY <= box.ascent + 0.01, Comment(rawValue: label)); #expect(ink.minY >= -box.descent - 0.01, Comment(rawValue: label))
            }
        }
        // The same from the boxes' own metrics, exactly. A font with no MATH table has the built-in
        // constants, whose two gaps differ, so neither can stand in for the other.
        let builtIn = FontConstants.named("Helvetica")
        #expect(builtIn.stretchStackGapAboveMin != builtIn.stretchStackGapBelowMin)
        // ⇌ has no construction in STIX Two Math, so it also exercises a drawn base.
        for (font, arrow) in [(nil, "→"), (nil, "⇌"), ("Helvetica", "→"), ("Helvetica", "⟶")] as [(String?, String)] {
            let constants = FontConstants.named(font), label = "\(arrow) in \(font ?? "the math font")"
            func box(_ element: String, _ height: CGFloat, _ depth: CGFloat) throws -> MathBox {
                try innerBox("<\(element)><mo>\(arrow)</mo>\(bar(height, depth))</\(element)>", font: font)
            }
            // The arrow's own extents: a script on one side leaves the other side to the base.
            let ascent = try box("munder", 30, 30).ascent, descent = try box("mover", 30, 30).descent
            #expect(try abs((box("mover", 30, 30).ascent - 60 - ascent) - (constants.stretchStackGapAboveMin * em)) <= 0.01, "gap above with \(label)")
            #expect(try abs((box("munder", 30, 30).descent - 60 - descent) - (constants.stretchStackGapBelowMin * em)) <= 0.01, "gap below with \(label)")
            // The shifts are from the baseline, whatever the arrow's ink, and nothing is added
            // beyond the scripts as the over- and underbar's extra ascender and descender are.
            #expect(try abs((box("mover", 5, 0).ascent - 5) - max(constants.stretchStackTopShiftUp * em, ascent + constants.stretchStackGapAboveMin * em)) <= 0.01, "shift up with \(label)")
            #expect(try abs((box("munder", 0, 5).descent - 5) - max(constants.stretchStackBottomShiftDown * em, descent + constants.stretchStackGapBelowMin * em)) <= 0.01, "shift down with \(label)")
        }
        // A base that does not stretch keeps the bar gaps: stretchy="false", or an operator that never does.
        for base in ["<mo stretchy=\"false\">→</mo>", "<mo>=</mo>"] {
            let found = try inks("<munderover>\(base)\(bar(4, 4, "blue"))\(bar(4, 4))</munderover>")
            let middle = try #require(found[.black], Comment(rawValue: base))
            #expect(try abs(#require(found[.red], Comment(rawValue: base)).minY - (middle.maxY + constant(\.overbarVerticalGap))) <= pixel, Comment(rawValue: base))
            #expect(try abs(#require(found[.blue], Comment(rawValue: base)).maxY - (middle.minY - constant(\.underbarVerticalGap))) <= pixel, Comment(rawValue: base))
        }
    }

    /// OpenType measures the StretchStack gaps from the stretched operator, whichever child it
    /// is. An arrow stretched over or under an expression has its base below or above it, so it
    /// keeps `GapBelowMin` or `GapAboveMin` from the base, not the bar gap MathML Core gives it.
    @Test("testAStretchedScriptKeepsTheStretchStackGapFromItsBase") @MainActor func testAStretchedScriptKeepsTheStretchStackGapFromItsBase() throws {
        // Between two glyphs' antialiased edges, as the bar gaps are measured above.
        let accuracy: CGFloat = 0.75
        #expect(abs(constant(\.overbarVerticalGap) - constant(\.stretchStackGapBelowMin)) > 2 * accuracy, "the font tells the two gaps apart")
        let over = try inks("<mover>\(wideBase)<mo mathcolor=\"red\">→</mo></mover>")
        #expect(try abs((#require(over[.red]).minY - (try #require(over[.black]).maxY)) - constant(\.stretchStackGapBelowMin)) <= accuracy)
        let under = try inks("<munder>\(wideBase)<mo mathcolor=\"red\">→</mo></munder>")
        #expect(try abs((#require(under[.black]).minY - (try #require(under[.red]).maxY)) - constant(\.stretchStackGapAboveMin)) <= accuracy)
    }

    /// The operator dictionary marks these arrows stretchy. Each covers a long label, from the
    /// font's glyph assembly where it has one and drawn where it does not: with the math font,
    /// and with Helvetica, which has no MATH table and so an assembly for none of them.
    /// Stretched, an arrow stays level with its glyph.
    @Test("testEveryStretchyArrowInTheDictionaryCoversItsLabel") @MainActor func testEveryStretchyArrowInTheDictionaryCoversItsLabel() throws {
        for font in [nil, "Helvetica"] as [String?] {
            var short: [String] = []
            for arrow in horizontalArrows.unicodeScalars {
                let name = "\(arrow) U+\(String(arrow.value, radix: 16, uppercase: true))", label = "\(name) in \(font ?? "the math font")"
                let found = try inks("<mover><mo>\(arrow)</mo><mtext mathcolor=\"red\">a long label</mtext></mover>", font: font)
                let stretched = try #require(found[.black], Comment(rawValue: label)), text = try #require(found[.red], Comment(rawValue: label))
                if stretched.width < text.width * 0.95 { short.append(name) }
                #expect(abs(stretched.midX - text.midX) <= 0.15 * em, Comment(rawValue: label))
                let glyph = try #require(try inks("<mo>\(arrow)</mo>", font: font)[.black], Comment(rawValue: label))
                #expect(abs(stretched.midY - glyph.midY) <= pixel, "level with its glyph: \(label)")
            }
            #expect(short == [], "arrows that stay at their natural width under a long label in \(font ?? "the math font")")
        }
    }

    /// The box of an arrow stretched to 80 points on its own, as `munder` and `mover` stretch their base.
    private func box(ofStretched arrow: Unicode.Scalar, font: String? = nil) throws -> MathBox {
        try stretchedBox(String(arrow), width: 80, font: font)
    }

    /// Whether an arrow's box is a stroked path, and not glyphs of the font.
    private func isDrawn(_ box: MathBox) -> Bool {
        if box.items.count == 1, case .path = box.items[0] { return true }
        return false
    }

    /// A long arrow is its short form made longer. STIX Two Math has an assembly for the short
    /// one alone, so the long one is that assembly, and not a drawing beside the font's own arrow.
    @Test("testALongArrowTakesTheAssemblyOfItsShortForm") @MainActor func testALongArrowTakesTheAssemblyOfItsShortForm() throws {
        func ink(_ arrow: Unicode.Scalar) throws -> CGRect {
            try #require(try inks("<mover><mo>\(arrow)</mo><mtext mathcolor=\"red\">a long label</mtext></mover>")[.black], "\(arrow)")
        }
        for (long, short) in [("⟸", "⇐"), ("⟹", "⇒"), ("⟺", "⇔"), ("⟻", "↤"), ("⟼", "↦")] as [(Unicode.Scalar, Unicode.Scalar)] {
            let stretched = try ink(long), assembled = try ink(short), label = "\(long) as \(short)"
            #expect(abs(stretched.width - assembled.width) <= 0.3, Comment(rawValue: label))
            #expect(abs(stretched.minY - assembled.minY) <= 0.3, Comment(rawValue: label))
            #expect(abs(stretched.maxY - assembled.maxY) <= 0.3, Comment(rawValue: label))
            #expect(!(isDrawn(try box(ofStretched: long))), Comment(rawValue: label))
            #expect(!(isDrawn(try box(ofStretched: short))), Comment(rawValue: label))
        }
    }

    /// The ink of `rendering` in the columns from `left` to `right`: an end of an arrow, or its middle.
    private func ink(_ rendering: Rendering, from left: CGFloat, to right: CGFloat) -> CGRect? {
        var bounds: CGRect?
        for x in stride(from: left + 0.125, to: right, by: 0.25) {
            for y in stride(from: -rendering.layout.descent - 1, to: rendering.layout.ascent + 1, by: 0.25)
            where rendering.color(at: CGPoint(x: x, y: y)).alpha > 0.2 {
                let sample = CGRect(x: x - 0.125, y: y - 0.125, width: 0.25, height: 0.25)
                bounds = bounds.map { $0.union(sample) } ?? sample
            }
        }
        return bounds
    }

    /// Without a MATH table every arrow is drawn, and a drawn arrow has to be its glyph's shape:
    /// a head at the end it points to and at no other, a tail, bar, hook or loop where the glyph
    /// has one, barbs on the side its name gives, and as many shafts and lines.
    @Test("testADrawnArrowHasTheShapeOfItsGlyph") @MainActor func testADrawnArrowHasTheShapeOfItsGlyph() throws {
        // An end of an arrow is the ink of its last 0.6 em, and its tip the last 0.05 em. A head is tall and
        // comes to a point; a bar, a tail, a hook or a loop is tall to the last; the end of a bare shaft is neither.
        typealias End = (ink: CGRect, tip: CGFloat)
        func shape(_ arrow: Unicode.Scalar) throws -> (left: End, right: End, middle: CGRect) {
            let rendering = Rendering(try typeset("<munder><mo>\(arrow)</mo><mspace width=\"80px\"/></munder>", font: "Helvetica")), label = "\(arrow)"
            let whole = try #require(rendering.bounds(), Comment(rawValue: label))
            #expect(abs(whole.width - 80) <= 1.5, Comment(rawValue: label))
            func part(_ from: CGFloat, _ to: CGFloat) throws -> CGRect { try #require(ink(rendering, from: from, to: to), Comment(rawValue: label)) }
            let left = try part(whole.minX, whole.minX + 0.6 * em), leftTip = try part(whole.minX, whole.minX + 0.05 * em)
            let right = try part(whole.maxX - 0.6 * em, whole.maxX), rightTip = try part(whole.maxX - 0.05 * em, whole.maxX)
            return ((left, leftTip.height), (right, rightTip.height), try part(whole.midX - 0.2 * em, whole.midX + 0.2 * em))
        }
        // The three heads, by the arrows that are a shaft and a head: one line, two and three.
        let single = try shape("→"), double = try shape("⇒"), triple = try shape("⇛")
        for (arrow, lines) in [(single, 1), (double, 2), (triple, 3)] {
            #expect(arrow.right.ink.height > arrow.left.ink.height + 0.2 * em, "the head of \(lines)")
            #expect(arrow.right.tip < arrow.right.ink.height / 2, "the point of \(lines)")
            #expect(abs(arrow.middle.height - arrow.left.ink.height) <= 0.3, "the shaft of \(lines)")
        }
        #expect(double.middle.height > single.middle.height + 0.1 * em)
        #expect(triple.middle.height > double.middle.height + 0.1 * em)
        func isHead(_ end: End, _ head: End) -> Bool { abs(end.ink.height - head.ink.height) < 0.5 && abs(end.tip - head.tip) < 0.5 }
        // Each arrow has the head of its kind at the ends it points to, and something else at the other.
        for (arrows, head, pointsLeft, pointsRight) in [("←⟵↚↜↢↤⟻↩↫", single.right, true, false), ("→⟶↛↝↣↦⟼↪↬", single.right, false, true),
                                                        ("↔⟷↮↭", single.right, true, true), ("⇐⟸⇍⟽", double.right, true, false),
                                                        ("⇒⟹⇏⟾", double.right, false, true), ("⇔⟺⇎", double.right, true, true),
                                                        ("⇚", triple.right, true, false), ("⇛", triple.right, false, true)] {
            for arrow in arrows.unicodeScalars {
                let found = try shape(arrow)
                #expect(isHead(found.left, head) == pointsLeft, "the left end of \(arrow)")
                #expect(isHead(found.right, head) == pointsRight, "the right end of \(arrow)")
                // What is at the other end is as tall as a head, or taller, to the last: not the shaft's bare end.
                if "↢↤⟻↩↫⟽".unicodeScalars.contains(arrow) { #expect(found.right.tip > 0.15 * em, "the tail of \(arrow)") }
                if "↣↦⟼↪↬⟾".unicodeScalars.contains(arrow) { #expect(found.left.tip > 0.15 * em, "the tail of \(arrow)") }
            }
        }
        // The others, and what a hook and a loop add, by the end whose ink rises higher and the end whose ink falls
        // lower: 1 the right, -1 the left, 0 neither. Two heads, paired arrows, harpoons, one arrow or harpoon over
        // another, a hook above the shaft and a loop across it.
        for (arrow, rises, falls) in [("↠", 1, 1), ("↞", -1, -1), ("⇉", 1, 1), ("⇇", -1, -1), ("⇀", 1, 0), ("⇁", 0, 1), ("↼", -1, 0), ("↽", 0, -1),
                                      ("⇄", 1, -1), ("⇆", -1, 1), ("⇌", 1, -1), ("⇋", -1, 1), ("↩", 1, -1), ("↪", -1, 1), ("↫", 1, 1), ("↬", -1, -1)]
        as [(Unicode.Scalar, CGFloat, CGFloat)] {
            let found = try shape(arrow)
            for (name, difference, side) in [("rises", found.right.ink.maxY - found.left.ink.maxY, rises), ("falls", found.left.ink.minY - found.right.ink.minY, falls)] {
                if side == 0 { #expect(abs(difference - 0) <= 0.05 * em, "\(arrow) \(name) at neither end") } else {
                    #expect(difference * side > 0.05 * em, "\(arrow) \(name) at the \(side > 0 ? "right" : "left")")
                }
            }
        }
        // Harpoons lie closer than whole arrows, whose inner arms need the room; both are two shafts.
        let harpoons = try shape("⇌").middle.height, arrows = try shape("⇄").middle.height
        #expect(harpoons > single.middle.height + 0.1 * em)
        #expect(arrows > harpoons + 0.05 * em)
        // A stroke through the middle is taller than the head, and a wave shorter but no straight line.
        #expect(try shape("↛").middle.height > single.right.ink.height)
        #expect(try shape("⇏").middle.height > double.right.ink.height)
        let wave = try shape("↝").middle.height
        #expect(wave > single.middle.height + 0.1 * em)
        #expect(wave < single.right.ink.height)
    }

    /// A drawn arrow is as wide as it is asked to be, and its box is larger than its ink by what the
    /// single arrow's is: no arrow is cramped or loose beside another.
    @Test("testADrawnArrowsBoxHasTheSingleArrowsMargins") @MainActor func testADrawnArrowsBoxHasTheSingleArrowsMargins() throws {
        for font in [nil, "Helvetica"] as [String?] {
            /// The box's margins about the ink of a stretched arrow; nil when the font assembles it.
            func margins(_ arrow: Unicode.Scalar) throws -> [CGFloat]? {
                let box = try box(ofStretched: arrow, font: font)
                guard isDrawn(box), let ink = box.inkBounds else { return nil }
                #expect(box.width == 80, "\(arrow)")
                return [ink.minX, box.width - ink.maxX, box.ascent - ink.maxY, box.descent + ink.minY]
            }
            let reference = try #require(try margins("⇌"), "⇌ is drawn with either font and has the single arrow's margins")
            #expect(try #require(reference.min()) >= 0)
            var drawn: [Unicode.Scalar] = []
            for arrow in horizontalArrows.unicodeScalars {
                guard let found = try margins(arrow) else { continue }
                drawn.append(arrow)
                for (margin, expected) in zip(found, reference) { #expect(abs(margin - expected) <= 0.001, "\(arrow) in \(font ?? "the math font")") }
            }
            if font == nil { #expect(drawn.contains("⇌")) } else { #expect(drawn.count == horizontalArrows.unicodeScalars.count) }
        }
    }

    @Test("testBracesTakeLabels") @MainActor func testBracesTakeLabels() throws {
        // An underbrace with a label beneath it.
        let found = try inks("<munder><munder>\(wideBase)<mo mathcolor=\"red\">⏟</mo></munder><mtext mathcolor=\"blue\">four terms</mtext></munder>")
        let base = try #require(found[.black]), brace = try #require(found[.red]), label = try #require(found[.blue])
        #expect(brace.maxY < base.minY + pixel)
        #expect(label.maxY < brace.minY + pixel)
        #expect(brace.width >= base.width * 0.92)
        #expect(abs(label.midX - brace.midX) <= 0.15 * em)
        let over = try inks("<mover><mover>\(wideBase)<mo mathcolor=\"red\">⏞</mo></mover><mi mathcolor=\"blue\">n</mi></mover>")
        #expect(try #require(over[.blue]).minY > #require(over[.red]).maxY - pixel)
        #expect(try #require(over[.red]).minY > #require(over[.black]).maxY - pixel)
    }

    @Test("testStretchingIsDrawnWithoutAMathFont") @MainActor func testStretchingIsDrawnWithoutAMathFont() throws {
        // Helvetica has no MATH table: bars, arrows and braces are drawn to the base's width.
        for (element, script) in [("mover", "¯"), ("mover", "→"), ("mover", "←"), ("mover", "↔"), ("mover", "⏞"), ("munder", "_"), ("munder", "⏟")] {
            let layout = try typeset("<\(element)>\(wideBase)<mo mathcolor=\"red\">\(script)</mo></\(element)>", font: "Helvetica")
            let rendering = Rendering(layout), label = "\(script) in \(element) with Helvetica"
            let base = try #require(rendering.bounds(.black), Comment(rawValue: label)), stretched = try #require(rendering.bounds(.red), Comment(rawValue: label))
            #expect(stretched.width >= base.width * 0.9, Comment(rawValue: label))
            #expect(stretched.width <= base.width * 1.1 + 2, Comment(rawValue: label))
            if element == "mover" { #expect(stretched.minY > base.maxY - 1, Comment(rawValue: label)) } else { #expect(stretched.maxY < base.minY + 1, Comment(rawValue: label)) }
            assertBoxCoversInk(layout, label)
        }
        // And every kind of fence is drawn to its content's height.
        let tall = "<mrow mathcolor=\"red\"><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac></mrow>"
        for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("|", "|"), ("‖", "‖"), ("⌈", "⌉"), ("⌊", "⌋"), ("⟨", "⟩")] {
            let layout = try typeset("<mo>\(open)</mo>\(tall)<mo>\(close)</mo>", display: true, font: "Helvetica")
            let rendering = Rendering(layout), label = "\(open) \(close) with Helvetica"
            let fences = try #require(rendering.bounds(.black), Comment(rawValue: label)), content = try #require(rendering.bounds(.red), Comment(rawValue: label))
            #expect(fences.height >= content.height - em / 2 - 1, Comment(rawValue: label))
            #expect(fences.minX < content.minX, Comment(rawValue: label))
            #expect(fences.maxX > content.maxX, Comment(rawValue: label))
            assertBoxCoversInk(layout, label)
        }
    }

    // MARK: Embellished operators

    @Test("testScriptedOperatorsKeepTheirSpacing") @MainActor func testScriptedOperatorsKeepTheirSpacing() throws {
        // An operator with scripts or limits is still that operator to the row around it.
        let a = try innerBox("<mi>a</mi>").width, b = try innerBox("<mi>b</mi>").width
        for (embellished, expected) in [("<msub><mo>+</mo><mn>2</mn></msub>", 8.0), ("<msup><mo>=</mo><mo>*</mo></msup>", 10),
                                        ("<mover><mo>=</mo><mtext>def</mtext></mover>", 10), ("<munder><mo>=</mo><mi>k</mi></munder>", 10),
                                        ("<munderover><mo>→</mo><mi>u</mi><mi>v</mi></munderover>", 10), ("<mrow><mo>+</mo></mrow>", 8),
                                        ("<mstyle mathcolor=\"red\"><mo>+</mo></mstyle>", 8), ("<mphantom><mo>+</mo></mphantom>", 8),
                                        ("<mpadded><mo>+</mo></mpadded>", 8), ("<mrow><mspace width=\"0\"/><mo>=</mo></mrow>", 10),
                                        ("<mmultiscripts><mo>+</mo><mn>1</mn><mn>2</mn></mmultiscripts>", 8), ("<semantics><mo>=</mo></semantics>", 10)] {
            let alone = try innerBox(embellished).width
            let spacing = (try innerBox("<mi>a</mi>\(embellished)<mi>b</mi>").width - a - b - alone) * 18 / em
            #expect(abs(spacing - CGFloat(expected)) <= 0.05, Comment(rawValue: embellished))
        }
    }
}
