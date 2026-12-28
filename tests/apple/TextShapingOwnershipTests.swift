import CoreGraphics
import CoreText
import Foundation
import Testing
@testable import MathMotif

@Suite(.timeLimit(.minutes(10))) struct TextShapingOwnershipTests {
    private func register(_ name: String) throws {
        let url = try #require(Bundle.module.url(forResource: name, withExtension: "ttf", subdirectory: "fixtures/fonts"))
        var error: Unmanaged<CFError>?
        if !CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error) {
            #expect(error.map { CFErrorGetCode($0.takeRetainedValue()) } == CTFontManagerError.alreadyRegistered.rawValue)
        }
    }

    @Test("testMixedLayoutRetainsFontsAttachmentsAndDecorationsAfterSourceTeardown") @MainActor func testMixedLayoutRetainsFontsAttachmentsAndDecorationsAfterSourceTeardown() throws {
        try register("MathMLBidiTest")
        let (layout, pixels): (MathLayout, [UInt8]) = try autoreleasepool {
            let context = try #require(CGContext(data: nil, width: 2, height: 2, bitsPerComponent: 8, bytesPerRow: 8,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
            context.setFillColor(black)
            context.fill(CGRect(x: 0, y: 0, width: 2, height: 2))
            let image = try #require(context.makeImage())
            let root = try mathML("<mtext mathcolor='blue'>AB Ω <mglyph src='icon' width='13px' height='9px'/> CD <mglyph alt='EF GH' mathbackground='lime'/></mtext>")
            let style = MathStyle(fontSize: 20, color: black, fontName: "MathMLBidiTest-Regular",
                                  imageProvider: MathImageProvider { _ in image })
            let layout = try MathLayout(root, style: style, maximumWidth: 55)
            let rendered = Rendering(layout)
            #expect(rendered.bounds(.blue) != nil)
            #expect(rendered.bounds(.green) != nil)
            #expect(rendered.bounds(.black) != nil)
            return (layout, rendered.pixels)
        }
        // The layout is immutable. Neither teardown of source CoreText objects nor cache eviction
        // may change its fonts, attachment ownership, colors, geometry, or eventual drawing.
        for index in 0..<40 {
            let style = MathStyle(fontSize: CGFloat(index + 10), color: black, fontName: "MathMotif-lifetime-churn-\(index)")
            _ = try MathLayout(mathML("<mi>x</mi>"), style: style)
        }
        #expect(Rendering(layout).pixels == pixels)
    }

    private let weight: UInt32 = 0x77676874, width: UInt32 = 0x77647468

    @Test @MainActor func equalSettingsOfAFontAreTheSame() {
        let effective = MathFont.Variation.effective
        #expect(effective([weight: 400, width: 0]) == effective([width: -0.0, weight: 400]))
        #expect(effective([width: -0.0]).first?.value.sign == .plus)
        #expect(effective([weight: .nan, width: .infinity]).isEmpty)
        #expect(effective([weight: 400]) != effective([weight: 401]))
    }

    @Test @MainActor func theValueNotUsedForTheLongestGoesFirst() {
        var cache = RecentlyUsed<Int, String>(capacity: 3)
        for key in 0..<3 { #expect(cache.add("\(key)", for: key) == nil) }
        #expect(cache.value(for: 0) == "0")
        #expect(cache.add("3", for: 3) == "1")
        #expect([0, 1, 2, 3].map { cache.value(for: $0) } == ["0", nil, "2", "3"])
        #expect(cache.emptied == 0)
        #expect(cache.empty().sorted() == ["0", "2", "3"])
        #expect(cache.value(for: 0) == nil && cache.emptied == 1)
    }

    /// The settings are ones that no other test has, so no other test uses these fonts.
    @Test @MainActor func anEmptiedCacheLetsGoOfItsFontsAndALayoutKeepsItsOwn() throws {
        try register("MathMLVariationTest")
        let name = "MathMLVariationTest-Regular", settings: [UInt32: CGFloat] = [weight: 431.25]
        let root = try mathML("<mfrac><mn>1</mn><mn>2</mn></mfrac>")
        let style = MathStyle(fontSize: 20, color: black, fontName: name, fontVariations: settings)
        weak var used: RustFonts?
        weak var unused: RustFonts?
        try autoreleasepool {
            let layout = try MathLayout(root, style: style)
            let pixels = Rendering(layout).pixels
            used = try #require(RustFonts.named(name, variations: settings))
            unused = try #require(RustFonts.named(name, variations: [weight: 431.5]))
            MathLayout.emptyFontCache()
            #expect(unused == nil)
            #expect(Rendering(layout).pixels == pixels)
            #expect(try MathLayout(root, style: style).width == layout.width)
        }
        MathLayout.emptyFontCache()
        #expect(used == nil)
    }

    @Test @MainActor func theFontCacheIsEmptiedWhileOthersLayOut() throws {
        let root = try mathML("<mn>1</mn><mo>+</mo><mi>\u{5D0}</mi>")
        let style = MathStyle(fontSize: 20, color: black)
        let expected = try MathLayout(root, style: style).width
        nonisolated(unsafe) var differing = 0
        let lock = NSLock()
        DispatchQueue.concurrentPerform(iterations: 100) { index in
            if index % 4 == 0 { MathLayout.emptyFontCache() }
            let width = try? MathLayout(root, style: style).width
            if width != expected { lock.withLock { differing += 1 } }
        }
        #expect(differing == 0)
    }
}
