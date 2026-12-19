import CoreGraphics
import CoreText
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct HorizontalArrowRegressionTests {
    private let singleArrows: [(long: Unicode.Scalar, short: Unicode.Scalar)] = [
        ("⟵", "←"), ("⟶", "→"), ("⟷", "↔"),
    ]

    private func stretched(_ arrow: Unicode.Scalar, width: CGFloat, size: CGFloat = em, font: String? = nil) throws -> MathBox {
        try stretchedBox(String(arrow), width: width, size: size, font: font)
    }

    @Test("testLongSingleArrowsUseTheirShortFormsAssembly") @MainActor func testLongSingleArrowsUseTheirShortFormsAssembly() throws {
        for (long, short) in singleArrows {
            for width: CGFloat in [80, 200] {
                let actual = try stretched(long, width: width), expected = try stretched(short, width: width)
                guard actual.items.count == 1, expected.items.count == 1,
                      case .glyphs(let longRun) = actual.items[0], case .glyphs(let shortRun) = expected.items[0] else {
                    Issue.record("\(long) and \(short) must be glyph assemblies"); return
                }
                #expect(longRun.glyphs.count > 1, "\(long)")
                #expect(longRun.glyphs == shortRun.glyphs, "\(long)")
                #expect(longRun.positions == shortRun.positions, "\(long)")
                #expect(abs(actual.width - expected.width) <= 0.001, "\(long)")
                // Connector limits can make a font assembly exceed the requested width.
                #expect(actual.width >= width - 0.001, "\(long)")
                #expect(actual.width < width + em, "\(long)")
                #expect(actual.inkBounds == expected.inkBounds, "\(long)")
                #expect(actual.ascent == expected.ascent, "\(long)")
                #expect(actual.descent == expected.descent, "\(long)")
            }
            // Asking for less than the natural width retains the long glyph.
            let natural = try partBox(mo(String(long))), short = try stretched(long, width: natural.width)
            guard case .glyphs(let run) = natural.items.first, case .glyphs(let kept) = short.items.first else {
                Issue.record("\(long) is a glyph"); return
            }
            #expect(kept.glyphs == run.glyphs)
            #expect(short.width == natural.width)
        }
    }

    @Test("testLongSingleArrowsDrawWithoutAMathTableAtTheRuleWeight") @MainActor func testLongSingleArrowsDrawWithoutAMathTableAtTheRuleWeight() throws {
        let constants = FontConstants.named("Helvetica")
        for size: CGFloat in [4, 20, 72] {
            let rule = max(constants.fractionRuleThickness * size, 0.5)
            for (long, short) in singleArrows {
                let box = try stretched(long, width: size * 4, size: size, font: "Helvetica")
                guard box.items.count == 1, case .path(_, let stroke, _, let fill) = box.items[0] else {
                    Issue.record("\(long) must draw without MATH"); return
                }
                #expect(!fill, "\(long)")
                #expect(abs(stroke - rule) <= 0.001, "\(long) at \(size)")
                #expect(abs(box.width - (size * 4)) <= 0.001, "\(long)")
                let ink = try #require(box.inkBounds)
                #expect(ink.minX >= 0, "\(long)")
                #expect(ink.maxX <= box.width, "\(long)")
                #expect(ink.maxY <= box.ascent, "\(long)")
                #expect(ink.minY >= -box.descent, "\(long)")
                let shortBox = try stretched(short, width: size * 4, size: size, font: "Helvetica")
                #expect(try abs(ink.width - #require(shortBox.inkBounds).width) <= 0.001, "\(long)")
                #expect(try abs(ink.height - #require(shortBox.inkBounds).height) <= 0.001, "\(long)")
            }
        }
    }

    @Test("testDrawnArrowWeightLeavesDelimiterWeightUnchanged") @MainActor func testDrawnArrowWeightLeavesDelimiterWeightUnchanged() throws {
        for fontName in [nil, "Helvetica"] as [String?] {
            let constants = FontConstants.named(fontName)
            for size: CGFloat in [4, 20, 72] {
                let box = try stretched("⇌", width: size * 4, size: size, font: fontName)
                guard box.items.count == 1, case .path(_, let arrowStroke, _, _) = box.items[0] else {
                    Issue.record("⇌ should exercise the drawn fallback"); return
                }
                let delimiter = try stretchedBox("[", ascent: size * 2, descent: size * 2, size: size, font: "Helvetica")
                guard delimiter.items.count == 1, case .path(_, let delimiterStroke, _, _) = delimiter.items[0] else {
                    Issue.record("the bracket must be a drawn delimiter"); return
                }
                let rule = constants.fractionRuleThickness * size
                #expect(abs(arrowStroke - max(rule, 0.5)) <= 0.001)
                #expect(abs(delimiterStroke - max(FontConstants.named("Helvetica").fractionRuleThickness * size * 1.2, 0.5)) <= 0.001)
                if size == 4 { #expect(arrowStroke == 0.5) }
            }
        }
    }

    @Test("testRenderedLongArrowsMatchShortArrowsAndDrawnShaftsMatchRuleWeight") @MainActor func testRenderedLongArrowsMatchShortArrowsAndDrawnShaftsMatchRuleWeight() throws {
        let size: CGFloat = 72, width = size * 4
        func rendering(_ arrow: Unicode.Scalar, font: String? = nil) throws -> Rendering {
            Rendering(try typeset("<munder><mo>\(arrow)</mo><mspace width=\"\(width)px\"/></munder>", size: size, font: font))
        }
        for (long, short) in singleArrows {
            let actual = try rendering(long), expected = try rendering(short)
            #expect(actual.bounds() == expected.bounds(), "\(long) must render its short form's ink")
            assertBoxCoversInk(actual.layout, "\(long)", rendering: actual)
        }
        // Integrated alpha through the middle of the arrow measures shaft weight without
        // including its heads or depending on where antialiasing places the outermost pixel.
        func shaftWeight(_ rendering: Rendering) -> CGFloat {
            let step = 1 / rendering.scale
            return stride(from: -rendering.layout.descent - 1 + step / 2,
                          to: rendering.layout.ascent + 1, by: step).reduce(0) {
                $0 + rendering.color(at: CGPoint(x: width / 2, y: $1)).alpha * step
            }
        }
        let mathRule = FontConstants.named(nil).fractionRuleThickness * size
        // STIX's shaft outline is slightly heavier than its fraction rule; both are close
        // enough that the former 1.2 multiplier would produce visibly heavier drawn shafts.
        #expect(abs(shaftWeight(try rendering("→")) - mathRule) <= 0.25, "assembled font shaft")
        #expect(abs(shaftWeight(try rendering("⇌")) - (2 * mathRule)) <= 0.1, "two drawn shafts")
        let textRule = FontConstants.named("Helvetica").fractionRuleThickness * size
        for (long, _) in singleArrows {
            let drawn = try rendering(long, font: "Helvetica")
            #expect(abs(shaftWeight(drawn) - textRule) <= 0.1, "\(long) drawn shaft")
            assertBoxCoversInk(drawn.layout, "\(long) in Helvetica", rendering: drawn)
        }
    }
}
