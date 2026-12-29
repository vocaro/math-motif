import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// The oracle is direct CoreText lookup and drawing in an explicitly named real font, rather
/// than Unicode shaping. Font updates do not change the expected relationship to that font.
@Suite(.timeLimit(.minutes(10))) struct LegacyGlyphTests: MathTestCase {
    private let fontName = "TimesNewRomanPSMT"

    private func selected(size: CGFloat = 20) throws -> CTFont {
        let font = CTFontCreateWithName(fontName as CFString, size, nil)
        #expect(CTFontCopyPostScriptName(font) as String == fontName)
        return font
    }

    private func id(_ character: UniChar = 65, in font: CTFont) throws -> CGGlyph {
        var character = character, glyph: CGGlyph = 0
        #expect(CTFontGetGlyphsForCharacters(font, &character, &glyph, 1))
        return try #require(glyph == 0 ? nil : glyph)
    }

    private func box(_ body: String, size: CGFloat = 20, images: MathImageProvider? = nil) throws -> MathBox {
        try innerBox(node(body), size: size, font: "STIXTwoMath-Regular", images: images)
    }

    private func markup(_ character: UniChar = 65, attributes: String = "") -> String {
        "<mglyph fontfamily=\"\(fontName)\" index=\"\(character)\" alt=\"fallback\" \(attributes)/>"
    }

    private func runs(_ box: MathBox) -> [GlyphRun] {
        box.items.flatMap { item -> [GlyphRun] in
            switch item {
            case .glyphs(let run): [run]
            case .box(let inner, _): runs(inner)
            default: []
            }
        }
    }

    private func raster(_ draw: (CGContext) -> Void) -> [UInt8] {
        let context = CGContext(data: nil, width: 128, height: 128, bitsPerComponent: 8, bytesPerRow: 512,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        draw(context)
        return Array(UnsafeBufferPointer(start: context.data!.assumingMemoryBound(to: UInt8.self), count: 128 * 512))
    }

    @Test("testActualIndexGeometryAndDrawing") @MainActor func testActualIndexGeometryAndDrawing() throws {
        let font = try selected(), glyph = try id(in: font)
        #expect(glyph != 65, "The fixture must distinguish A's glyph from its character code")
        let actual = try box("<mi>\(markup())</mi>")
        let run = try #require(runs(actual).first)
        #expect(runs(actual).count == 1)
        #expect(CTFontCopyPostScriptName(run.font) as String == fontName)
        #expect(run.glyphs == [glyph])
        #expect(run.positions == [.zero])
        var expectedGlyph = glyph, rect = CGRect.zero, advance = CGSize.zero
        CTFontGetBoundingRectsForGlyphs(font, .horizontal, &expectedGlyph, &rect, 1)
        CTFontGetAdvancesForGlyphs(font, .horizontal, &expectedGlyph, &advance, 1)
        #expect(abs(actual.width - advance.width) <= 1e-8)
        #expect(abs(actual.ascent - rect.maxY) <= 1e-8)
        #expect(abs(actual.descent - (-rect.minY)) <= 1e-8)
        #expect(actual.inkBounds == rect)
        let origin = CGPoint(x: 32, y: 32)
        let actualPixels = raster { actual.draw(in: $0, at: origin) }
        let expectedPixels = raster {
            $0.setFillColor(black)
            CTFontDrawGlyphs(font, [glyph], [origin], 1, $0)
        }
        #expect(actualPixels == expectedPixels)
        #expect(actualPixels.contains { $0 > 0 })
    }

    @Test("testFamilyFullNameQuotesAndSignedDecimal") @MainActor func testFamilyFullNameQuotesAndSignedDecimal() throws {
        let font = try selected(), glyph = try id(in: font)
        for name in [fontName, CTFontCopyFamilyName(font) as String, CTFontCopyFullName(font) as String,
                     "'\(fontName)'"] {
            let actual = try box("<mtext><mglyph fontfamily=\"\(name)\" index=\" +0065 \" alt=\"fallback\"/></mtext>")
            let run = try #require(runs(actual).first)
            #expect(run.glyphs == [glyph])
            #expect(CTFontCopyFamilyName(run.font) == CTFontCopyFamilyName(font))
        }
    }

    /// The cases that the core and the Android package run too.
    @Test("testSharedCasesChooseTheirFaces") @MainActor func testSharedCasesChooseTheirFaces() throws {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../fixtures/formulas/shared-named-faces.tsv").standardized
        let lines = try String(contentsOf: file, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 24)
        for line in lines {
            let fields = line.split(separator: "\t").map(String.init)
            let faces = try fields[1].split(separator: " ").map { face in
                let parts = face.split(separator: "/")
                return try LegacyGlyphFonts.FaceStyle(weight: #require(Double(parts[0])), width: #require(Double(parts[1])), isItalic: parts[2] == "italic")
            }
            let named = try #require(fields[2] == "family" ? LegacyGlyphFonts.plainest(faces) : Int(fields[2]))
            let styled = LegacyGlyphFonts.styled(faces, named: faces[named], bold: fields[3].contains("bold"), italic: fields[3].contains("italic"))
            #expect(styled ?? named == Int(fields[4]), Comment(rawValue: fields[0]))
        }
        #expect(LegacyGlyphFonts.plainest([]) == nil)
        for (trait, weight) in [(-1.0, 100.0), (-0.8, 100), (0, 400), (0.23, 500), (0.3, 600), (0.4, 700), (0.56, 800), (0.62, 900), (1, 900)] {
            #expect(LegacyGlyphFonts.weight(trait) == weight)
        }
    }

    @Test("testNamesChooseInstalledFaces") @MainActor func testNamesChooseInstalledFaces() throws {
        func name(_ name: String, _ bold: Bool = false, _ italic: Bool = false) -> String? {
            LegacyGlyphFonts.font(name: name, bold: bold, italic: italic).map { CTFontCopyPostScriptName($0) as String }
        }
        for regular in ["Helvetica Neue", "HelveticaNeue"] {
            #expect(name(regular) == "HelveticaNeue")
            #expect(name(regular, true) == "HelveticaNeue-Bold")
            #expect(name(regular, false, true) == "HelveticaNeue-Italic")
            #expect(name(regular, true, true) == "HelveticaNeue-BoldItalic")
        }
        // The full name of one face, whose family has the others.
        for bold in ["Helvetica Neue Bold", "HelveticaNeue-Bold"] {
            #expect(name(bold) == "HelveticaNeue-Bold")
            #expect(name(bold, true) == "HelveticaNeue-Bold")
            #expect(name(bold, false, true) == "HelveticaNeue-BoldItalic")
        }
        #expect(name("HelveticaNeue-Light", false, true) == "HelveticaNeue-LightItalic")
        #expect(name("HelveticaNeue-Light", true) == "HelveticaNeue-Bold")
        // No condensed face is italic, and the family's others are wider.
        #expect(name("HelveticaNeue-CondensedBold", false, true) == "HelveticaNeue-CondensedBold")
        // The family has no italic face, and an inherited style does not change the weight of the one named.
        for face in ["PingFangSC-Thin", "PingFangSC-Light", "PingFangSC-Medium"] { #expect(name(face, false, true) == face) }
        #expect(name("PingFang SC", true) == "PingFangSC-Semibold")
        // A name in another language, and names in another case.
        #expect(name("ヒラギノ角ゴシック W3") == "HiraginoSans-W3")
        for regular in ["helvetica neue", "HELVETICANEUE"] {
            #expect(name(regular) == "HelveticaNeue", Comment(rawValue: regular))
            #expect(name(regular, true) == "HelveticaNeue-Bold", Comment(rawValue: regular))
        }
        #expect(name("helvetica neue bold") == "HelveticaNeue-Bold")
        #expect(name("ヒラギノ角ゴシック w3") == "HiraginoSans-W3")
        for missing in ["No Such Font", ""] {
            #expect(name(missing) == nil, Comment(rawValue: missing))
            #expect(name(missing, true) == nil, Comment(rawValue: missing))
        }
    }

    @Test("testInheritedStylesAndOwnAttributes") @MainActor func testInheritedStylesAndOwnAttributes() throws {
        let font = try selected(), glyph = try id(in: font)
        let own = markup(attributes: "mathsize=\"99px\" mathcolor=\"blue\" mathvariant=\"double-struck\"")
        for variant in ["normal", "bold", "italic", "bold-italic"] {
            let actual = try box("<mstyle mathsize=\"32px\" mathcolor=\"red\" mathvariant=\"\(variant)\"><mi>\(own)</mi></mstyle>")
            let run = try #require(runs(actual).first)
            #expect(CTFontGetSize(run.font) == 32)
            #expect(run.glyphs == [glyph])
            #expect(CTFontCopyFamilyName(run.font) == CTFontCopyFamilyName(font))
            #expect(run.color.components == [1, 0, 0, 1])
            let traits = CTFontGetSymbolicTraits(run.font)
            if variant.contains("bold") { #expect(traits.contains(.traitBold)) }
            if variant.contains("italic") { #expect(traits.contains(.traitItalic)) }
        }
        let script = try box("<msup><mi>x</mi><mi>\(markup())</mi></msup>")
        let legacy = try #require(runs(script).first { CTFontCopyFamilyName($0.font) == CTFontCopyFamilyName(font) })
        #expect(CTFontGetSize(legacy.font) < 20)
        #expect(CTFontGetSize(legacy.font) >= 8)
        // STIX Two Math has no bold face: inherited bold may use the explicitly named face.
        let regular = try box("<mstyle mathvariant=\"bold\"><mi><mglyph fontfamily=\"STIXTwoMath-Regular\" index=\"65\"/></mi></mstyle>")
        #expect(try CTFontCopyPostScriptName(#require(runs(regular).first).font) as String == "STIXTwoMath-Regular")
        let rowLevel = try box(own), tokenLevel = try box("<mtext>\(own)</mtext>")
        #expect(rowLevel.width == tokenLevel.width)
        #expect(runs(rowLevel).map(\.glyphs) == runs(tokenLevel).map(\.glyphs))
    }

    @Test("testInvalidAndUnsupportedFormsUseAlt") @MainActor func testInvalidAndUnsupportedFormsUseAlt() throws {
        let font = try selected(), glyph = try id(in: font)
        let fallback = try box("<mtext>fallback</mtext>")
        let badIndices = ["", "0", "-1", "1.5", "0x24", "55296", "57344", "1114112", "999999999999999999999999", "١", String(repeating: " ", count: 65) + "65"]
        for index in badIndices {
            let actual = try box("<mi><mglyph fontfamily=\"\(fontName)\" index=\"\(index)\" alt=\"fallback\"/></mi>")
            #expect(actual.width == fallback.width, Comment(rawValue: index))
            #expect(runs(actual).map(\.glyphs) == runs(fallback).map(\.glyphs), Comment(rawValue: index))
        }
        for name in ["NotAnInstalledMathFont-79", "serif", "\(fontName), serif", String(repeating: "a", count: 257)] {
            let actual = try box("<mi><mglyph fontfamily=\"\(name)\" index=\"65\" alt=\"fallback\"/></mi>")
            #expect(actual.width == fallback.width, Comment(rawValue: name))
        }
        for attributes in ["width=\"2em\"", "height=\"2em\"", "valign=\"0\"", "src=\"\"", "src=\"missing\""] {
            #expect(try box("<mi>\(markup(attributes: attributes))</mi>").width == fallback.width, Comment(rawValue: attributes))
        }
        for variant in ["script", "double-struck", "sans-serif", "monospace"] {
            let actual = try box("<mi mathvariant=\"\(variant)\">\(markup())</mi>")
            let expected = try box("<mtext mathvariant=\"\(variant)\">fallback</mtext>")
            #expect(actual.width == expected.width, Comment(rawValue: variant))
        }
        #expect(try box("<mi><mglyph fontfamily=\"\(fontName)\"/></mi>").width == box("<mtext>▯</mtext>").width)
    }

    @Test("testSourcePrecedenceEvenWhenProviderCannotResolveIt") @MainActor func testSourcePrecedenceEvenWhenProviderCannotResolveIt() throws {
        let font = try selected(), glyph = try id(in: font)
        let context = CGContext(data: nil, width: 7, height: 11, bitsPerComponent: 8, bytesPerRow: 28,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let image = try #require(context.makeImage())
        let provider = MathImageProvider { $0 == "image" ? image : nil }
        let found = try box("<mi>\(markup(attributes: "src=\"image\""))</mi>", images: provider)
        #expect(found.width == 7)
        #expect(found.ascent == 11)
        #expect(runs(found).isEmpty)
        for src in ["", "missing"] {
            let missing = try box("<mi>\(markup(attributes: "src=\"\(src)\""))</mi>", images: provider)
            #expect(try missing.width == box("<mtext>fallback</mtext>").width)
        }
    }

    @Test("testMixedTextBackgroundAndRootInk") @MainActor func testMixedTextBackgroundAndRootInk() throws {
        let font = try selected(), glyph = try id(106, in: font) // j has descent and may overhang.
        let legacy = markup(106, attributes: "mathbackground=\"yellow\"")
        let actual = try box("<mtext>a\(legacy)b</mtext>")
        let parts = try [box("<mtext>a</mtext>"), box("<mtext>\(legacy)</mtext>"), box("<mtext>b</mtext>")]
        #expect(abs(actual.width - (parts.reduce(0) { $0 + $1.width })) <= 1e-8)
        #expect(runs(actual).count == 3)
        let drawn = try layout("<mi>\(legacy)</mi>")
        let ink = try #require(ink(drawn))
        #expect(ink.width > 0)
        #expect(ink.height > 0)
        #expect(ink.minX >= -0.5)
        #expect(ink.maxX <= drawn.width + 0.5)
        #expect(ink.maxY <= drawn.ascent + 0.5)
        #expect(ink.minY >= -drawn.descent - 0.5)
    }

    @Test("testZeroAdvanceCombiningGlyphAndOperatorSize") @MainActor func testZeroAdvanceCombiningGlyphAndOperatorSize() throws {
        let name = "STIXTwoMath-Regular"
        let font = CTFontCreateWithName(name as CFString, 20, nil)
        #expect(CTFontCopyPostScriptName(font) as String == name)
        let character: UniChar = 0x302, glyph = try id(character, in: font)
        var rawGlyph = glyph, rect = CGRect.zero, advance = CGSize.zero
        CTFontGetBoundingRectsForGlyphs(font, .horizontal, &rawGlyph, &rect, 1)
        CTFontGetAdvancesForGlyphs(font, .horizontal, &rawGlyph, &advance, 1)
        #expect(advance.width == 0)
        let mark = "<mglyph fontfamily=\"\(name)\" index=\"\(character)\" alt=\"fallback\"/>"
        let actual = try box("<mi>\(mark)</mi>")
        #expect(actual.width == rect.width)
        #expect(try abs(#require(actual.inkBounds).minX - 0) <= 1e-8)
        #expect(try #require(runs(actual).first).positions == [CGPoint(x: -rect.minX, y: 0)])
        let rawFont = try selected(), ordinary = try id(in: rawFont)
        let tokenBox = try box("<mtext>\(markup())</mtext>")
        for attributes in ["", "stretchy=\"false\" largeop=\"false\""] {
            let authored = try box("<mo displaystyle=\"true\" \(attributes)>\(markup())</mo>")
            #expect(authored.width == tokenBox.width)
            #expect(authored.height == tokenBox.height)
            #expect(runs(authored).map(\.glyphs) == runs(tokenBox).map(\.glyphs))
        }
        // Explicit #80 opt-ins apply to legacy glyphs too, preserving their glyph while
        // changing whole-token geometry through the font matrix rather than Unicode shaping.
        let enlarged = try box("<mo stretchy=\"true\" largeop=\"true\" displaystyle=\"true\">\(markup())</mo>")
        #expect(enlarged.height > tokenBox.height)
        #expect(enlarged.width > tokenBox.width)
        #expect(runs(enlarged).map(\.glyphs) == runs(tokenBox).map(\.glyphs))
        #expect(CTFontGetMatrix(try #require(runs(enlarged).first).font) != CGAffineTransform.identity)
    }

    @Test("testNestedGlyphsShareTheFormulaNodeBudget") @MainActor func testNestedGlyphsShareTheFormulaNodeBudget() throws {
        let font = try selected(), glyph = try id(in: font)
        let leaf = MathMLNode(name: "mglyph", attributes: ["fontfamily": fontName, "index": "65"])
        func root(_ first: Int, _ second: Int) -> MathMLNode {
            MathMLNode(name: "math", children: [
                MathMLNode(name: "mtext", children: Array(repeating: leaf, count: first)),
                MathMLNode(name: "mtext", children: Array(repeating: leaf, count: second)),
            ])
        }
        let style = MathStyle(fontSize: 1, color: black)
        // Three containers plus these glyphs: exactly 20,000 source nodes, then one more.
        #expect(throws: Never.self) { try MathLayout(root(9_998, 9_999), style: style) }
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(root(9_999, 9_999), style: style) }
        // Each token is below its local glyph bound; the formula's combined count still applies.
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(root(10_001, 10_001), style: style) }
    }

    @Test("testTraversalAndTextBudgets") @MainActor func testTraversalAndTextBudgets() throws {
        let font = try selected(), glyph = try id(in: font)
        let leaf = MathMLNode(name: "mglyph", attributes: ["fontfamily": fontName, "index": "65"])
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(MathMLNode(name: "math", children: Array(repeating: leaf, count: MathLimits.nodes)),
                                                  style: MathStyle(fontSize: 1, color: black)) }
        let body = "<mtext>\(String(repeating: "a", count: MathLimits.textLength))\(markup())</mtext>"
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try box(body) }
    }
}
