import CoreGraphics
import CoreText
import Foundation
import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct SharedLayoutRegressionTests: MathTestCase {
    @Test @MainActor func sharedLayoutAndRendering() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-layout", withExtension: "tsv",
                                                       subdirectory: "ExternalFixtures/layout"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 24)
        var fonts: [String: String] = [:]
        let context = try #require(CGContext(data: nil, width: 8, height: 4, bitsPerComponent: 8, bytesPerRow: 32,
                                              space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(black)
        context.fill(CGRect(x: 0, y: 0, width: 8, height: 4))
        let icon = MathImage(try #require(context.makeImage()), stretchDirection: .horizontal,
                             italicCorrection: 2, topAccentAttachment: 4)
        let provider = MathImageProvider.resolving { $0 == "shared-icon" ? icon : nil }
        for line in lines {
            let fields = line.split(separator: "\t").map(String.init)
            try #require(fields.count == 7)
            let label = Comment(rawValue: fields[0])
            if fonts[fields[1]] == nil {
                let url = try #require(Bundle.module.url(forResource: fields[1], withExtension: nil,
                                                             subdirectory: "ExternalFixtures/fonts"))
                var error: Unmanaged<CFError>?
                if !CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error) {
                    #expect(CFErrorGetCode(try #require(error).takeRetainedValue()) == CTFontManagerError.alreadyRegistered.rawValue)
                }
                let descriptors = try #require(CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor])
                let descriptor = try #require(descriptors.first)
                let name = CTFontCopyPostScriptName(CTFontCreateWithFontDescriptor(descriptor, 20, nil)) as String
                #expect(CTFontCopyPostScriptName(CTFontCreateWithName(name as CFString, 20, nil)) as String == name)
                fonts[fields[1]] = name
            }
            let weight = Double(fields[2]).map { CGFloat($0) }
            let style = MathStyle(fontSize: 20, color: black, fontName: fonts[fields[1]], imageProvider: provider,
                                  fontVariations: weight.map { [0x77676874: $0] } ?? [:])
            let formula = try MathMLNode.parse(xml: Data(fields[5].utf8))
            let width = fields[3] == "-" ? CGFloat.infinity : CGFloat(try #require(Double(fields[3])))
            let first = Double(fields[4]).map { CGFloat($0) }
            let layout = try MathLayout(formula, style: style, maximumWidth: width, firstRowMaximumWidth: first)
            let expected = try fields[6].split(separator: ";").map { segment in
                try segment.split(separator: ",").map { CGFloat(try #require(Double($0))) }
            }
            let actual = [[layout.width, layout.ascent, layout.descent, layout.axisHeight, layout.widestUnbreakableWidth]] +
                layout.rows.map { [$0.origin.x, -$0.origin.y, $0.width, $0.ascent, $0.descent] }
            #expect(actual.count == expected.count, label)
            for (measured, reference) in zip(actual, expected) {
                #expect(measured.count == reference.count, label)
                for (a, b) in zip(measured, reference) { #expect(abs(a - b) <= 0.01, label) }
            }
            let bounds = try #require(ink(layout), label)
            #expect(bounds.minX >= -1 && bounds.maxX <= layout.width + 1, label)
            #expect(bounds.minY >= -layout.descent - 1 && bounds.maxY <= layout.ascent + 1, label)
            #expect(ink(layout) == bounds, label)
        }
        print("Shared layout fixture: \(lines.count) geometry and raster cases")
    }
}
