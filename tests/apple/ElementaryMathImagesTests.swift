import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    private func imageProvider(width: Int = 30, height: Int = 12) -> MathImageProvider {
        let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let image = context.makeImage()!
        return MathImageProvider { $0 == "digit" ? image : nil }
    }

    @Test("testNumberImageKeepsItsColumnAndSizesIt") @MainActor func testNumberImageKeepsItsColumnAndSizesIt() throws {
        let image = #"<mglyph src="digit" alt="two"/>"#
        let body = "<mstack charspacing='2px'><msrow><mn>1\(image)3</mn></msrow><mn>456</mn></mstack>"
        let result = try drawing(body, images: imageProvider())
        #expect(result.row(0).map(\.name) == ["one", "three"])
        let rect = try #require(result.images.first)
        equal(rect.width, 30); equal(rect.height, 12)
        equal(rect.minX, try result.glyph("one").right + 2)
        equal(try result.glyph("three").origin.x, rect.maxX + 2)
        equal(try result.glyph("five").right, rect.maxX)
        equal(try result.glyph("four").origin.x, try result.glyph("one").origin.x)
        equal(try result.glyph("six").origin.x, try result.glyph("three").origin.x)
    }

    @Test("testImageFallbackStaysAtomicAndDoesNotBecomeADecimalPoint") @MainActor func testImageFallbackStaysAtomicAndDoesNotBecomeADecimalPoint() throws {
        for images in [nil, MathImageProvider { _ in nil }] {
            let result = try drawing(#"<mstack charspacing="2px"><mn>1<mglyph src="digit" alt="23.4"/>5</mn><mn>678</mn></mstack>"#,
                                     images: images)
            #expect(result.images.isEmpty)
            equal(try result.glyph("six").origin.x, try result.glyph("one").origin.x)
            equal(try result.glyph("seven").right, try result.glyph("four").right)
            equal(try result.glyph("eight").origin.x, try result.glyph("five").origin.x)
            // No column spacing inside the fallback, only on either side of the whole cell.
            equal(try result.glyph("three").origin.x, try result.glyph("two").right)
            equal(try result.glyph("five").origin.x, try result.glyph("four").right + 2)
        }
    }

    @Test("testMultipleImageColumnsKeepDecimalPositionAndGroupShift") @MainActor func testMultipleImageColumnsKeepDecimalPositionAndGroupShift() throws {
        let image = #"<mglyph src="digit" alt="two"/>"#
        let result = try drawing("<mstack charspacing='2px'><msgroup shift='1'><mn>1\(image)\(image).3</mn>"
                                + "<msrow position='-1'><mn>456.7</mn></msrow></msgroup></mstack>", images: imageProvider())
        #expect(result.images.count == 2)
        equal(result.images[1].minX, result.images[0].maxX + 2)
        equal(try result.glyph("period", 0).origin.x, try result.glyph("period", 1).origin.x)
        equal(try result.glyph("three").origin.x, try result.glyph("seven").origin.x)
        equal(try result.glyph("five").right, result.images[0].maxX)
        equal(try result.glyph("six").right, result.images[1].maxX)
    }

    @Test("testImageSizesAndValignUseTheNumberContext") @MainActor func testImageSizesAndValignUseTheNumberContext() throws {
        let result = try drawing(#"<mstack charspacing="0"><mn mathsize="200%">1<mglyph src="digit" width="1em" height="0.5em" valign="-4px" mathsize="10%"/>3</mn></mstack>"#,
                                 images: imageProvider())
        let rect = try #require(result.images.first)
        equal(rect.width, 40); equal(rect.height, 20)
        equal(rect.minY, try result.glyph("one").origin.y - 4)
        equal(try result.glyph("three").origin.x, rect.maxX)
    }

    @Test("testCarryAndBackgroundsFollowTheImageColumn") @MainActor func testCarryAndBackgroundsFollowTheImageColumn() throws {
        let result = try drawing(##"<mstack charspacing="2px"><mscarries><none/><mn>9</mn><none/></mscarries><msrow mathbackground="red"><mn mathbackground="blue">1<mglyph src="digit" mathbackground="#00ff00"/>3</mn></msrow></mstack>"##,
                                 images: imageProvider())
        let rect = try #require(result.images.first)
        equal(try result.glyph("nine").middle, rect.midX)
        let green = try #require(result.rules.first { ($0.color.components ?? []).prefix(3) == [0, 1, 0] })
        #expect(green.rect == rect)
        for background in result.rules where background.rect != rect {
            #expect(background.rect.contains(rect))
        }
        #expect(try result.box.ascent >= result.glyph("nine").ink.maxY)
    }

    @Test("testLongDivisionWorkingRowsPreserveImageColumnsAndContainInk") @MainActor func testLongDivisionWorkingRowsPreserveImageColumnsAndContainInk() throws {
        for form in LongDivision.allCases {
            let result = try drawing("<mlongdiv longdivstyle='\(form.rawValue)'><mn>2</mn><mn>4</mn>"
                                    + #"<mn>1<mglyph src="digit" width="45px" height="50px" valign="-20px"/>3</mn>"#
                                    + "<msrow position='1'><mn>456</mn></msrow></mlongdiv>", images: imageProvider())
            #expect(result.images.count == 1, Comment(rawValue: form.rawValue))
            let rect = try #require(result.images.first)
            equal(try result.glyph("three").origin.x, rect.maxX + 2)
            let bounds = try #require(result.box.inkBounds)
            #expect(bounds.minX >= -0.01)
            #expect(bounds.maxX <= result.box.width + 0.01)
            #expect(bounds.minY >= -result.box.descent - 0.01)
            #expect(bounds.maxY <= result.box.ascent + 0.01)
        }
    }

    @Test("testHostBuiltNumberPairsMissingAndExtraMarkers") @MainActor func testHostBuiltNumberPairsMissingAndExtraMarkers() throws {
        let glyph = MathMLNode(name: "mglyph", attributes: ["src": "digit"])
        let number = MathMLNode(name: "mn", children: [glyph, glyph], text: "1\u{FFFC}3")
        let result = try drawing(MathMLNode(name: "mstack", children: [number]), images: imageProvider())
        #expect(result.images.count == 2)
        #expect(try result.glyph("one").right < result.images[0].minX)
        #expect(try result.images[0].maxX < result.glyph("three").origin.x)
        #expect(try result.images[1].minX > result.glyph("three").right)
        let extra = MathMLNode(name: "mn", children: [glyph], text: "\u{FFFC}1\u{FFFC}")
        #expect(try drawing(MathMLNode(name: "mstack", children: [extra]), images: imageProvider()).images.count == 1)
    }

    @Test("testImageCharalignAndZeroSizeKeepAtomicColumns") @MainActor func testImageCharalignAndZeroSizeKeepAtomicColumns() throws {
        for (alignment, factor) in [("left", CGFloat(0)), ("center", 0.5), ("right", 1)] {
            let result = try drawing("<mstack charalign='\(alignment)' charspacing='0'><mn>1"
                                    + #"<mglyph src="digit" width="10px"/>3</mn><mn>4<mglyph src="digit" width="40px"/>6</mn></mstack>"#,
                                     images: imageProvider())
            #expect(result.images.count == 2)
            equal(result.images[0].minX, result.images[1].minX + 30 * factor)
        }
        let result = try drawing(#"<mstack charspacing="0"><mn>1<mglyph src="digit" width="0px"/>3</mn><mn>456</mn></mstack>"#,
                                 images: imageProvider())
        #expect(result.images.isEmpty)
        equal(try result.glyph("one").origin.x, try result.glyph("four").origin.x)
        equal(try result.glyph("three").origin.x, try result.glyph("six").origin.x)
        #expect(try result.glyph("three").origin.x > result.glyph("one").right)
    }

    @Test("testNumberImageChildrenRespectTheirDepth") @MainActor func testNumberImageChildrenRespectTheirDepth() throws {
        let glyph = MathMLNode(name: "mglyph", attributes: ["alt": "1"])
        let stack = MathMLNode(name: "mstack", children: [MathMLNode(name: "mn", children: [glyph])])
        // `math` is the first level, and the digits' image three below the stack.
        func nested(_ levels: Int) -> MathMLNode {
            math((0..<levels).reduce(stack) { inner, _ in MathMLNode(name: "mrow", children: [inner]) })
        }
        let style = MathStyle(fontSize: em, color: black)
        #expect(throws: Never.self) { try MathLayout(nested(MathLimits.depth - 5), style: style) }
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try MathLayout(nested(MathLimits.depth - 4), style: style) }
    }

    @Test("testNumberImageChildrenAndFallbackTextUseLayoutBudgets") @MainActor func testNumberImageChildrenAndFallbackTextUseLayoutBudgets() throws {
        let glyph = MathMLNode(name: "mglyph", attributes: ["src": "digit", "alt": "1"])
        let number = MathMLNode(name: "mn", children: [glyph])
        let token = MathMLNode(name: "mn", children: [MathMLNode(name: "malignmark")], text: "1")
        for child in [number, token] {
            let tree = MathMLNode(name: "mstack", children: Array(repeating: child, count: MathLimits.nodes / 2))
            for images in [nil, imageProvider(width: 1, height: 1)] {
                #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try stackBox(tree, images: images) }
            }
        }
        let long = MathMLNode(name: "mglyph", attributes: ["alt": String(repeating: "1", count: MathLimits.textLength + 1)])
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try stackBox(MathMLNode(name: "mstack", children: [MathMLNode(name: "mn", children: [long])])) }
    }
}
