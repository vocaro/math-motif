import CoreGraphics
import Foundation
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct ImageAttachmentTests: MathTestCase {
    private let marker = "<mglyph src=\"image\"/>"

    private func image() -> CGImage {
        let context = CGContext(data: nil, width: 40, height: 20, bitsPerComponent: 8, bytesPerRow: 160,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.setFillColor(black)
        context.fill(CGRect(x: 0, y: 0, width: 40, height: 20))
        return context.makeImage()!
    }

    private func provider(direction: MathImageStretchDirection? = .horizontal,
                          italic: CGFloat? = 4, accent: CGFloat? = 7) -> MathImageProvider {
        let image = image()
        return .resolving { _ in MathImage(image, scale: 2, stretchDirection: direction,
                                          italicCorrection: italic, topAccentAttachment: accent) }
    }

    private let font = "STIXTwoMath-Regular"

    private func raw(_ body: String, provider: MathImageProvider? = nil, display: Bool = false) throws -> MathBox {
        try partBox(node(body).children[0], display: display, font: font, images: provider)
    }
    private func italic(_ body: String, provider: MathImageProvider? = nil, display: Bool = false) throws -> CGFloat {
        try italicCorrection(node(body).children[0], display: display, font: font, images: provider)
    }
    private func accent(_ body: String, provider: MathImageProvider? = nil, display: Bool = false) throws -> CGFloat {
        try accentAttachment(node(body).children[0], display: display, font: font, images: provider)
    }
    private func widens(_ body: String, provider: MathImageProvider? = nil) throws -> Bool {
        try growsSideways(node(body).children[0], font: font, images: provider)
    }
    /// The rectangles a box fills, in drawing order.
    private func rects(_ box: MathBox) -> [CGRect] {
        placedItems(box).compactMap { if case .rect(let rect, _) = $0 { rect } else { nil } }
    }

    private func images(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .image(_, let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let inner, let point): images(inner, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    private func containsInk(_ box: MathBox, sourceLocation: SourceLocation = #_sourceLocation) {
        guard let ink = box.inkBounds else { return }
        #expect(ink.minX >= -1e-7, sourceLocation: sourceLocation)
        #expect(ink.maxX <= box.width + 1e-7, sourceLocation: sourceLocation)
        #expect(ink.minY >= -box.descent - 1e-7, sourceLocation: sourceLocation)
        #expect(ink.maxY <= box.ascent + 1e-7, sourceLocation: sourceLocation)
    }

    @Test("testSourceMetricUnitsAndIndependentSizing") @MainActor func testSourceMetricUnitsAndIndependentSizing() throws {
        func check(_ body: String, width: CGFloat, italic: CGFloat, accent: CGFloat) throws {
            #expect(try raw(body, provider: provider()).width == width, Comment(rawValue: body))
            #expect(try abs(self.italic(body, provider: provider()) - italic) <= 1e-7, Comment(rawValue: body))
            #expect(try abs(self.accent(body, provider: provider()) - accent) <= 1e-7, Comment(rawValue: body))
        }
        try check("<mi>\(marker)</mi>", width: 24, italic: 4, accent: 7)
        let sized = "<mi><mglyph src=\"image\" width=\"30px\" height=\"9px\" valign=\"-2px\"/></mi>"
        try check(sized, width: 36, italic: 6, accent: 10.5)
        let box = try raw(sized, provider: provider())
        #expect(box.height == 9)
        #expect(images(box).first?.minY == -2)
        containsInk(box)
        try check("<mi scriptlevel=\"2\">\(marker)</mi>", width: 24, italic: 4, accent: 7)
        try check("<mtext dir=\"rtl\">\(marker)</mtext>", width: 24, italic: 4, accent: 7)
    }

    @Test("testImageOnlyHorizontalLabelsAndOptOuts") @MainActor func testImageOnlyHorizontalLabelsAndOptOuts() throws {
        let result = try raw("<munderover><mo stretchy=\"true\">\(marker)</mo><mtext>under label</mtext><mtext>over label</mtext></munderover>", provider: provider())
        let widest = max(try raw("<mtext scriptlevel=\"1\">under label</mtext>").width,
                         try raw("<mtext scriptlevel=\"1\">over label</mtext>").width)
        #expect(abs(result.width - widest) <= 1e-7)
        #expect(abs((images(result).first?.width ?? 0) - (widest * 20 / 24)) <= 1e-7)
        #expect(images(result).first?.height == 10)
        containsInk(result)
        // The attachment grows with the image.
        let accented = try raw("<mover accent=\"true\"><mo stretchy=\"true\">\(marker)</mo><mspace width=\"48px\" height=\"1px\" mathbackground=\"black\"/></mover>", provider: provider())
        let base = try #require(images(accented).first), over = try #require(rects(accented).first)
        #expect(abs(base.width - 40) <= 1e-7)
        #expect(abs(over.midX - base.minX - 14) <= 1e-7)
        for optOut in ["stretchy=\"false\"", ""] {
            let unchanged = try raw("<mover><mo \(optOut)>\(marker)</mo><mspace width=\"80px\"/></mover>", provider: provider())
            #expect(images(unchanged).first?.width == 20)
        }
    }

    @Test("testDirectionPrecedenceTextAndMixedTokenMetrics") @MainActor func testDirectionPrecedenceTextAndMixedTokenMetrics() throws {
        let mixed = "<mo stretchy=\"true\">→\(marker)</mo>"
        #expect(try widens(mixed, provider: provider(direction: .vertical)))
        #expect(try italic(mixed, provider: provider(direction: .vertical)) == 0)
        #expect(try abs(accent(mixed, provider: provider(direction: .vertical)) - raw(mixed, provider: provider(direction: .vertical)).width / 2) <= 1e-7)
        #expect(try !widens("<mo stretchy=\"true\" imagestretchdirection=\"vertical\">→\(marker)</mo>", provider: provider()))
        let markup = try raw("<mover><mo stretchy=\"true\" imagestretchdirection=\"horizontal\">\(marker)</mo><mspace width=\"80px\"/></mover>", provider: provider(direction: .vertical, italic: nil, accent: nil))
        #expect(images(markup).first?.width == 80)
        let multiple = "<mo stretchy=\"true\">\(marker)\(marker)</mo>"
        #expect(try !widens(multiple, provider: provider()))
        #expect(try abs(accent(multiple, provider: provider()) - raw(multiple, provider: provider()).width / 2) <= 1e-7)
        #expect(try italic(multiple, provider: provider()) == 0)
        let fallback = "<mo stretchy=\"true\"><mglyph src=\"missing\" alt=\"→\"/></mo>"
        #expect(try !widens(fallback))
        #expect(try italic(fallback) == 0)
        #expect(try widens("<mo stretchy=\"true\" imagestretchdirection=\"diagonal\">\(marker)</mo>", provider: provider()))
    }

    @Test("testScriptCorrectionAndPhysicalRTLCoordinates") @MainActor func testScriptCorrectionAndPhysicalRTLCoordinates() throws {
        for dir in ["ltr", "rtl"] {
            let result = try raw("<msubsup dir=\"\(dir)\"><mi>\(marker)</mi><mspace width=\"3px\" height=\"1px\" mathbackground=\"black\"/><mspace width=\"5px\" height=\"1px\" mathbackground=\"black\"/></msubsup>", provider: provider())
            let base = try #require(images(result).first), scripts = rects(result)
            #expect(scripts.count == 2)
            guard scripts.count == 2 else { return }
            if dir == "ltr" {
                #expect(base.minX == 0)
                #expect(abs(scripts[0].minX - 20) <= 1e-7)
                #expect(abs(scripts[1].minX - 24) <= 1e-7)
            } else {
                #expect(abs(base.minX - scripts[0].maxX) <= 1e-7)
                #expect(abs(base.minX - scripts[1].maxX) <= 1e-7)
            }
            containsInk(result)
        }
    }

    @Test("testLimitsAndAccentsUseIndependentSuppliedCoordinates") @MainActor func testLimitsAndAccentsUseIndependentSuppliedCoordinates() throws {
        for dir in ["ltr", "rtl"] {
            let limits = try raw("<munderover dir=\"\(dir)\"><mo largeop=\"true\">\(marker)</mo><mspace width=\"5px\" height=\"1px\" mathbackground=\"black\"/><mspace width=\"3px\" height=\"1px\" mathbackground=\"black\"/></munderover>", provider: provider())
            #expect(rects(limits).map(\.minX) == [7.5, 12.5])
            let accent = try raw("<mover dir=\"\(dir)\" accent=\"true\"><mi>\(marker)</mi><mi><mglyph src=\"accent\" width=\"10px\"/></mi></mover>", provider: provider())
            let rects = images(accent)
            #expect(rects.count == 2)
            // Base source attachment 7, accent source attachment 7 scaled by 10/20.
            #expect(abs((rects[1].minX + 3.5) - (rects[0].minX + 7)) <= 1e-7)
            containsInk(accent)
        }
    }

    @Test("testDisplayEnlargementScalesMetricsAndExplicitOptOut") @MainActor func testDisplayEnlargementScalesMetricsAndExplicitOptOut() throws {
        #expect(try raw("<mo largeop=\"true\">\(marker)</mo>", provider: provider()).width == 24)
        let display = "<mo largeop=\"true\" movablelimits=\"true\">\(marker)</mo>"
        let enlarged = try raw(display, provider: provider(), display: true)
        let factor = try #require(images(enlarged).first).width / 20
        #expect(factor > 1)
        #expect(try abs(italic(display, provider: provider(), display: true) - (4 * factor)) <= 1e-7)
        #expect(try abs(accent(display, provider: provider(), display: true) - (7 * factor)) <= 1e-7)
        containsInk(enlarged)
        let disabled = try raw("<mo largeop=\"false\">\(marker)</mo>", provider: provider(), display: true)
        #expect(disabled.width == 24)
    }

    @Test("testVerticalStretchAndDisplayHorizontalStretchPreservePhysicalMetrics") @MainActor func testVerticalStretchAndDisplayHorizontalStretchPreservePhysicalMetrics() throws {
        let vertical = try raw("<mrow dir=\"rtl\"><mo stretchy=\"true\" imagestretchdirection=\"vertical\" symmetric=\"false\">\(marker)</mo><mspace height=\"60px\" depth=\"10px\"/></mrow>", provider: provider())
        let verticalRect = try #require(images(vertical).first)
        #expect(abs(verticalRect.height - 70) <= 1e-7)
        #expect(abs(verticalRect.width - 20) <= 1e-7)
        containsInk(vertical)

        let horizontal = try raw("<mover dir=\"rtl\"><mo stretchy=\"true\" largeop=\"true\">\(marker)</mo><mspace width=\"180px\"/></mover>", provider: provider(), display: true)
        let horizontalRect = try #require(images(horizontal).first)
        #expect(abs(horizontalRect.width - 150) <= 1e-7)
        #expect(horizontalRect.height > 10)
        containsInk(horizontal)
    }

    @Test("testInvalidMetricsAreIgnoredAndBoundedMetadataContainsInk") @MainActor func testInvalidMetricsAreIgnoredAndBoundedMetadataContainsInk() throws {
        for invalid in [CGFloat.nan, .infinity, -.infinity, -1, 21] {
            let source = MathImage(image(), scale: 2, italicCorrection: invalid, topAccentAttachment: invalid)
            #expect(source.italicCorrection == nil)
            #expect(source.topAccentAttachment == nil)
            let box = try raw("<mi>\(marker)</mi>", provider: provider(italic: invalid, accent: invalid))
            #expect(box.width == 20)
            #expect(images(box).count == 1)
        }
        let huge = try raw("<mi><mglyph src=\"image\" width=\"1000000px\"/></mi>", provider: provider(italic: 20, accent: 20))
        #expect(huge.width <= MathLimits.extent)
        containsInk(huge)
        let bounded = MathImage(image(), logicalSize: CGSize(width: CGFloat.nan, height: 10), italicCorrection: 40, topAccentAttachment: 40)
        #expect(bounded.logicalSize.width == 40)
        #expect(bounded.topAccentAttachment == 40)
        let bitmap = image()
        let independent = MathImage(bitmap, scale: 2, italicCorrection: .nan, topAccentAttachment: 7)
        #expect(independent.italicCorrection == nil)
        #expect(independent.topAccentAttachment == 7)
        let tiny = MathImageProvider.resolving { _ in
            MathImage(bitmap, logicalSize: CGSize(width: 1e-320, height: 1e-320),
                      stretchDirection: .horizontal, italicCorrection: 1e-320, topAccentAttachment: 1e-320)
        }
        let stretched = try raw("<mover><mo stretchy=\"true\">\(marker)</mo><mspace width=\"80px\"/></mover>", provider: tiny)
        #expect(stretched.width.isFinite)
        #expect(stretched.height.isFinite)
        #expect(images(stretched).allSatisfy { $0.width.isFinite && $0.height.isFinite })
    }
}
