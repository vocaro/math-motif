import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// `mglyph` (MathML 3, 3.2.1.2): parsing, sizing, drawing the provider's image, and `alt` without one.
@Suite(.timeLimit(.minutes(10))) struct GlyphTests: MathTestCase {
    private let marker = "\u{FFFC}"
    private let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!

    // MARK: Support

    private func bitmap(_ width: Int, _ height: Int) -> CGContext {
        CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: sRGB,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    }

    /// An image with a color in each quarter: red top left, green top right, blue bottom left
    /// and black bottom right, so a flipped or mirrored drawing shows.
    private func quarters(_ width: Int, _ height: Int) -> CGImage {
        let context = bitmap(width, height)
        let halfWidth = CGFloat(width) / 2, halfHeight = CGFloat(height) / 2
        let colors: [(CGFloat, CGFloat, [CGFloat])] = [
            (0, halfHeight, [1, 0, 0]), (halfWidth, halfHeight, [0, 1, 0]), (0, 0, [0, 0, 1]), (halfWidth, 0, [0, 0, 0]),
        ]
        for (x, y, color) in colors {
            context.setFillColor(CGColor(srgbRed: color[0], green: color[1], blue: color[2], alpha: 1))
            context.fill(CGRect(x: x, y: y, width: halfWidth, height: halfHeight))
        }
        return context.makeImage()!
    }

    /// An image mask: a shape with no color of its own, which CoreGraphics fills with the context's.
    /// Its left half is painted and its right half is not.
    private func mask(_ width: Int, _ height: Int) -> CGImage {
        var samples = [UInt8](repeating: 255, count: width * height)
        for row in 0..<height {
            for column in 0..<width / 2 { samples[row * width + column] = 0 }
        }
        return CGImage(maskWidth: width, height: height, bitsPerComponent: 8, bitsPerPixel: 8, bytesPerRow: width,
                       provider: CGDataProvider(data: Data(samples) as CFData)!, decode: nil, shouldInterpolate: false)!
    }

    private func provider(_ images: [String: CGImage]) -> MathImageProvider { MathImageProvider { images[$0] } }

    private func layout(_ body: String, images: MathImageProvider?, size: CGFloat = 20) throws -> MathLayout {
        try MathLayout(node(body), style: MathStyle(fontSize: size, color: black, imageProvider: images))
    }

    /// The box of `node`, before the root grows it to cover its ink.
    private func box(_ node: MathMLNode, images: MathImageProvider?, size: CGFloat = 20) throws -> MathBox {
        try node.name == "math" ? innerBox(node, size: size, images: images) : partBox(node, size: size, images: images)
    }

    private func box(_ body: String, images: MathImageProvider?, size: CGFloat = 20) throws -> MathBox {
        try box(node(body), images: images, size: size)
    }

    /// Whether a minus after `body` starts an expression, as a sign does: nothing before it counts as an operand.
    private func signFollows(_ body: String, images: MathImageProvider?) throws -> Bool {
        let space = try box("\(body)<mo>−</mo><mi>a</mi>", images: images).width - box(body, images: images).width
            - box("<mtext>−</mtext>", images: images).width - box("<mi>a</mi>", images: images).width
        return space < 6
    }

    /// Where `box` draws images, relative to its baseline origin, in drawing order.
    private func imageRects(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .image(_, let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let inner, let point): imageRects(inner, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    /// The rectangles `box` fills, which are its backgrounds, relative to its baseline origin, in drawing order.
    private func fills(_ box: MathBox, at origin: CGPoint = .zero) -> [(rect: CGRect, color: CGColor)] {
        box.items.flatMap { item -> [(rect: CGRect, color: CGColor)] in
            switch item {
            case .rect(let rect, let color): [(rect.offsetBy(dx: origin.x, dy: origin.y), color)]
            case .box(let inner, let point): fills(inner, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    private func glyphRuns(_ box: MathBox) -> [GlyphRun] {
        box.items.flatMap { item -> [GlyphRun] in
            switch item {
            case .glyphs(let run): [run]
            case .box(let inner, _): glyphRuns(inner)
            default: []
            }
        }
    }

    /// Draws `layout` and returns a reader of the RGBA drawn at a point relative to its
    /// baseline origin, y up.
    private func render(_ layout: MathLayout, margin: Int = 4) -> (CGFloat, CGFloat) -> [UInt8] {
        let width = Int(layout.width.rounded(.up)) + 2 * margin
        let height = Int(layout.ascent.rounded(.up)) + Int(layout.descent.rounded(.up)) + 2 * margin
        let context = bitmap(width, height)
        let baseline = CGFloat(margin) + layout.descent.rounded(.up)
        layout.draw(in: context, baselineOrigin: CGPoint(x: CGFloat(margin), y: baseline))
        let pixels = context.data!.bindMemory(to: UInt8.self, capacity: width * height * 4)
        return { x, y in
            // Bitmap rows run top-down. The context owns the pixels, so it lives as long as the reader.
            withExtendedLifetime(context) {
                let column = Int(CGFloat(margin) + x), row = height - 1 - Int(baseline + y)
                return (0..<4).map { pixels[(row * width + column) * 4 + $0] }
            }
        }
    }

    private func assertColor(_ pixel: [UInt8], _ expected: [UInt8], _ message: String = "",
                             sourceLocation: SourceLocation = #_sourceLocation) {
        for (actual, wanted) in zip(pixel, expected) {
            #expect(abs(Int(actual) - Int(wanted)) <= 12, "\(message) \(pixel)", sourceLocation: sourceLocation)
        }
    }

    private func assertRect(_ rect: CGRect?, _ expected: CGRect, accuracy: CGFloat = 0.01,
                            sourceLocation: SourceLocation = #_sourceLocation) {
        guard let rect else { Issue.record("no rect", sourceLocation: sourceLocation); return }
        #expect(abs(rect.minX - expected.minX) <= accuracy, sourceLocation: sourceLocation)
        #expect(abs(rect.minY - expected.minY) <= accuracy, sourceLocation: sourceLocation)
        #expect(abs(rect.width - expected.width) <= accuracy, sourceLocation: sourceLocation)
        #expect(abs(rect.height - expected.height) <= accuracy, sourceLocation: sourceLocation)
    }

    private let red: [UInt8] = [255, 0, 0, 255], green: [UInt8] = [0, 255, 0, 255]
    private let blue: [UInt8] = [0, 0, 255, 255], opaqueBlack: [UInt8] = [0, 0, 0, 255]

    // MARK: Parsing

    @Test("testParserKeepsAGlyphsAttributesAndMarksItsPlace") @MainActor func testParserKeepsAGlyphsAttributesAndMarksItsPlace() throws {
        let token = try node(#"<mi>a<mglyph src="img/s.png" alt="t" width="1em" height="2ex" valign="-3px"/>b</mi>"#).children[0]
        #expect(token.text == "a\(marker)b")
        #expect(token.children == [MathMLNode(name: "mglyph", attributes: [
            "src": "img/s.png", "alt": "t", "width": "1em", "height": "2ex", "valign": "-3px",
        ])])

        // Document order, and one marker each.
        let two = try node(#"<mtext><mglyph src="1" alt="one"/> and <mglyph src="2" alt="two"/></mtext>"#).children[0]
        #expect(two.text == "\(marker) and \(marker)")
        #expect(two.children.map { $0.attributes["src"] } == ["1", "2"])

        // Prefixed names resolve as they do on any element.
        let prefixed = try MathMLNode.parse(xml: Data("""
        <m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mo>+<m:mglyph m:src="s" alt="t"/></m:mo></m:math>
        """.utf8)).children[0]
        #expect(prefixed.text == "+\(marker)")
        #expect(prefixed.children == [MathMLNode(name: "mglyph", attributes: ["src": "s", "alt": "t"])])

        // Alignment markers retain their position without changing token text.
        let aligned = try node(#"<mtext>a<malignmark edge="right"/>b</mtext>"#).children[0]
        #expect(aligned.text == "ab")
        #expect(aligned.children == [MathMLNode(name: "malignmark", attributes: ["edge": "right"], tokenTextOffset: 1)])

        // Only a token's own children count, and only an mglyph writes the marker.
        let nested = try node(#"<mtext>a<maction><mglyph src="s"/>c</maction>b&#xFFFC;</mtext>"#).children[0]
        #expect(nested.text == "acb")
        #expect(nested.children == [MathMLNode(name: "maction")])

        // Outside a token an mglyph is an element like any other.
        let row = try node(#"<mrow><mglyph src="s" alt="t"/></mrow>"#).children[0]
        #expect(row.children == [MathMLNode(name: "mglyph", attributes: ["src": "s", "alt": "t"])])
        #expect(row.text == "")
    }

    // MARK: Size

    @Test("testGlyphBoxComesFromWidthHeightAndValign") @MainActor func testGlyphBoxComesFromWidthHeightAndValign() throws {
        let images = provider(["g": quarters(30, 20)])
        func glyph(_ attributes: String, size: CGFloat = 20) throws -> MathBox {
            try box("<mi><mglyph src=\"g\" alt=\"g\" \(attributes)/></mi>", images: images, size: size)
        }
        func assertBox(_ attributes: String, width: CGFloat, ascent: CGFloat, descent: CGFloat = 0, size: CGFloat = 20,
                       sourceLocation: SourceLocation = #_sourceLocation) throws {
            let box = try glyph(attributes, size: size)
            #expect(abs(box.width - width) <= 0.001, Comment(rawValue: attributes), sourceLocation: sourceLocation)
            #expect(abs(box.ascent - ascent) <= 0.001, Comment(rawValue: attributes), sourceLocation: sourceLocation)
            #expect(abs(box.descent - descent) <= 0.001, Comment(rawValue: attributes), sourceLocation: sourceLocation)
            // The image fills the box: `valign` up from the baseline, `height` tall.
            #expect(imageRects(box).count == 1, Comment(rawValue: attributes), sourceLocation: sourceLocation)
            assertRect(imageRects(box).first, CGRect(x: 0, y: -descent, width: width, height: ascent + descent), sourceLocation: sourceLocation)
        }
        // Neither: the image's pixels, as points.
        try assertBox("", width: 30, ascent: 20)
        try assertBox("", width: 30, ascent: 20, size: 40)
        // Both: as given, whatever the image's shape.
        try assertBox(#"width="12px" height="50px""#, width: 12, ascent: 50)
        // One: the other keeps the aspect ratio.
        try assertBox(#"width="15px""#, width: 15, ascent: 10)
        try assertBox(#"height="40px""#, width: 60, ascent: 40)
        // Font-relative units follow the token's font size.
        try assertBox(#"width="3em""#, width: 60, ascent: 40)
        try assertBox(#"width="3em""#, width: 30, ascent: 20, size: 10)
        try assertBox(#"width="3em" height="0.5em""#, width: 60, ascent: 10)
        let ex = try innerBox("<mspace height='1ex'/>").ascent
        #expect(ex > 5)
        try assertBox(#"height="2ex""#, width: 3 * ex, ascent: 2 * ex)
        try assertBox(#"width="9pt""#, width: 12, ascent: 8)
        // Percentages and bare numbers are of the image's own size.
        try assertBox(#"width="50%""#, width: 15, ascent: 10)
        try assertBox(#"height="200%""#, width: 60, ascent: 40)
        try assertBox(#"width="50%" height="150%""#, width: 15, ascent: 30)
        try assertBox(#"width="2""#, width: 60, ascent: 40)
        // A length that does not parse is a missing one.
        try assertBox(#"width="wide" height="tall" valign="middle""#, width: 30, ascent: 20)
        // valign raises the bottom edge above the baseline, or lowers it below.
        try assertBox(#"valign="5px""#, width: 30, ascent: 25, descent: -5)
        try assertBox(#"valign="-8px""#, width: 30, ascent: 12, descent: 8)
        try assertBox(#"valign="-0.5em""#, width: 30, ascent: 10, descent: 10)
        try assertBox(#"valign="-0.5em""#, width: 30, ascent: 0, descent: 20, size: 40)
        try assertBox(#"width="12px" height="50px" valign="-20px""#, width: 12, ascent: 30, descent: 20)
        // Its default is zero, and a percentage or a multiple of zero is zero (MathML 3, 2.1.5.2: "unless
        // otherwise stated, the reference value is the default value", which 3.2.1.2.2 gives as 0ex).
        // So it is of nothing else: not of the image's height, of the line's, or of an em.
        try assertBox(#"valign="-25%""#, width: 30, ascent: 20)
        try assertBox(#"valign="3""#, width: 30, ascent: 20)
        try assertBox(#"valign="150%""#, width: 30, ascent: 20)
        try assertBox(#"valign="-0.5""#, width: 30, ascent: 20)
        try assertBox(#"height="40px" valign="50%""#, width: 60, ascent: 40)
        // Zero with any unit or none comes to the same.
        try assertBox(#"valign="0""#, width: 30, ascent: 20)
        try assertBox(#"valign="0%""#, width: 30, ascent: 20)
        try assertBox(#"valign="0ex""#, width: 30, ascent: 20)

        // A script's glyph is sized by the script's em; an unsized image does not shrink.
        let script = try box(#"<msup><mi>x</mi><mi><mglyph src="g" alt="g" width="1em"/></mi></msup>"#, images: images)
        #expect(abs((imageRects(script).first?.width ?? 0) - (20 * 0.7)) <= 0.01)
        let unsized = try box(#"<msup><mi>x</mi><mi><mglyph src="g" alt="g"/></mi></msup>"#, images: images)
        #expect(imageRects(unsized).first?.size == CGSize(width: 30, height: 20))

        // The public box covers the same extents; a raised image leaves no descent.
        let lowered = try layout(#"<mi><mglyph src="g" alt="g" width="12px" height="50px" valign="-20px"/></mi>"#, images: images)
        #expect([lowered.width, lowered.ascent, lowered.descent] == [12, 30, 20])
        let raised = try layout(#"<mi><mglyph src="g" alt="g" valign="5px"/></mi>"#, images: images)
        #expect([raised.width, raised.ascent, raised.descent] == [30, 25, 0])
    }

    @Test("testGlyphWithoutASizeIsEmpty") @MainActor func testGlyphWithoutASizeIsEmpty() throws {
        let images = provider(["g": quarters(30, 20)])
        for attributes in [#"width="0px""#, #"height="0""#, #"width="-5px""#, #"height="-1em""#, #"width="10px" height="0%""#,
                           #"width="-10px" height="-10px""#] {
            let body = "<mi><mglyph src=\"g\" alt=\"g\" \(attributes)/></mi>"
            let box = try box(body, images: images)
            #expect([box.width, box.ascent, box.descent] == [0, 0, 0], Comment(rawValue: attributes))
            #expect(ink(try layout(body, images: images)) == nil, Comment(rawValue: attributes))
        }
        // It takes no part in its token's extents either.
        let body = #"<mtext>a<mglyph src="g" alt="g" width="0px" height="90px" valign="-40px"/>b</mtext>"#
        let token = try box(body, images: images)
        let a = try box("<mtext>a</mtext>", images: nil), b = try box("<mtext>b</mtext>", images: nil)
        #expect(token.ascent == max(a.ascent, b.ascent))
        #expect(token.descent == max(a.descent, b.descent))
        #expect(abs(token.width - (a.width + b.width)) <= 0.001)
        #expect(imageRects(token).isEmpty)
    }

    @Test("testProviderIntrinsicScaleAndLogicalSize") @MainActor func testProviderIntrinsicScaleAndLogicalSize() throws {
        let image = quarters(40, 20)
        let providers = [
            (MathImageProvider { _ in image }, CGSize(width: 40, height: 20)),
            (MathImageProvider.resolving({ _ in MathImage(image, scale: 2) }), CGSize(width: 20, height: 10)),
            (MathImageProvider.resolving({ _ in MathImage(image, logicalSize: CGSize(width: 12, height: 18)) }),
             CGSize(width: 12, height: 18)),
        ]
        for (images, expected) in providers {
            for body in [#"<mi><mglyph src="g"/></mi>"#, #"<mglyph src="g"/>"#,
                         #"<msup><mi>x</mi><mi><mglyph src="g"/></mi></msup>"#] {
                #expect(imageRects(try box(body, images: images)).first?.size == expected)
            }
            let result = try layout(#"<mi><mglyph src="g" valign="-3px"/></mi>"#, images: images)
            #expect([result.width, result.ascent, result.descent] == [expected.width, expected.height - 3, 3])
        }
    }

    @Test("testMarkupOverridesIntrinsicSizeAndUsesItsAspectRatio") @MainActor func testMarkupOverridesIntrinsicSizeAndUsesItsAspectRatio() throws {
        let image = quarters(40, 20)
        for (images, natural) in [
            (MathImageProvider.resolving({ _ in MathImage(image, scale: 2) }), CGSize(width: 20, height: 10)),
            (MathImageProvider.resolving({ _ in MathImage(image, logicalSize: CGSize(width: 10, height: 20)) }),
             CGSize(width: 10, height: 20)),
        ] {
            let cases: [(String, CGSize)] = [
                (#"width="30px""#, CGSize(width: 30, height: 30 * natural.height / natural.width)),
                (#"height="15px""#, CGSize(width: 15 * natural.width / natural.height, height: 15)),
                (#"width="30px" height="7px""#, CGSize(width: 30, height: 7)),
                (#"width="50%""#, CGSize(width: natural.width / 2, height: natural.height / 2)),
                (#"height="2""#, CGSize(width: natural.width * 2, height: natural.height * 2)),
                (#"width="50%" height="200%""#, CGSize(width: natural.width / 2, height: natural.height * 2)),
                (#"width="bogus" height="15px""#, CGSize(width: 15 * natural.width / natural.height, height: 15)),
                (#"width="0px""#, .zero), (#"height="-1px""#, .zero),
            ]
            for (attributes, expected) in cases {
                let result = try box("<mi><mglyph src=\"g\" \(attributes)/></mi>", images: images)
                if expected == .zero { #expect(imageRects(result).isEmpty, Comment(rawValue: attributes)) }
                else {
                    assertRect(imageRects(result).first, CGRect(origin: .zero, size: expected))
                }
            }
        }
    }

    @Test("testInvalidIntrinsicMetadataFallsBackToPixelDimensions") @MainActor func testInvalidIntrinsicMetadataFallsBackToPixelDimensions() throws {
        let image = quarters(40, 20)
        var resolved = [CGFloat(0), -1, .nan, .infinity, -.infinity, .leastNonzeroMagnitude]
            .map { MathImage(image, scale: $0) }
        for invalid: CGFloat in [0, -1, .nan, .infinity, -.infinity] {
            resolved.append(MathImage(image, logicalSize: CGSize(width: invalid, height: 10)))
            resolved.append(MathImage(image, logicalSize: CGSize(width: 10, height: invalid)))
        }
        for value in resolved {
            #expect(value.logicalSize == CGSize(width: 40, height: 20))
            let images = MathImageProvider.resolving({ _ in value })
            #expect(imageRects(try box(#"<mi><mglyph src="g"/></mi>"#, images: images)).first?.size == CGSize(width: 40, height: 20))
            #expect(imageRects(try box(#"<mi><mglyph src="g" width="12px" height="9px"/></mi>"#,
                                             images: images)).first?.size == CGSize(width: 12, height: 9))
        }
    }

    @Test("testIntrinsicMetadataKeepsDimensionsFiniteAndBounded") @MainActor func testIntrinsicMetadataKeepsDimensionsFiniteAndBounded() throws {
        let image = quarters(4, 2), extent = MathLimits.extent
        for natural in [CGSize(width: 100_000, height: 50_000),
                        CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude / 2),
                        CGSize(width: CGFloat.leastNormalMagnitude, height: CGFloat.leastNormalMagnitude * 2)] {
            let images = MathImageProvider.resolving({ _ in MathImage(image, logicalSize: natural) })
            for attributes in ["", #"width="100px""#, #"height="100px""#, #"width="50%""#] {
                let result = try box("<mi><mglyph src=\"g\" \(attributes)/></mi>", images: images)
                let rect = try #require(imageRects(result).first)
                #expect(rect.width.isFinite && rect.height.isFinite)
                #expect(max(rect.width, rect.height) <= extent)
                #expect(abs((rect.width / rect.height) - (natural.width / natural.height)) <= 1e-9)
            }
        }
        // An unrepresentably thin aspect ratio produces no nonfinite drawing commands.
        let extreme = MathImageProvider.resolving({ _ in
            MathImage(image, logicalSize: CGSize(width: CGFloat.leastNonzeroMagnitude,
                                                height: CGFloat.greatestFiniteMagnitude))
        })
        for attributes in ["", #"width="10px""#, #"height="10px""#] {
            let result = try layout("<mi><mglyph src=\"g\" \(attributes)/></mi>", images: extreme)
            #expect(result.width.isFinite && result.ascent.isFinite && result.descent.isFinite)
            #expect(max(result.width, result.ascent) <= extent)
        }
    }

    @Test("testIntrinsicMetadataPreservesPixelsMasksAndBackgrounds") @MainActor func testIntrinsicMetadataPreservesPixelsMasksAndBackgrounds() throws {
        let image = quarters(40, 20)
        let images = MathImageProvider.resolving({ _ in MathImage(image, scale: 2) })
        let result = try layout(#"<mi><mglyph src="g" valign="-2px"/></mi>"#, images: images)
        assertRect(ink(result), CGRect(x: 0, y: -2, width: 20, height: 10), accuracy: 0.5)
        let pixel = render(result)
        assertColor(pixel(5, 5), red); assertColor(pixel(15, 5), green)
        assertColor(pixel(5, 0), blue); assertColor(pixel(15, 0), opaqueBlack)

        let stencil = mask(40, 20)
        let masks = MathImageProvider.resolving({ _ in MathImage(stencil, logicalSize: CGSize(width: 20, height: 10)) })
        let body = ##"<mi mathcolor="#ff0000"><mglyph src="m" mathcolor="blue" mathbackground="#0000ff"/></mi>"##
        let drawn = try box(body, images: masks)
        #expect(fills(drawn).first?.rect == CGRect(x: 0, y: 0, width: 20, height: 10))
        let painted = render(try layout(body, images: masks))
        assertColor(painted(5, 5), red); assertColor(painted(15, 5), blue)
    }

    @Test("testMetadataProviderIsCachedPerSourceIncludingMissingImages") @MainActor func testMetadataProviderIsCachedPerSourceIncludingMissingImages() throws {
        let image = quarters(40, 20), asked = Recorder()
        let images = MathImageProvider.resolving({ source in
            asked.add(source)
            switch source {
            case "a": return MathImage(image, scale: 2)
            case "b": return MathImage(image, logicalSize: CGSize(width: 10, height: 20))
            default: return nil
            }
        })
        let body = #"<mtext><mglyph src="a"/><mglyph src="a" width="40px"/><mglyph src="b"/><mglyph src="missing" alt="z"/><mglyph src="missing" alt="z"/></mtext>"#
        #expect(imageRects(try box(body, images: images)).map(\.size) == [CGSize(width: 20, height: 10), CGSize(width: 40, height: 20), CGSize(width: 10, height: 20)])
        #expect(asked.values.sorted() == ["a", "b", "missing"])
        let fallback = MathImageProvider.resolving({ _ in nil })
        #expect(try layout(#"<mtext><mglyph src="missing" alt="z"/></mtext>"#, images: fallback).width == layout("<mtext>z</mtext>", images: nil).width)
        #expect(images == images)
        #expect(images != fallback)
    }

    // MARK: Drawing

    @Test("testImageIsDrawnUprightInItsBox") @MainActor func testImageIsDrawnUprightInItsBox() throws {
        let image = quarters(20, 40)
        // What "upright" means here: a bitmap's first row is its top, and this one's starts red.
        let bytes = try #require(image.dataProvider?.data as Data?)
        #expect(Array(bytes.prefix(4)) == red)
        #expect(Array(bytes.suffix(4)) == opaqueBlack)

        let body = #"<mi><mglyph src="g" alt="g"/></mi>"#
        let drawn = try layout(body, images: provider(["g": image]))
        assertRect(ink(drawn), CGRect(x: 0, y: 0, width: 20, height: 40), accuracy: 0.5)
        var pixel = render(drawn)
        assertColor(pixel(5, 30), red, "top left")
        assertColor(pixel(15, 30), green, "top right")
        assertColor(pixel(5, 10), blue, "bottom left")
        assertColor(pixel(15, 10), opaqueBlack, "bottom right")
        assertColor(pixel(-2, 20), [0, 0, 0, 0], "outside")

        // Without the provider the same markup draws its alt text: other ink, and none of it colored.
        let fallback = try layout(body, images: nil)
        #expect(ink(fallback) != ink(drawn))
        #expect(try fallback.width == layout("<mtext>g</mtext>").width)
        pixel = render(fallback)
        for x in stride(from: CGFloat(0), to: fallback.width, by: 1) {
            for y in stride(from: -fallback.descent, to: fallback.ascent, by: 1) {
                let color = pixel(x, y)
                #expect(color[0] == 0); #expect(color[1] == 0); #expect(color[2] == 0)
            }
        }

        // Stretched and lowered, each quarter is still in its corner of the box.
        let scaled = try layout(#"<mi><mglyph src="g" alt="g" width="60px" height="30px" valign="-10px"/></mi>"#,
                                images: provider(["g": image]))
        assertRect(ink(scaled), CGRect(x: 0, y: -10, width: 60, height: 30), accuracy: 0.5)
        pixel = render(scaled)
        assertColor(pixel(15, 12), red, "top left")
        assertColor(pixel(45, 12), green, "top right")
        assertColor(pixel(15, -3), blue, "bottom left")
        assertColor(pixel(45, -3), opaqueBlack, "bottom right")

        // Beside text, at the baseline origin the host asked for.
        let beside = try layout(#"<mtext>a<mglyph src="g" alt="g" width="10px" height="20px"/></mtext>"#,
                                images: provider(["g": image]))
        let a = try layout("<mtext>a</mtext>").width
        #expect(abs(beside.width - (a + 10)) <= 0.001)
        pixel = render(beside)
        assertColor(pixel(a + 2.5, 15), red, "top left")
        assertColor(pixel(a + 7.5, 5), opaqueBlack, "bottom right")
    }

    @Test("testBackgroundShowsThroughATransparentImage") @MainActor func testBackgroundShowsThroughATransparentImage() throws {
        let images = provider(["clear": bitmap(10, 10).makeImage()!])
        // In a token, and at row level where the element itself must not paint it a second time.
        for body in [##"<mi><mglyph src="clear" alt="c" mathbackground="#ff000080" mathcolor="blue"/></mi>"##,
                     ##"<mglyph src="clear" alt="c" mathbackground="#ff000080" mathcolor="blue"/>"##] {
            let drawn = try layout(body, images: images)
            assertRect(ink(drawn), CGRect(x: 0, y: 0, width: 10, height: 10), accuracy: 0.5)
            assertColor(render(drawn)(5, 5), [128, 0, 0, 128], body)
        }
        #expect(ink(try layout(#"<mi><mglyph src="clear" alt="c"/></mi>"#, images: images)) == nil)
    }

    /// An image mask is drawn in its token's color, as the text beside it is: `mathcolor` is "the
    /// foreground color to use when drawing ... the content for token elements" (MathML 3, 3.1.10).
    @Test("testAnImageMaskIsDrawnInItsTokensColor") @MainActor func testAnImageMaskIsDrawnInItsTokensColor() throws {
        let images = provider(["m": mask(10, 10), "g": quarters(10, 10)])
        #expect(mask(10, 10).isMask)
        let clear: [UInt8] = [0, 0, 0, 0]
        /// The color where the mask paints and where it does not.
        func halves(_ body: String, _ message: String = "") throws -> (painted: [UInt8], unpainted: [UInt8]) {
            let x = try #require(imageRects(try box(body, images: images)).first?.minX, Comment(rawValue: message))
            let pixel = render(try layout(body, images: images))
            return (pixel(x + 2.5, 5), pixel(x + 7.5, 5))
        }
        let glyph = #"<mglyph src="m" alt="m"/>"#
        // The style's color, with nothing to say otherwise.
        var drawn = try halves("<mi>\(glyph)</mi>")
        assertColor(drawn.painted, opaqueBlack)
        assertColor(drawn.unpainted, clear)
        // Its token's mathcolor, in a token of any kind, and at row level the color of what it stands in.
        for body in [##"<mi mathcolor="#ff0000">\##(glyph)</mi>"##, ##"<mo mathcolor="#ff0000">\##(glyph)</mo>"##,
                     ##"<mtext mathcolor="#ff0000">a\##(glyph)b</mtext>"##, ##"<mstyle mathcolor="#ff0000">\##(glyph)</mstyle>"##] {
            drawn = try halves(body, body)
            assertColor(drawn.painted, red, body)
            assertColor(drawn.unpainted, clear, body)
        }
        // Not the color of what happened to be drawn before it: other text, or its own background.
        drawn = try halves(##"<mtext mathcolor="#0000ff">x</mtext><mtext mathcolor="#ff0000">\##(glyph)</mtext>"##)
        assertColor(drawn.painted, red, "after blue text")
        drawn = try halves(##"<mi mathcolor="#ff0000"><mglyph src="m" alt="m" mathbackground="#0000ff"/></mi>"##)
        assertColor(drawn.painted, red, "on its background")
        assertColor(drawn.unpainted, blue, "its background")
        drawn = try halves(##"<mrow mathbackground="#00ff00"><mi>\##(glyph)</mi></mrow>"##)
        assertColor(drawn.painted, opaqueBlack, "on a row's background")
        // Nor its own mathcolor, which "has no effect" (3.2.1.2.2).
        drawn = try halves(##"<mi mathcolor="#ff0000"><mglyph src="m" alt="m" mathcolor="#0000ff"/></mi>"##)
        assertColor(drawn.painted, red, "its own mathcolor")
        // An image with colors of its own keeps them, whatever its token's.
        let pixel = render(try layout(##"<mi mathcolor="#ff0000"><mglyph src="g" alt="g"/></mi>"##, images: images))
        assertColor(pixel(7.5, 7.5), green, "top right")
        assertColor(pixel(2.5, 2.5), blue, "bottom left")
        assertColor(pixel(7.5, 2.5), opaqueBlack, "bottom right")
    }

    /// MathML 3, 3.1.10: `mathbackground` fills "the bounding box of the element". Without its
    /// image that is the box of the `alt` drawn for it.
    @Test("testBackgroundIsPaintedBehindTheAltText") @MainActor func testBackgroundIsPaintedBehindTheAltText() throws {
        let half = CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 128.0 / 255)
        let glyph = ##"<mglyph src="s" alt="L" mathbackground="#ff000080"/>"##
        let alt = try box("<mtext>L</mtext>", images: nil)
        // In a token, in an operator, and at row level where the element itself must not paint it a second time.
        for body in ["<mi>\(glyph)</mi>", "<mo>\(glyph)</mo>", glyph] {
            for images in [nil, MathImageProvider { _ in nil }] {
                let fallback = try box(body, images: images)
                #expect(fallback.width == alt.width, Comment(rawValue: body))
                #expect(fills(fallback).map(\.color) == [half], Comment(rawValue: body))
                assertRect(fills(fallback).first?.rect, CGRect(x: 0, y: -alt.descent, width: alt.width, height: alt.height))
                let drawn = try layout(body, images: images)
                let pixel = render(drawn)
                // An L leaves the top right of its box empty, and nothing is painted above the box.
                assertColor(pixel(alt.width - 1.5, alt.ascent - 1.5), [128, 0, 0, 128], body)
                assertColor(pixel(alt.width - 1.5, alt.ascent + 1.5), [0, 0, 0, 0], body)
                // The letter is drawn over the background, not under it.
                let row = stride(from: CGFloat(0.5), to: alt.width, by: 1).map { pixel($0, alt.ascent / 2) }
                #expect(row.contains { $0[0] < 64 && $0[3] > 200 }, Comment(rawValue: body))
            }
        }
        #expect(fills(try box(#"<mi><mglyph src="s" alt="L"/></mi>"#, images: nil)).isEmpty)

        // Among text, behind the alt alone, and the text keeps its place.
        func part(_ body: String) throws -> MathBox { try box(body, images: nil) }
        let a = try part("<mtext>a</mtext>"), braid = try part("<mtext>braid</mtext>"), b = try part("<mtext>b</mtext>")
        let among = try part(##"<mtext>a<mglyph src="s" alt="braid" mathbackground="#00ff00"/>b</mtext>"##)
        #expect(abs(among.width - (a.width + braid.width + b.width)) <= 0.001)
        #expect(fills(among).count == 1)
        assertRect(fills(among).first?.rect, CGRect(x: a.width, y: -braid.descent, width: braid.width, height: braid.height))
        #expect(glyphRuns(among).count == 3)
        // Behind U+25AF when there is no alt.
        let missing = try part("<mtext>\u{25AF}</mtext>")
        for attributes in ["", #"alt="""#, #"alt="  ""#] {
            let empty = try part("<mi><mglyph \(attributes) mathbackground=\"#00ff00\"/></mi>")
            #expect(empty.width == missing.width, Comment(rawValue: attributes))
            assertRect(fills(empty).first?.rect, CGRect(x: 0, y: -missing.descent, width: missing.width, height: missing.height))
        }
        // The alt is still drawn as its token's text is: in its variant, size and color.
        let styled = ##"<mtext mathvariant="bold" mathsize="2em" mathcolor="#0000ff">@</mtext>"##
        let plain = try part(styled.replacingOccurrences(of: "@", with: "b"))
        let onGreen = try part(styled.replacingOccurrences(of: "@", with: ##"<mglyph alt="b" mathbackground="#00ff00"/>"##))
        #expect(onGreen.width == plain.width)
        #expect(glyphRuns(onGreen).map(\.glyphs) == glyphRuns(plain).map(\.glyphs))
        #expect(glyphRuns(onGreen).map(\.color) == [CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)])
        assertRect(fills(onGreen).first?.rect, CGRect(x: 0, y: -plain.descent, width: plain.width, height: plain.height))
        // The token's own background is behind all of it, and painted first.
        let both = try part(##"<mtext mathbackground="#0000ff">a<mglyph alt="braid" mathbackground="#00ff00"/></mtext>"##)
        #expect(fills(both).map(\.color) == [CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1),
                                                  CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1)])
        #expect(abs((fills(both).first?.rect.width ?? 0) - (a.width + braid.width)) <= 0.001)
        #expect(abs((fills(both).last?.rect.minX ?? 0) - a.width) <= 0.001)
        // A color that does not parse is no background, nor is the default: the alt stays part of the text.
        for color in ["greenish", "transparent", "#00ff0000"] {
            let none = try part("<mtext>a<mglyph alt=\"braid\" mathbackground=\"\(color)\"/>b</mtext>")
            #expect(fills(none).isEmpty, Comment(rawValue: color))
            #expect(glyphRuns(none).count == 1, Comment(rawValue: color))
            #expect(try none.width == part("<mtext>abraidb</mtext>").width, Comment(rawValue: color))
        }

        // An alt on a background counts against the text bound like any other, across tokens.
        func long(_ units: Int) -> MathMLNode {
            MathMLNode(name: "mi", children: [MathMLNode(name: "mglyph", attributes: [
                "alt": String(repeating: "a", count: units), "mathbackground": "red",
            ])])
        }
        #expect(throws: Never.self) { try box(MathMLNode(name: "mrow", children: [long(100), long(100)]), images: nil) }
        let each = MathLimits.textLength / 2 + 1
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try box(MathMLNode(name: "mrow", children: [long(each), long(each)]), images: nil) }
    }

    // MARK: The provider

    @Test("testProviderIsAskedOncePerSource") @MainActor func testProviderIsAskedOncePerSource() throws {
        let image = quarters(4, 4)
        let asked = Recorder()
        let images = MathImageProvider { source in
            asked.add(source)
            return source.hasPrefix("missing") ? nil : image
        }
        let body = """
        <mi><mglyph src="a.png" alt="a"/></mi><mo><mglyph src="a.png" alt="a"/></mo><mglyph src="a.png" alt="a"/>\
        <mtext><mglyph src="../img/b c.png?x=1#y" alt="b"/><mglyph src="missing" alt="m"/><mglyph src="missing" alt="m"/></mtext>\
        <mi><mglyph alt="no source"/></mi><mi><mglyph src="" alt="empty"/></mi>\
        <mi><mglyph fontfamily="my-braid-font" index="2" alt="23braid"/></mi>
        """
        _ = try layout(body, images: images)
        // Once each, found or not, with the source as written; never without one.
        #expect(asked.values.sorted() == ["../img/b c.png?x=1#y", "a.png", "missing"])
        // Once per layout: another layout asks again.
        _ = try layout(body, images: images)
        #expect(asked.values.count == 6)
    }

    @Test("testStyleEqualityFollowsTheProvider") @MainActor func testStyleEqualityFollowsTheProvider() {
        let image = quarters(2, 2)
        let images = MathImageProvider { _ in image }
        let copy = images
        let other = MathImageProvider { _ in image }
        #expect(images == copy)
        #expect(images != other, "closures cannot be compared, so only a copy is equal")
        func style(_ provider: MathImageProvider?) -> MathStyle { MathStyle(fontSize: 17, color: black, imageProvider: provider) }
        #expect(style(images) == style(images))
        #expect(style(images) == style(copy))
        #expect(style(images) != style(other))
        #expect(style(images) != style(nil))
        #expect(style(nil) == MathStyle(fontSize: 17, color: black), "no provider by default")
        var changed = style(nil)
        changed.imageProvider = copy
        #expect(changed == style(images))
    }

    @Test("testLayoutWithImagesIsThreadSafe") @MainActor func testLayoutWithImagesIsThreadSafe() throws {
        let image = quarters(20, 40)
        let images = MathImageProvider { $0 == "g" ? image : nil }
        let parsed = try node(#"<mi>x</mi><mo>=</mo><mi><mglyph src="g" alt="g" width="1em"/></mi><mo>+</mo><mglyph src="h" alt="h"/>"#)
        let style = MathStyle(fontSize: 19, color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1), imageProvider: images)
        let reference = try MathLayout(parsed, style: style)
        let expected = drawing(reference)
        #expect(expected.contains { $0 != 0 })
        let failures = Recorder()
        DispatchQueue.concurrentPerform(iterations: 32) { index in
            // Half lay out afresh, half draw the one layout from many threads.
            let layout = index % 2 == 0 ? try? MathLayout(parsed, style: style) : reference
            guard let layout, layout.width == reference.width, layout.ascent == reference.ascent,
                  drawing(layout) == expected else { return failures.add("\(index)") }
        }
        #expect(failures.values == [])
    }

    // MARK: Fallback

    @Test("testFallsBackToAltTextWithoutAnImage") @MainActor func testFallsBackToAltTextWithoutAnImage() throws {
        let none = MathImageProvider { _ in nil }
        let width = { (body: String) in try self.layout(body).width }
        for images in [nil, none] {
            // The alt text is part of the token's text: shaped with it, at the same width.
            #expect(try layout(#"<mtext>a<mglyph src="s" alt="braid"/>b</mtext>"#, images: images).width == width("<mtext>abraidb</mtext>"))
            #expect(try layout(#"<mi><mglyph src="s" alt="2 3 braid"/></mi>"#, images: images).width == width("<mtext>2 3 braid</mtext>"))
            #expect(try layout(#"<mn>1<mglyph src="s" alt="0"/></mn>"#, images: images).width == width("<mn>10</mn>"))
            #expect(try layout(#"<ms><mglyph src="s" alt="x"/></ms>"#, images: images).width == width("<ms>x</ms>"))
            #expect(ink(try layout(#"<mi><mglyph src="s" alt="braid"/></mi>"#, images: images)) != nil)
        }
        // In the token's style: its variant, size and color.
        #expect(try width(#"<mtext mathvariant="bold">a<mglyph src="s" alt="b"/></mtext>"#) == width(#"<mtext mathvariant="bold">ab</mtext>"#))
        #expect(try width(#"<mtext mathvariant="bold"><mglyph src="s" alt="b"/></mtext>"#) != width(#"<mtext><mglyph src="s" alt="b"/></mtext>"#))
        #expect(try abs(width(#"<mtext mathsize="2em"><mglyph src="s" alt="b"/></mtext>"#) - (2 * (try width("<mtext>b</mtext>")))) <= 0.01)
        let colored = try box(##"<mtext mathcolor="#ff0000"><mglyph src="s" alt="b" mathcolor="#0000ff"/></mtext>"##, images: nil)
        #expect(glyphRuns(colored).map(\.color) == [CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)])
        // An mi of one glyph is not a single-letter identifier: its alt stays upright.
        #expect(try width(#"<mi><mglyph src="s" alt="x"/></mi>"#) == width(#"<mi mathvariant="normal">x</mi>"#))
        #expect(try width(#"<mi><mglyph src="s" alt="x"/></mi>"#) != width("<mi>x</mi>"))
        #expect(try width(#"<mi mathvariant="italic"><mglyph src="s" alt="x"/></mi>"#) == width("<mi>x</mi>"))
        // The alt is normalized like token text.
        #expect(try width("<mi><mglyph src=\"s\" alt=\"  2 \t 3  \"/></mi>") == width("<mtext>2 3</mtext>"))
        // An unavailable MathML 2 font uses alt even with an image provider.
        let some = provider(["s": quarters(4, 4)])
        #expect(try layout(#"<mi><mglyph fontfamily="my-braid-font" index="2" alt="23braid"/></mi>"#, images: some).width == width("<mtext>23braid</mtext>"))
    }

    /// MathML 3, 3.2.1.2.2: on an `mglyph` "mathcolor has no effect". 3.2.1.2.4: the `mathvariant`
    /// and `mathsize` that MathML 2 let it carry "have no effect in any case". It is styled by where
    /// it stands, as a character is.
    @Test("testStyleAttributesOnTheGlyphItselfHaveNoEffect") @MainActor func testStyleAttributesOnTheGlyphItselfHaveNoEffect() throws {
        let images = provider(["g": quarters(30, 20)])
        func glyph(_ attributes: String) -> String { "<mglyph src=\"g\" alt=\"b\" width=\"1em\" \(attributes)/>" }
        // In a token, in an operator, and at row level, where the glyph is laid out in its parent's style.
        let places: [(String) -> String] = [{ "<mi>\($0)</mi>" }, { "<mo>\($0)</mo>" }, { $0 }, { "<mrow><mi>a</mi>\($0)</mrow>" }]
        // MathML 3's names, and the deprecated ones that say the same on other elements.
        for style in [##"mathcolor="#0000ff" mathsize="3em" mathvariant="bold""##,
                      ##"color="#0000ff" fontsize="3em" fontweight="bold" fontstyle="italic""##] {
            for place in places {
                // The image is an em of its token wide, not of its own mathsize.
                let image = try box(place(glyph(style)), images: images)
                #expect(imageRects(image) == imageRects(try box(place(glyph("")), images: images)), Comment(rawValue: place(style)))
                #expect(imageRects(image).first?.width == 20, Comment(rawValue: place(style)))
                // The alt is the same letter, as large and of the same color as without them.
                let styled = try box(place(glyph(style)), images: nil), plain = try box(place(glyph("")), images: nil)
                #expect(styled.width == plain.width, Comment(rawValue: place(style)))
                #expect(styled.ascent == plain.ascent, Comment(rawValue: place(style)))
                #expect(glyphRuns(styled).map(\.glyphs) == glyphRuns(plain).map(\.glyphs), Comment(rawValue: place(style)))
                #expect(Set(glyphRuns(styled).map(\.color)) == [black], Comment(rawValue: place(style)))
                #expect(fills(styled).isEmpty, Comment(rawValue: place(style)))
            }
        }
        // The same attributes where it stands do style it: on its token, or around it at row level.
        let outer = ##"mathcolor="#ff0000" mathsize="2em" mathvariant="bold""##
        let inner = glyph(##"mathcolor="#0000ff" mathsize="3em" mathvariant="italic""##)
        let bold = try box("<mtext \(outer)>b</mtext>", images: nil)
        #expect(try bold.width != box("<mtext>b</mtext>", images: nil).width)
        for body in ["<mtext \(outer)>\(inner)</mtext>", "<mstyle \(outer)>\(inner)</mstyle>"] {
            let alt = try box(body, images: nil)
            #expect(alt.width == bold.width, Comment(rawValue: body))
            #expect(glyphRuns(alt).map(\.glyphs) == glyphRuns(bold).map(\.glyphs), Comment(rawValue: body))
            #expect(glyphRuns(alt).map(\.color) == [CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)], Comment(rawValue: body))
            #expect(imageRects(try box(body, images: images)).first?.width == 40, Comment(rawValue: body))
        }
    }

    @Test("testGlyphWithoutAltDrawsAWhiteRectangle") @MainActor func testGlyphWithoutAltDrawsAWhiteRectangle() throws {
        let rectangle = try layout("<mtext>\u{25AF}</mtext>")
        #expect(rectangle.width > 0)
        for body in [#"<mi><mglyph src="s"/></mi>"#, #"<mi><mglyph src="s" alt=""/></mi>"#, #"<mi><mglyph src="s" alt="  "/></mi>"#,
                     "<mi><mglyph/></mi>", "<mglyph/>", "<mi><mglyph alt=\"\u{FFFC}\"/></mi>"] {
            for images in [nil, MathImageProvider { _ in nil }] {
                let fallback = try layout(body, images: images)
                #expect(fallback.width == rectangle.width, Comment(rawValue: body))
                #expect(ink(fallback) == ink(rectangle), Comment(rawValue: body))
            }
        }
        #expect(try layout(#"<mtext>a<mglyph src="s"/>b</mtext>"#).width == layout("<mtext>a\u{25AF}b</mtext>").width)
    }

    // MARK: Placement

    @Test("testTextAndGlyphsKeepTheirOrder") @MainActor func testTextAndGlyphsKeepTheirOrder() throws {
        let images = provider(["g": quarters(10, 10), "h": quarters(6, 30)])
        func textWidth(_ text: String) throws -> CGFloat { try box("<mtext>\(text)</mtext>", images: nil).width }
        let a = try textWidth("a"), bc = try textWidth("bc")

        let mixed = try box(#"<mtext>a<mglyph src="g" alt="g"/>bc<mglyph src="h" alt="h"/></mtext>"#, images: images)
        #expect(abs(mixed.width - (a + 10 + bc + 6)) <= 0.001)
        #expect(imageRects(mixed) == [CGRect(x: a, y: 0, width: 10, height: 10),
                                           CGRect(x: a + 10 + bc, y: 0, width: 6, height: 30)])
        // The extents of the tallest and the deepest part.
        let letters = try box("<mtext>abc</mtext>", images: nil)
        #expect(letters.ascent < 30)
        #expect(mixed.ascent == 30)
        #expect(mixed.descent == letters.descent)
        #expect(letters.descent > 0)

        let leading = try box(#"<mi><mglyph src="h" alt="h"/><mglyph src="g" alt="g"/>bc</mi>"#, images: images)
        #expect(imageRects(leading).map(\.minX) == [0, 6])
        #expect(abs(leading.width - (16 + bc)) <= 0.001)

        // An image and an alt text in one token, each where its mglyph stands.
        let half = provider(["g": quarters(10, 10)])
        let partly = try box(#"<mtext>a<mglyph src="h" alt="H"/>b<mglyph src="g" alt="g"/>c</mtext>"#, images: half)
        let before = try textWidth("aHb")
        #expect(imageRects(partly) == [CGRect(x: before, y: 0, width: 10, height: 10)])
        #expect(abs(partly.width - (before + 10 + (try textWidth("c")))) <= 0.001)

        // Whitespace collapses around a glyph as around a character, and is trimmed outside it.
        let spaced = try box("<mi>  a  <mglyph src=\"g\" alt=\"g\"/>\n b </mi>", images: images)
        #expect(imageRects(spaced).map(\.minX) == [try textWidth("a ")])
        #expect(abs(spaced.width - ((try textWidth("a ")) + 10 + (try textWidth(" b")))) <= 0.001)
        let alone = try box("<mi>\n  <mglyph src=\"g\" alt=\"g\"/>\n</mi>", images: images)
        #expect([alone.width, alone.ascent, alone.descent] == [10, 10, 0])
        // As it is around text alone: an indented identifier is still one letter, and an operator itself.
        #expect(try box("<mi>\n  x\n</mi>", images: nil).width == box("<mi>x</mi>", images: nil).width)
        #expect(try box("<mi>a</mi><mo>\n  +\n</mo><mi>b</mi>", images: nil).width == box("<mi>a</mi><mo>+</mo><mi>b</mi>", images: nil).width)

        // The pixels agree: red (the image's top left) starts where "a" ends.
        let drawn = try layout(#"<mtext>a<mglyph src="g" alt="g"/>bc</mtext>"#, images: images)
        let pixel = render(drawn)
        assertColor(pixel(a + 2, 7), red)
        assertColor(pixel(a + 8, 7), green)
    }

    @Test("testHandBuiltNodesNeedNoMarkers") @MainActor func testHandBuiltNodesNeedNoMarkers() throws {
        let images = provider(["g": quarters(10, 10), "h": quarters(6, 30)])
        let g = MathMLNode(name: "mglyph", attributes: ["src": "g", "alt": "g"])
        let h = MathMLNode(name: "mglyph", attributes: ["src": "h", "alt": "h"])
        func textWidth(_ text: String) throws -> CGFloat { try box(MathMLNode(name: "mtext", text: text), images: nil).width }
        let ab = try textWidth("ab"), a = try textWidth("a"), b = try textWidth("b")

        // No marker at all: the glyphs follow the text, in order.
        let alone = try box(MathMLNode(name: "mi", children: [g]), images: images)
        #expect(imageRects(alone) == [CGRect(x: 0, y: 0, width: 10, height: 10)])
        #expect(alone.width == 10)
        let after = try box(MathMLNode(name: "mtext", children: [g, h], text: "ab"), images: images)
        #expect(imageRects(after).map(\.minX) == [ab, ab + 10])
        #expect(imageRects(after).map(\.width) == [10, 6])
        #expect(abs(after.width - (ab + 16)) <= 0.001)

        // Fewer markers than glyphs: the marked ones in place, the rest after.
        let some = try box(MathMLNode(name: "mtext", children: [g, h], text: "a\(marker)b"), images: images)
        #expect(imageRects(some).map(\.minX) == [a, a + 10 + b])
        #expect(imageRects(some).map(\.width) == [10, 6])

        // The same without a provider, as text.
        #expect(try box(MathMLNode(name: "mtext", children: [g, h], text: "ab"), images: nil).width == textWidth("abgh"))
        #expect(try box(MathMLNode(name: "ms", children: [g], text: "ab"), images: nil).width == box(MathMLNode(name: "ms", text: "abg"), images: nil).width, "inside the quotes")
        #expect(try box(MathMLNode(name: "mo", children: [g], text: "a"), images: nil).width == textWidth("ag"))

        // A marker with no glyph left for it draws nothing.
        #expect(try box(MathMLNode(name: "mtext", text: "a\(marker)b"), images: images).width == ab)
        #expect(try box(MathMLNode(name: "mtext", text: "a \(marker) b"), images: images).width == textWidth("a b"))
        let stray = try box(MathMLNode(name: "mi", text: marker), images: images)
        #expect(stray.width == 0)
        #expect(stray.items.isEmpty)
        #expect(try box(MathMLNode(name: "mi", text: "x\(marker)"), images: images).width == box(MathMLNode(name: "mi", text: "x"), images: images).width, "still a single-letter identifier")
        #expect(try box(MathMLNode(name: "mo", text: "+\(marker)"), images: images).width == box(MathMLNode(name: "mo", text: "+"), images: images).width)
        let extra = try box(MathMLNode(name: "mtext", children: [g], text: "\(marker)a\(marker)"), images: images)
        #expect(imageRects(extra).map(\.minX) == [0])
        #expect(abs(extra.width - (10 + a)) <= 0.001)
        // Nor does one in an attribute that is drawn.
        let quoted = MathMLNode(name: "ms", attributes: ["lquote": "\(marker)<", "rquote": ">"], children: [g], text: "a")
        #expect(imageRects(try box(quoted, images: images)).map(\.minX) == [try textWidth("<a")])
    }

    @Test("testGlyphsInNumbersAndOperators") @MainActor func testGlyphsInNumbersAndOperators() throws {
        let images = provider(["g": quarters(10, 10)])
        let sized = #"<mglyph src="g" alt="+"/>"#
        func width(_ body: String) throws -> CGFloat { try box(body, images: images).width }
        #expect(try abs(width("<mn>1\(sized)2</mn>") - ((try width("<mn>1</mn>")) + 10 + (try width("<mn>2</mn>")))) <= 0.001)
        #expect(try abs(width("<ms>\(sized)</ms>") - (10 + 2 * (try width("<mtext>\"</mtext>")))) <= 0.001)

        // An mo of only an image is an operator the dictionary does not know: a thick space each side.
        let em: CGFloat = 20
        let operands = try width("<mi>a</mi>") + width("<mi>b</mi>")
        let unknown = try box(node("<mo>\(sized)</mo>").children[0], images: images)
        #expect(unknown.width == 10)
        #expect(try abs(width("<mi>a</mi><mo>\(sized)</mo><mi>b</mi>") - (operands + 10 + 2 * em * 5 / 18)) <= 0.001)
        // Its alt is a description, not the operator's name: drawn, but not looked up.
        let plus = try box("<mo>+</mo>", images: nil).width
        #expect(try abs(box("<mi>a</mi><mo>\(sized)</mo><mi>b</mi>", images: nil).width - (operands + (try box("<mtext>+</mtext>", images: nil).width) + 2 * em * 5 / 18)) <= 0.001)
        // Text beside the image does name one, and keeps that operator's properties.
        #expect(try abs(width("<mi>a</mi><mo>+\(sized)</mo><mi>b</mi>") - (operands + (try box("<mtext>+</mtext>", images: nil).width) + 10 + 2 * em * 4 / 18)) <= 0.001)
        #expect(try abs(width("<mi>a</mi><mo>=</mo><mo form='infix'>+\(sized)</mo><mi>b</mi>") - 10
            - width("<mi>a</mi><mo>=</mo><mo form='infix'>+</mo><mi>b</mi>")) <= 0.001, "a sign after a relation, with the image or not")
        #expect(try abs(width("<mi>a</mi><mo>+</mo><mi>b</mi>") - (operands + plus + 2 * em * 4 / 18)) <= 0.001)
        // An invisible operator beside an image still shows the image.
        #expect(try width("<mo>\u{2062}\(sized)</mo>") == 10)
        // The image keeps its author's size: not stretched as a fence, nor enlarged as a large operator.
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        let fence = try box("<mrow><mo>(\(sized)</mo>\(tall)<mo>)</mo></mrow>", images: images)
        #expect(imageRects(fence).map(\.size) == [CGSize(width: 10, height: 10)])
        #expect(imageRects(fence).first?.minY == 0)
        let large = try MathLayout(node("<mo>∑\(sized)</mo>", display: true),
                                   style: MathStyle(fontSize: 20, color: black, imageProvider: images))
        #expect(abs(height(large) - height(try layout("<mo>∑</mo>"))) <= 0.01, "the text-style sum beside it")
        #expect(height(large) < height(try layout("<mo>∑</mo>", display: true)))
        // Space-like or not as its token is.
        #expect(try signFollows("<mtext>\(sized)</mtext>", images: images))
        #expect(try !signFollows("<mi>\(sized)</mi>", images: images))
    }

    /// An `mo`'s hyphen-minus is drawn as the minus sign, and its apostrophe as the prime
    /// (`operatorText`): beside an `mglyph` as alone.
    @Test("testAnOperatorsTextIsDrawnTheSameBesideAGlyph") @MainActor func testAnOperatorsTextIsDrawnTheSameBesideAGlyph() throws {
        let images = provider(["g": quarters(10, 10)])
        let glyph = #"<mglyph src="g" alt="g"/>"#
        func glyphs(_ box: MathBox) -> [[CGGlyph]] { glyphRuns(box).map(\.glyphs) }
        func text(_ string: String) throws -> MathBox { try box("<mtext>\(string)</mtext>", images: nil) }
        for (typed, drawn) in [("-", "\u{2212}"), ("'", "\u{2032}")] {
            let expected = try text(drawn)
            #expect(glyphs(expected) != glyphs(try text(typed)), "the font has both")
            // Before the glyph and after it, indented, and in a tree a host built without markers.
            let operators = [
                try node("<mo>\(typed)\(glyph)</mo>"), try node("<mo>\(glyph)\(typed)</mo>"), try node("<mo>\n  \(typed)\(glyph)\n</mo>"),
                MathMLNode(name: "mo", children: [MathMLNode(name: "mglyph", attributes: ["src": "g", "alt": "g"])], text: typed),
            ]
            for (index, node) in operators.enumerated() {
                let beside = try box(node, images: images)
                #expect(glyphs(beside) == glyphs(expected), "\(typed) \(index)")
                #expect(abs(beside.width - (expected.width + 10)) <= 0.001, "\(typed) \(index)")
                #expect(imageRects(beside).map(\.minX) == [index == 1 ? 0 : expected.width], "\(typed) \(index)")
            }
            // Beside an alt it is the same, and the alt is drawn as written: it names no operator.
            #expect(glyphs(try box(#"<mo>\#(typed)<mglyph src="s" alt="\#(typed)"/></mo>"#, images: nil)) == glyphs(try text(drawn + typed)))
            #expect(glyphs(try box(#"<mo><mglyph src="s" alt="\#(typed)"/></mo>"#, images: nil)) == glyphs(try text(typed)))
            // More than the one character is no minus sign or prime, with a glyph or without.
            #expect(glyphs(try box("<mo>\(typed)\(typed)\(glyph)</mo>", images: images)) == glyphs(try text(typed + typed)))
        }
        // It was the minus sign to the dictionary all along.
        let minus = try box("<mi>a</mi><mo>-\(glyph)</mo><mi>b</mi>", images: images)
        let operands = try box("<mi>a</mi>", images: nil).width + box("<mi>b</mi>", images: nil).width
        #expect(abs(minus.width - (operands + (try text("\u{2212}").width) + 10 + 2 * 20 * 4 / 18)) <= 0.001)
    }

    @Test("testRowLevelGlyphIsLaidOutAsText") @MainActor func testRowLevelGlyphIsLaidOutAsText() throws {
        let images = provider(["g": quarters(10, 10)])
        let glyph = #"<mglyph src="g" alt="braid" width="12px" height="8px" valign="-2px"/>"#
        let wraps: [(String) -> String] = [
            { $0 }, { "<mrow><mi>a</mi>\($0)</mrow>" }, { "<mfrac>\($0)<mn>2</mn></mfrac>" }, { "<msup><mi>x</mi>\($0)</msup>" },
            { "<mtable><mtr><mtd>\($0)</mtd></mtr></mtable>" },
        ]
        for wrap in wraps {
            for provider in [images, nil] {
                let bare = try box(wrap(glyph), images: provider)
                let wrapped = try box(wrap("<mtext>\(glyph)</mtext>"), images: provider)
                #expect(bare.width == wrapped.width, Comment(rawValue: wrap(glyph)))
                #expect(bare.ascent == wrapped.ascent, Comment(rawValue: wrap(glyph)))
                #expect(bare.descent == wrapped.descent, Comment(rawValue: wrap(glyph)))
                #expect(imageRects(bare) == imageRects(wrapped), Comment(rawValue: wrap(glyph)))
                #expect(imageRects(bare).count == (provider == nil ? 0 : 1))
            }
        }
        let alone = try box(glyph, images: images)
        #expect([alone.width, alone.ascent, alone.descent] == [12, 6, 2])
        #expect(try layout("<mi>a</mi>\(glyph)").width == layout("<mi>a</mi><mtext>braid</mtext>").width)

        // Space-like, as mtext is: an operator between two is spaced as between two texts.
        #expect(try signFollows(glyph, images: images))
        #expect(try signFollows("<mrow>\(glyph)<mspace width=\"1em\"/></mrow>", images: images))
        #expect(try layout(#"<mglyph alt="a"/><mo>=</mo><mglyph alt="b"/>"#).width == layout("<mtext>a</mtext><mo>=</mo><mtext>b</mtext>").width)
        #expect(try abs(layout("\(glyph)<mo>=</mo>\(glyph)", images: images).width - (24 + (try layout("<mo>=</mo>").width) + 2 * 20 * 5 / 18)) <= 0.01)
    }

    // MARK: Bounds

    /// A glyph larger than the extent bound is scaled down whole: its longer side is the bound, and
    /// it keeps the shape its image or its author gave it.
    @Test("testAGlyphScaledToTheExtentBoundKeepsItsShape") @MainActor func testAGlyphScaledToTheExtentBoundKeepsItsShape() throws {
        let extent = MathLimits.extent
        let images = provider(["g": quarters(30, 20), "wide": bitmap(60_000, 1).makeImage()!,
                               "tall": bitmap(1, 60_000).makeImage()!])
        // At 100 points a length is at most 1000em, twice the bound, and 500em is the bound itself.
        func glyph(_ attributes: String) throws -> MathBox {
            try box("<mi><mglyph alt=\"g\" \(attributes)/></mi>", images: images, size: 100)
        }
        // Each with its shape, width over height.
        let scaled: [(String, CGFloat)] = [
            // One length: the image's own shape.
            (#"src="g" width="99999em""#, 1.5), (#"src="g" height="99999em""#, 1.5), (#"src="wide" height="100px""#, 60_000),
            (#"src="tall" width="300%""#, 1.0 / 60_000),
            // Neither: the same, from an image larger than the bound.
            (#"src="wide""#, 60_000), (#"src="tall""#, 1.0 / 60_000),
            // Both: the shape its author asked for, whatever the image's.
            (#"src="g" width="99999em" height="500em""#, 2), (#"src="g" width="250em" height="99999em""#, 0.25),
            (#"src="g" width="1px" height="99999em""#, 1.0 / 100_000), (#"src="g" width="99999em" height="99999em""#, 1),
        ]
        for (attributes, shape) in scaled {
            let box = try glyph(attributes)
            let rect = try #require(imageRects(box).first, Comment(rawValue: attributes))
            #expect(max(rect.width, rect.height) == extent, Comment(rawValue: attributes))
            #expect(abs((rect.width / rect.height / shape) - 1) <= 1e-9, Comment(rawValue: attributes))
            #expect([box.width, box.ascent, box.descent] == [rect.width, rect.height, 0], Comment(rawValue: attributes))
        }
        // valign moves what is left of it, and no further than the bound.
        let lowered = try glyph(#"src="g" width="99999em" valign="-100em""#)
        #expect(lowered.width == extent)
        #expect(abs(lowered.ascent - (extent * 2 / 3 - 10_000)) <= 0.001)
        #expect(lowered.descent == 10_000)
        let raised = try glyph(#"src="wide" valign="99999em""#)
        #expect([raised.width, raised.ascent] == [extent, extent])
        #expect(abs(raised.descent - (extent / 60_000 - extent)) <= 0.001)
        // At the bound or inside it nothing is scaled.
        for (attributes, size) in [(#"src="g" width="500em" height="1px""#, CGSize(width: extent, height: 1)),
                                   (#"src="g" width="2px" height="500em""#, CGSize(width: 2, height: extent)),
                                   (#"src="g" width="500em" height="500em""#, CGSize(width: extent, height: extent)),
                                   (#"src="g" height="300em""#, CGSize(width: 45_000, height: 30_000))] {
            #expect(imageRects(try glyph(attributes)).first?.size == size, Comment(rawValue: attributes))
        }
        // The drawing agrees: scaled whole, each quarter of the image is still a quarter of the box.
        let drawn = try layout(#"<mi><mglyph src="g" alt="g" width="99999em"/></mi>"#, images: images, size: 100)
        #expect(drawn.width == extent)
        #expect(abs(drawn.ascent - (extent * 2 / 3)) <= 0.001)
        // Drawn at a thousandth, so that 50,000 by 33,333 points are 50 by 33.3 pixels, 5 from the corner.
        let side = 60
        let context = bitmap(side, side)
        context.scaleBy(x: 0.001, y: 0.001)
        drawn.draw(in: context, baselineOrigin: CGPoint(x: 5_000, y: 5_000))
        let pixels = context.data!.bindMemory(to: UInt8.self, capacity: side * side * 4)
        func pixel(_ x: Int, _ y: Int) -> [UInt8] { (0..<4).map { pixels[((side - 1 - (5 + y)) * side + 5 + x) * 4 + $0] } }
        assertColor(pixel(12, 25), red, "top left")
        assertColor(pixel(37, 25), green, "top right")
        assertColor(pixel(12, 8), blue, "bottom left")
        assertColor(pixel(37, 8), opaqueBlack, "bottom right")
        assertColor(pixel(25, 42), [0, 0, 0, 0], "above it, where a height of the bound would reach")
    }

    /// doc/user-guide.md#bounds-and-limitations: "A formula … larger than 20,000 nodes … throws `MathLayoutError.limitExceeded`."
    /// A row-level `mglyph` is one of them, like the `mtext` it is laid out as.
    @Test("testRowLevelGlyphCountsAsOneNode") @MainActor func testRowLevelGlyphCountsAsOneNode() throws {
        let images = provider(["g": quarters(2, 2)])
        // The root and its children: `nodes` in all.
        func row(_ nodes: Int, of child: MathMLNode) -> MathMLNode {
            MathMLNode(name: "math", children: Array(repeating: child, count: nodes - 1))
        }
        func lay(_ root: MathMLNode, _ images: MathImageProvider?) throws {
            _ = try MathLayout(root, style: MathStyle(fontSize: 1, color: black, imageProvider: images))
        }
        let glyph = MathMLNode(name: "mglyph", attributes: ["src": "g", "alt": "g"])
        let text = MathMLNode(name: "mtext", children: [glyph])
        for provider in [images, nil] {
            for child in [glyph, text] {
                // A real mtext and its mglyph are two source nodes; the standalone glyph's
                // synthetic mtext is not a source node and must not be counted twice.
                let maximum = child.name == "mglyph" ? MathLimits.nodes : (MathLimits.nodes + 1) / 2
                #expect(throws: Never.self, Comment(rawValue: child.name)) { try lay(row(maximum, of: child), provider) }
                #expect(throws: MathLayoutError.limitExceeded(.nodes), Comment(rawValue: child.name)) { try lay(row(maximum + 1, of: child), provider) }
            }
        }
        // Once in a row of its own too: the root, and two nodes for each of these.
        let nested = MathMLNode(name: "mrow", children: [glyph])
        #expect(throws: Never.self) { try lay(row(MathLimits.nodes / 2, of: nested), nil) }
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try lay(row(MathLimits.nodes / 2 + 2, of: nested), nil) }
    }

    @Test("testHostileGlyphSizesAreBounded") @MainActor func testHostileGlyphSizesAreBounded() throws {
        let extent = MathLimits.extent
        let images = provider(["g": quarters(30, 20), "wide": bitmap(60_000, 1).makeImage()!,
                               "tall": bitmap(1, 60_000).makeImage()!])
        func glyph(_ attributes: String, size: CGFloat = 100) throws -> MathLayout {
            try layout("<mi><mglyph alt=\"g\" \(attributes)/></mi>", images: images, size: size)
        }
        // Lengths: a thousand ems at 100 points is twice the bound.
        var result = try glyph(#"src="g" width="99999em" height="99999em""#)
        #expect([result.width, result.ascent, result.descent] == [extent, extent, 0])
        // Past the bound a glyph is scaled down whole (testAGlyphScaledToTheExtentBoundKeepsItsShape),
        // so the side that was within it is smaller too.
        result = try glyph(#"src="g" width="99999em""#)
        #expect(result.width == extent)
        #expect(abs(result.ascent - (extent * 2 / 3)) <= 0.001, "the height the aspect ratio asks for is bounded too")
        result = try glyph(#"src="g" height="99999em" width="1px""#)
        #expect(abs(result.width - 0.5) <= 0.001)
        #expect(result.ascent == extent)
        // valign cannot push either extent past the bound.
        result = try glyph(#"src="g" valign="-99999em""#)
        #expect([result.width, result.ascent, result.descent] == [30, 0, extent])
        result = try glyph(#"src="g" valign="99999em""#)
        #expect([result.width, result.ascent, result.descent] == [30, extent, 0])
        result = try glyph(#"src="g" height="99999em" valign="99999em""#)
        #expect([result.ascent, result.descent] == [extent, 0])
        // Images: their own size, and what an aspect ratio makes of it.
        result = try glyph(#"src="wide""#)
        #expect(result.width == extent)
        #expect(abs(result.ascent - (extent / 60_000)) <= 0.001)
        result = try glyph(#"src="wide" height="100px""#)
        #expect(result.width == extent)
        #expect(abs(result.ascent - (extent / 60_000)) <= 0.001)
        result = try glyph(#"src="tall""#)
        #expect(abs(result.width - (extent / 60_000)) <= 0.001)
        #expect(result.ascent == extent)
        result = try glyph(#"src="tall" width="50%" valign="-150em""#)
        #expect([result.width, result.ascent, result.descent] == [0.5, 15_000, 15_000])
        // Together they exceed the formula's bound like anything else.
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try layout(#"<mi><mglyph src="wide" alt="w"/><mglyph src="wide" alt="w"/></mi>"#, images: images) }

        // Glyph elements and alt text count against the limits whether or not a parser saw them.
        let glyphs = Array(repeating: MathMLNode(name: "mglyph", attributes: ["src": "g"]), count: 30_000)
        for images in [images, nil] {
            #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try box(MathMLNode(name: "mtext", children: glyphs), images: images) }
            let tokens = Array(repeating: MathMLNode(name: "mi", children: Array(glyphs.prefix(4_000))), count: 15)
            #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try box(MathMLNode(name: "mrow", children: tokens), images: images) }
        }
        let long = MathMLNode(name: "mglyph", attributes: ["alt": String(repeating: "a", count: 60_000)])
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try box(MathMLNode(name: "mtext", children: [long]), images: nil) }
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try box(MathMLNode(name: "math", children: Array(repeating: MathMLNode(name: "mglyph"), count: 30_000)),
                                     images: nil) }
    }
    // MARK: Explicit whole-token operator geometry

    @Test("testImageOperatorExplicitVerticalGeometryAndBounds") @MainActor func testImageOperatorExplicitVerticalGeometryAndBounds() throws {
        let images = provider(["g": quarters(10, 8)])
        let glyph = #"<mglyph src="g" alt="g" width="10px" height="8px" valign="-2px"/>"#
        func stretched(_ body: String, images: MathImageProvider?) throws -> MathBox {
            let formula = try node(body.replacingOccurrences(of: "<mo ", with: "<mo mathbackground=\"#010203\" ")
                + "<mspace height=\"40px\" depth=\"10px\"/>")
            return try tracedBox(MathLayout(formula, style: MathStyle(fontSize: 20, color: black, imageProvider: images)))
        }
        func op(_ attributes: String) throws -> MathBox { try stretched("<mo \(attributes)>a\(glyph)b</mo>", images: images) }
        let natural = try op(#"stretchy="false" minsize="10" symmetric="true""#)
        assertRect(imageRects(natural).first, CGRect(x: try box("<mtext>a</mtext>", images: nil).width,
                                                    y: -2, width: 10, height: 8))
        let tall = try op(#"stretchy="true" symmetric="false""#)
        #expect(abs(tall.width - natural.width) <= 0.001)
        #expect(abs(tall.height - 50) <= 0.001)
        #expect(abs(tall.ascent - 40) <= 0.001)
        #expect(abs(tall.descent - 10) <= 0.001)
        #expect(abs((imageRects(tall)[0].height / 8) - (50 / natural.height)) <= 0.001)
        #expect(abs(CTFontGetMatrix(glyphRuns(tall)[0].font).d - (50 / natural.height)) <= 0.001)
        let symmetric = try op(#"stretchy="true" symmetric="true""#)
        let axis = FontConstants.named(nil).axisHeight * 20
        #expect(abs(((symmetric.ascent - symmetric.descent) / 2) - axis) <= 0.001)
        let bounded = try op(#"stretchy="true" minsize="200%" maxsize="150%""#)
        #expect(abs(bounded.height - (2 * natural.height)) <= 0.001, "minsize wins conflicting maxsize")
        let shrunk = try op(#"stretchy="true" minsize="0" maxsize="50%""#)
        #expect(abs(shrunk.height - (natural.height / 2)) <= 0.001)
        let zero = try op(#"stretchy="true" minsize="0" maxsize="0""#)
        #expect(zero.items.isEmpty)
        #expect(zero.height == 0)
        let fallback = try stretched(#"<mo stretchy="true" minsize="2"><mglyph alt="abc"/></mo>"#, images: nil)
        #expect(abs(fallback.height - 50) <= 0.001)
    }

    @Test("testImageOperatorDisplayOptInScalesCompleteToken") @MainActor func testImageOperatorDisplayOptInScalesCompleteToken() throws {
        let images = provider(["g": quarters(10, 20)])
        let glyph = #"<mglyph src="g" alt="g" width="10px" height="20px" valign="-3px"/>"#
        func op(_ attributes: String, display: Bool) throws -> MathBox {
            let parsed = try node("<mo displaystyle=\"\(display)\" \(attributes)>∑\(glyph)</mo>")
            return try box(parsed, images: images)
        }
        let natural = try op("", display: false)
        let unchanged = try op("", display: true)
        #expect(imageRects(unchanged) == imageRects(natural))
        let optedInline = try op(#"largeop="true""#, display: false)
        #expect(imageRects(optedInline) == imageRects(natural))
        let large = try op(#"largeop="true""#, display: true)
        let scale = large.height / natural.height
        #expect(scale >= 2.squareRoot() - 0.001)
        #expect(abs(large.width - (natural.width * scale)) <= 0.001)
        #expect(abs(imageRects(large)[0].size.width - (10 * scale)) <= 0.001)
        #expect(abs(imageRects(large)[0].size.height - (20 * scale)) <= 0.001)
        #expect(abs(CTFontGetMatrix(glyphRuns(large)[0].font).a - scale) <= 0.001)
        #expect(imageRects(try op(#"largeop="false" stretchy="false" symmetric="true" minsize="3""#,
                                         display: true)) == imageRects(natural))
    }

    @Test("testImageOperatorFencesLabelsAndDrawnInk") @MainActor func testImageOperatorFencesLabelsAndDrawnInk() throws {
        let images = provider(["g": quarters(10, 8)])
        let glyph = #"<mglyph src="g" alt="g" width="10px" height="8px" valign="-2px"/>"#
        let fraction = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        let fence = "<mrow><munder><mo stretchy=\"true\" symmetric=\"false\">(\(glyph)</mo><mi>u</mi></munder>\(fraction)<mo>)</mo></mrow>"
        #expect(imageRects(try box(fence, images: images))[0].height > 8)
        let horizontal = "<munderover><mo stretchy=\"true\">→\(glyph)</mo><mtext>long label below</mtext><mtext>above</mtext></munderover>"
        let wide = try box(horizontal, images: images)
        let source = try box("<mo>→\(glyph)</mo>", images: images)
        let factor = wide.width / source.width
        #expect(factor > 1)
        #expect(abs(imageRects(wide)[0].width - (10 * factor)) <= 0.001)
        #expect(imageRects(wide)[0].height == 8)
        #expect(abs(CTFontGetMatrix(glyphRuns(wide)[0].font).a - factor) <= 0.001)
        let background = glyph.replacingOccurrences(of: "valign=", with: "mathbackground=\"red\" valign=")
        let painted = try box("<mrow><mo stretchy=\"true\">(\(background)</mo>\(fraction)</mrow>", images: images)
        assertRect(fills(painted)[0].rect, imageRects(painted)[0])
        for display in [false, true] {
            for body in [fence, horizontal,
                         "<mo largeop=\"true\">∑\(glyph)</mo>",
                         "<mover><mi>abc</mi><mo stretchy=\"true\" minsize=\"150%\" maxsize=\"200%\">→\(glyph)</mo></mover>"] {
                let result = try MathLayout(node(body, display: display),
                                            style: MathStyle(fontSize: 20, color: black, imageProvider: images))
                assertBoxCoversInk(result, body)
            }
        }
    }

}

/// The bytes `layout` draws, for comparing drawings made on different threads.
private func drawing(_ layout: MathLayout) -> [UInt8] {
    let width = Int(layout.width.rounded(.up)), height = Int((layout.ascent + layout.descent).rounded(.up))
    let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
    return Array(UnsafeBufferPointer(start: context.data!.bindMemory(to: UInt8.self, capacity: width * height * 4),
                                     count: width * height * 4))
}

/// Collects strings from any thread.
private final class Recorder: @unchecked Sendable {
    private let lock = NSLock()
    private var recorded: [String] = []
    var values: [String] { lock.withLock { recorded } }
    func add(_ value: String) { lock.withLock { recorded.append(value) } }
}
