import CoreGraphics
import CoreText
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct VerticalArrowRegressionTests {
    private let missingSTIX = "↥↧⇅⇈⇊↾↿⇂⇃"
    private let verticalArrows = "↑↓↕⇑⇓⇕↥↧⇅⇈⇊↾↿⇂⇃"

    private func stretched(_ scalar: Unicode.Scalar, font: String = "STIXTwoMath-Regular", attributes: [String: String] = [:],
                           ascent: CGFloat = 60, descent: CGFloat = 40, symmetric: Bool = false) throws -> (natural: MathBox, stretched: MathBox) {
        let attributes = attributes.merging(["symmetric": "\(symmetric)"]) { $1 }
        return (try partBox(mo(String(scalar)), font: font),
                try stretchedBox(String(scalar), ascent: ascent, descent: descent, attributes: attributes, font: font))
    }

    private func paths(_ box: MathBox) -> [CGPath] {
        box.items.flatMap { item -> [CGPath] in
            switch item {
            case .path(let path, _, _, _): return [path]
            case .box(let child, _): return paths(child)
            default: return []
            }
        }
    }

    private func lines(_ path: CGPath) -> [(CGPoint, CGPoint)] {
        var previous = CGPoint.zero
        var result: [(CGPoint, CGPoint)] = []
        path.applyWithBlock { pointer in
            let element = pointer.pointee
            if element.type == .addLineToPoint { result.append((previous, element.points[0])) }
            if element.type == .moveToPoint || element.type == .addLineToPoint { previous = element.points[0] }
        }
        return result
    }

    @Test("testMissingSTIXConstructionsDrawAtTheRequestedHeightAndNaturalAdvance") @MainActor func testMissingSTIXConstructionsDrawAtTheRequestedHeightAndNaturalAdvance() throws {
        for scalar in missingSTIX.unicodeScalars {
            let (natural, box) = try stretched(scalar)
            let ink = try #require(box.inkBounds)
            #expect(paths(box).count == 1, "\(scalar)")
            #expect(abs(box.width - natural.width) <= 0.001, "\(scalar) advance")
            #expect(try abs(ink.midX - #require(natural.inkBounds).midX) <= 0.001, "\(scalar) ink alignment")
            #expect(abs(ink.height - 90.1) <= 0.001, "\(scalar) covers the 100pt strut with delimiter shortfall")
            #expect(abs(ink.midY - 10) <= 0.001, "\(scalar) asymmetric center")
            #expect(abs(box.ascent - ink.maxY) <= 0.001)
            #expect(abs(box.descent - (-ink.minY)) <= 0.001)
            let layout = try typeset("<mo mathcolor='blue'>\(scalar)</mo><mspace width='1em' height='3em' depth='2em'/>",
                                     font: "STIXTwoMath-Regular")
            let rendered = Rendering(layout)
            #expect(try abs(#require(rendered.bounds(.blue)).height - ink.height) <= 0.6, "\(scalar) drawn height")
            assertBoxCoversInk(layout, "\(scalar) with STIX", rendering: rendered)
        }
    }

    @Test("testEveryDictionaryVerticalArrowStretchesWithANoMATHFont") @MainActor func testEveryDictionaryVerticalArrowStretchesWithANoMATHFont() throws {
        for scalar in verticalArrows.unicodeScalars {
            let (natural, box) = try stretched(scalar, font: "Helvetica")
            #expect(paths(box).count == 1, "\(scalar)")
            #expect(abs(box.width - natural.width) <= 0.001, "\(scalar)")
            #expect(try abs(#require(box.inkBounds).height - 90.1) <= 0.001, "\(scalar)")
            let body = "<mo mathcolor='red'>\(scalar)</mo><mspace width='1em' height='3em' depth='2em'/>"
            let layout = try typeset(body, font: "Helvetica")
            let rendered = Rendering(layout)
            let ink = try #require(rendered.bounds(.red), "\(scalar) renders")
            #expect(abs(ink.height - 90.1) <= 0.6, "\(scalar)")
            #expect(abs(ink.midY - 10) <= 0.4, "\(scalar)")
            #expect(rendered.bounds(.black) == nil, "\(scalar) uses its mathcolor")
            assertBoxCoversInk(layout, "\(scalar) with Helvetica", rendering: rendered)
        }
    }

    @Test("testAvailableMATHConstructionsRemainGlyphs") @MainActor func testAvailableMATHConstructionsRemainGlyphs() throws {
        for scalar in "↑↓↕⇑⇓⇕".unicodeScalars {
            let (_, box) = try stretched(scalar)
            #expect(paths(box).isEmpty, "\(scalar) uses its font construction")
            #expect(try #require(box.inkBounds).height > 80, "\(scalar)")
        }
    }

    @Test("testFallbackRespectsSizeBoundsAndAxisCentering") @MainActor func testFallbackRespectsSizeBoundsAndAxisCentering() throws {
        let axis = constant(\.axisHeight)
        for scalar in missingSTIX.unicodeScalars {
            let (_, capped) = try stretched(scalar, attributes: ["maxsize": "2em"])
            #expect(try abs(#require(capped.inkBounds).height - 40) <= 0.001, "\(scalar) maximum")
            let (natural, relative) = try stretched(scalar, attributes: ["maxsize": "200%"])
            #expect(abs(relative.height - (natural.height * 2)) <= 0.001, "\(scalar) relative maximum")
            let (_, minimum) = try stretched(scalar, attributes: ["minsize": "8em", "maxsize": "2em"])
            #expect(abs(minimum.height - 160) <= 0.001, "\(scalar) minimum wins")
            let (_, lone) = try stretched(scalar, attributes: ["minsize": "4em"], ascent: 0, descent: 0)
            #expect(abs(lone.height - 80) <= 0.001)
            #expect(try abs(#require(lone.inkBounds).midY - axis) <= 0.001, "\(scalar) lone minimum is centered on the axis")
            let (_, symmetric) = try stretched(scalar, ascent: 60, descent: 0, symmetric: true)
            let extent = 2 * max(60 - axis, axis)
            #expect(abs(symmetric.height - max(extent * 0.901, extent - em / 2)) <= 0.001, "\(scalar) symmetric height")
            #expect(try abs(#require(symmetric.inkBounds).midY - axis) <= 0.001, "\(scalar) symmetric center")
            let (_, shortened) = try stretched(scalar, attributes: ["maxsize": "1"])
            #expect(paths(shortened).isEmpty && shortened.height == natural.height, "\(scalar) is not made shorter")
        }
    }

    @Test("testHarpoonsHaveTheCorrectBarbAndOffCenterShaft") @MainActor func testHarpoonsHaveTheCorrectBarbAndOffCenterShaft() throws {
        for (scalar, up, right) in [("↾", true, true), ("↿", true, false), ("⇂", false, true), ("⇃", false, false)]
            as [(Unicode.Scalar, Bool, Bool)] {
            let (natural, box) = try stretched(scalar)
            let segments = lines(try #require(paths(box).first))
            let shaft = try #require(segments.first { abs($0.1.y - $0.0.y) > 80 })
            let barb = try #require(segments.first { abs($0.1.x - $0.0.x) > 1 })
            let shaftX = shaft.0.x, middle = try #require(natural.inkBounds).midX
            #expect((middle - shaftX) * (right ? 1 : -1) > 1, "\(scalar) shaft lies opposite its barb")
            let barbX = abs(barb.0.x - shaftX) > abs(barb.1.x - shaftX) ? barb.0.x : barb.1.x
            #expect((barbX - shaftX) * (right ? 1 : -1) > 1, "\(scalar) barb points the correct way")
            let headY = up ? max(shaft.0.y, shaft.1.y) : min(shaft.0.y, shaft.1.y)
            #expect(abs((up ? max(barb.0.y, barb.1.y) : min(barb.0.y, barb.1.y)) - headY) <= 0.001, "\(scalar) barb at its pointed end")
        }
    }

    @Test("testPairedArrowHeadsPointTheCorrectWays") @MainActor func testPairedArrowHeadsPointTheCorrectWays() throws {
        for (scalar, upHeads, downHeads) in [("⇅", 2, 2), ("⇈", 4, 0), ("⇊", 0, 4)] as [(Unicode.Scalar, Int, Int)] {
            let (_, box) = try stretched(scalar)
            let segments = lines(try #require(paths(box).first))
            let shafts = segments.filter { abs($0.1.y - $0.0.y) > 80 }
            #expect(shafts.count == 2, "\(scalar)")
            #expect(shafts.first?.0.x != shafts.last?.0.x, "\(scalar) distinct shafts")
            let heads = segments.filter { abs($0.1.y - $0.0.y) > 1 && abs($0.1.x - $0.0.x) > 1 }
            let bounds = try #require(paths(box).first).boundingBoxOfPath
            #expect(heads.filter { abs(max($0.0.y, $0.1.y) - bounds.maxY) < 0.001 }.count == upHeads, "\(scalar) upward heads")
            #expect(heads.filter { abs(min($0.0.y, $0.1.y) - bounds.minY) < 0.001 }.count == downHeads, "\(scalar) downward heads")
            if scalar == "⇅" {
                let leftX = try #require(shafts.map { $0.0.x }.min())
                #expect(heads.contains { head in [head.0, head.1].contains { abs($0.x - leftX) < 0.001 && abs($0.y - bounds.maxY) < 0.001 } }, "the upward arrow is left of the downward arrow")
            }
        }
    }

    @Test("testBarredArrowsKeepAHeadAndABarAtOppositeEnds") @MainActor func testBarredArrowsKeepAHeadAndABarAtOppositeEnds() throws {
        for (scalar, up) in [("↥", true), ("↧", false)] as [(Unicode.Scalar, Bool)] {
            let (_, box) = try stretched(scalar)
            let segments = lines(try #require(paths(box).first))
            let bar = try #require(segments.first { abs($0.0.y - $0.1.y) < 0.001 && abs($0.0.x - $0.1.x) > 1 })
            let bounds = try #require(paths(box).first).boundingBoxOfPath
            #expect(abs(bar.0.y - (up ? bounds.minY : bounds.maxY)) <= 0.001, "\(scalar) bar at the tail")
            let arms = segments.filter { abs($0.0.y - $0.1.y) > 1 && abs($0.0.x - $0.1.x) > 1 }
            #expect(arms.count == 2, "\(scalar) whole head")
            for arm in arms {
                #expect(abs((up ? max(arm.0.y, arm.1.y) : min(arm.0.y, arm.1.y)) - (up ? bounds.maxY : bounds.minY)) <= 0.001, "\(scalar) head opposite the bar")
            }
        }
    }

    @Test("testStretchyFalseAndNaturalRowsKeepTheFontGlyph") @MainActor func testStretchyFalseAndNaturalRowsKeepTheFontGlyph() throws {
        for scalar in missingSTIX.unicodeScalars {
            let natural = try innerBox("<mo>\(scalar)</mo>")
            let disabled = try innerBox("<mo stretchy='false'>\(scalar)</mo><mspace height='3em' depth='2em'/>")
            #expect(paths(natural).isEmpty)
            #expect(paths(disabled).isEmpty)
            #expect(try abs(#require(disabled.inkBounds).height - #require(natural.inkBounds).height) <= 0.001, "\(scalar)")
        }
    }

    @Test("testSubPointSizeBoundsStillContainTheWholeArrow") @MainActor func testSubPointSizeBoundsStillContainTheWholeArrow() throws {
        // The usual 0.5pt stroke floor exceeds these requested heights. Both the ink and the
        // advertised box must obey the limits; otherwise a host clips the stretched operator.
        for size: CGFloat in [0.1, 0.2] {
            for scalar in verticalArrows.unicodeScalars {
                for (attributes, expectedHeight) in [("minsize='4em'", size * 4),
                                                      ("minsize='4em' maxsize='2em'", size * 4),
                                                      ("maxsize='2em'", size * 2)] {
                    let body = "<mstyle mathsize='\(size)px'><mo \(attributes)>\(scalar)</mo></mstyle>"
                    let sized = attributes.hasPrefix("maxsize")
                        ? "<mstyle mathsize='\(size)px'><mo \(attributes)>\(scalar)</mo><mspace height='3em' depth='2em'/></mstyle>"
                        : body
                    let box = try innerBox(sized, font: "Helvetica")
                    let ink = try #require(box.inkBounds, "\(scalar) at \(size)")
                    #expect(abs(ink.height - expectedHeight) <= 0.000001, "\(scalar) \(attributes) at \(size)")
                    #expect(ink.maxY <= box.ascent + 0.000001, "\(scalar) top stays inside the box")
                    #expect(ink.minY >= -box.descent - 0.000001, "\(scalar) bottom stays inside the box")
                    let path = try #require(paths(box).first)
                    let shafts = lines(path).filter { abs($0.0.x - $0.1.x) < 0.000001 && abs($0.0.y - $0.1.y) > 0.000001 }
                    #expect(!shafts.isEmpty, "\(scalar) retains a vertical shaft")
                }
            }
        }
    }
}
