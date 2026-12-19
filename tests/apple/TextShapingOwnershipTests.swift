import CoreGraphics
import CoreText
import Foundation
import Testing
@testable import MathMLMotif

@Suite(.timeLimit(.minutes(10))) struct TextShapingOwnershipTests {
    private func register(_ name: String) throws {
        let url = try #require(Bundle.module.url(forResource: name, withExtension: "ttf", subdirectory: "ExternalFixtures/fonts"))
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
            let style = MathStyle(fontSize: CGFloat(index + 10), color: black, fontName: "MathMLMotif-lifetime-churn-\(index)")
            _ = try MathLayout(mathML("<mi>x</mi>"), style: style)
        }
        #expect(Rendering(layout).pixels == pixels)
    }
}
