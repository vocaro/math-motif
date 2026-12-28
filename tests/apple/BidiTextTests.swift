import CoreGraphics
import CoreText
import CryptoKit
import Foundation
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct BidiTextTests: MathTestCase {
    let fontName = "MathMLBidiTest-Regular"

    init() throws {
        let url = try #require(Bundle.module.url(forResource: "MathMLBidiTest", withExtension: "ttf",
                                                 subdirectory: "fixtures/fonts"))
        #expect(SHA256.hash(data: try Data(contentsOf: url)).map { String(format: "%02x", $0) }.joined() == "bb045c01ab5c80d784fa71d299d0828ab572b2a8ced8563e33b595a5a56fed78")
        var error: Unmanaged<CFError>?
        if !CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error) {
            #expect(CFErrorGetCode(try #require(error).takeRetainedValue()) == CTFontManagerError.alreadyRegistered.rawValue)
        }
        #expect(CTFontCopyPostScriptName(CTFontCreateWithName(fontName as CFString, 20, nil)) as String == fontName)
    }

    func rows(_ text: String, width: CGFloat, direction: String? = nil) throws -> [MathLayout.Row] {
        let root = MathMLNode(name: "math", attributes: direction.map { ["dir": $0] } ?? [:],
                              children: [MathMLNode(name: "mtext", text: text)])
        return try MathLayout(root, style: MathStyle(fontSize: 20, color: black, fontName: fontName), maximumWidth: width).rows
    }

    /// Decode fixture glyph names from its pinned glyph order, never from the shaping result.
    /// Sorting by draw coordinates verifies the visual order, independent of CTRun enumeration.
    func visualGlyphs(_ box: MathBox) -> [String] {
        let chars = Array(" ABCDEF1234().-+אבגדהוبت".unicodeScalars)
        var names = [".notdef"] + chars.map { $0 == " " ? "space" : String(format: "uni%04X", $0.value) }
        for name in ["uni0628", "uni062A"] { for form in ["isol", "init", "medi", "fina"] { names.append("\(name).\(form)") } }
        var placed: [(CGFloat, String)] = []
        func visit(_ box: MathBox, _ x: CGFloat) {
            for item in box.items {
                switch item {
                case .box(let child, let point): visit(child, x + point.x)
                case .glyphs(let run):
                    for (glyph, position) in zip(run.glyphs, run.positions) {
                        // CoreText emits its invisible glyph sentinel for bidi controls.
                        guard glyph != .max else { continue }
                        placed.append((x + position.x, Int(glyph) < names.count ? names[Int(glyph)] : "other"))
                    }
                default: break
                }
            }
        }
        visit(box, 0)
        return placed.sorted { $0.0 < $1.0 }.map(\.1).filter { $0 != ".notdef" }
    }

    /// The glyphs of a row of two letters. The space a line breaks at may hang outside the row, and takes no room in it.
    private func visibleGlyphs(_ row: MathLayout.Row, sourceLocation: SourceLocation = #_sourceLocation) -> [String] {
        #expect(abs(row.width - 20) <= 0.001, sourceLocation: sourceLocation)
        return visualGlyphs(row.box).filter { $0 != "space" }
    }

    func names(_ text: String) -> [String] {
        text.unicodeScalars.map { $0 == " " || $0 == "\u{A0}" || $0 == "\u{202F}" ? "space" : String(format: "uni%04X", $0.value) }
    }

    private func attachmentLines(_ body: String, width: CGFloat, direction: String = "rtl") throws -> MathLayout {
        let bitmap = CGContext(data: nil, width: 2, height: 2, bitsPerComponent: 8, bytesPerRow: 8,
                               space: CGColorSpace(name: CGColorSpace.sRGB)!,
                               bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        bitmap.setFillColor(black); bitmap.fill(CGRect(x: 0, y: 0, width: 2, height: 2))
        let icon = bitmap.makeImage()!
        var root = try node(body); root.attributes["dir"] = direction
        return try MathLayout(root, style: MathStyle(fontSize: 20, color: black, fontName: fontName,
                                                     imageProvider: MathImageProvider { _ in icon }), maximumWidth: width)
    }

    private func attachmentRects(_ box: MathBox, at point: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .box(let child, let position):
                attachmentRects(child, at: CGPoint(x: point.x + position.x, y: point.y + position.y))
            case .image(_, let rect, _): [rect.offsetBy(dx: point.x, dy: point.y)]
            default: []
            }
        }
    }

    private func fillRects(_ box: MathBox, x: CGFloat = 0) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .box(let child, let position): fillRects(child, x: x + position.x)
            case .rect(let rect, _): [rect.offsetBy(dx: x, dy: 0)]
            default: []
            }
        }
    }

    @Test("testRTLImageParagraphUsesLogicalRangesAndIndependentVisualOrder") @MainActor func testRTLImageParagraphUsesLogicalRangesAndIndependentVisualOrder() throws {
        let body = "<mtext>אב <mglyph src='first' width='13px' height='9px' valign='-3px'/> גד EF</mtext>"
        let output = try attachmentLines(body, width: 63)
        #expect(output.rows.count == 2)
        #expect(abs(output.rows[0].box.width - 63) <= 0.001)
        #expect(visualGlyphs(output.rows[0].box) == names("דג  בא"))
        #expect(visualGlyphs(output.rows[1].box) == names("EF"))
        #expect(attachmentRects(output.rows[0].box) == [CGRect(x: 25, y: -3, width: 13, height: 9)])
        #expect(abs(output.widestUnbreakableWidth - 20) <= 0.001)
        let retried = try attachmentLines(body, width: output.widestUnbreakableWidth)
        #expect(retried.rows.allSatisfy { $0.box.width <= output.widestUnbreakableWidth + 0.001 })
    }

    @Test("testAdjacentImagesHaveLogicalOwnershipInsideRTLWords") @MainActor func testAdjacentImagesHaveLogicalOwnershipInsideRTLWords() throws {
        let output = try attachmentLines("<mtext>אב <mglyph src='first' width='11px'/><mglyph src='second' width='17px'/> גד</mtext>", width: 0)
        #expect(output.rows.count == 3)
        let rects = attachmentRects(output.rows[1].box).sorted { $0.minX < $1.minX }
        #expect(rects.map(\.width) == [17, 11])
        #expect(rects.map(\.minX) == [0, 17])
        #expect(visualGlyphs(output.rows[0].box) == names("בא"))
        #expect(visualGlyphs(output.rows[2].box) == names("דג"))
    }

    @Test("testDecoratedArabicFallbackParticipatesInParagraphShaping") @MainActor func testDecoratedArabicFallbackParticipatesInParagraphShaping() throws {
        let output = try attachmentLines("<mtext>ABCD <mglyph alt='بت تب' mathbackground='yellow'/> ABCD</mtext>", width: 45)
        #expect(output.rows.count == 3)
        #expect(visualGlyphs(output.rows[1].box) == ["uni0628.fina", "uni062A.init", "space", "uni062A.fina", "uni0628.init"])
        let fills = fillRects(output.rows[1].box)
        #expect(fills.count == 1)
        #expect(abs(fills[0].minX - 0) <= 0.001)
        #expect(abs(fills[0].width - 45) <= 0.001)
        let narrow = try attachmentLines("<mtext>ABCD <mglyph alt='بت تب' mathbackground='yellow'/> ABCD</mtext>", width: 20)
        #expect(narrow.rows.count == 4)
        #expect(visualGlyphs(narrow.rows[1].box) == ["uni062A.fina", "uni0628.init"])
        #expect(visualGlyphs(narrow.rows[2].box) == ["uni0628.fina", "uni062A.init"])
        #expect(narrow.rows.map { fillRects($0.box).count } == [0, 1, 1, 0])
    }

    @Test("testMixedAttachmentsPreserveEdgeWhitespaceNoBreakSpacesAndTokenOverride") @MainActor func testMixedAttachmentsPreserveEdgeWhitespaceNoBreakSpacesAndTokenOverride() throws {
        let body = "<mtext dir='ltr'> אב&#xA0;<mglyph src='icon' width='13px'/> AB </mtext>"
        let output = try attachmentLines(body, width: 0)
        #expect(output.rows.count == 2)
        #expect(output.rows.map { $0.box.width } == [43, 25])
        #expect(visualGlyphs(output.rows[0].box) == names(" בא "))
        #expect(abs((attachmentRects(output.rows[0].box).first?.minX ?? -1) - 30) <= 0.001)
        #expect(visualGlyphs(output.rows[1].box) == names("AB "))
    }

    @Test("testDirectionalOverrideContinuesAcrossMixedAttachmentLines") @MainActor func testDirectionalOverrideContinuesAcrossMixedAttachmentLines() throws {
        let output = try attachmentLines("<mtext>אב &#x202E;AB <mglyph src='icon' width='13px'/> CD&#x202C; גד</mtext>", width: 20)
        #expect(output.rows.count == 5)
        #expect(visibleGlyphs(output.rows[1]) == names("BA"))
        #expect(attachmentRects(output.rows[2].box).count == 1)
        #expect(visibleGlyphs(output.rows[3]) == names("DC"))
        #expect(visualGlyphs(output.rows[4].box) == names("דג"))
    }

    @Test("testLogicalAttachmentDelegatesPreserveExtremeBaselineOffsets") @MainActor func testLogicalAttachmentDelegatesPreserveExtremeBaselineOffsets() throws {
        for valign in [-20, 20] {
            let output = try attachmentLines("<mtext>אב <mglyph src='icon' width='13px' height='8px' valign='\(valign)px'/> גד</mtext>", width: 0)
            #expect(output.rows.count == 3)
            #expect(attachmentRects(output.rows[1].box) == [CGRect(x: 0, y: valign, width: 13, height: 8)])
            let row = output.rows[1].box
            #expect(abs(row.width - 13) <= 0.001)
            #expect(row.ascent >= CGFloat(valign + 8))
            #expect(row.descent >= CGFloat(-valign))
            let ink = try #require(row.inkBounds)
            #expect(ink.minY >= -row.descent)
            #expect(ink.maxY <= row.ascent)
        }
    }

    @Test("testSimpleImageTextRetainsAuthoredEdgeSpaces") @MainActor func testSimpleImageTextRetainsAuthoredEdgeSpaces() throws {
        let output = try attachmentLines("<mtext> AB <mglyph src='icon' width='13px'/> CD </mtext>", width: 0, direction: "ltr")
        #expect(output.rows.count == 3)
        #expect(output.rows.map { $0.box.width } == [25, 13, 25])
        #expect(visualGlyphs(output.rows[0].box) == names(" AB"))
        #expect(visualGlyphs(output.rows[2].box) == names("CD "))
    }

    @Test("testHebrewLinesFollowLogicalWordsAndVisualBidiOrder") @MainActor func testHebrewLinesFollowLogicalWordsAndVisualBidiOrder() throws {
        let output = try rows("אב גד הו", width: 45)
        #expect(output.count == 2)
        #expect(visualGlyphs(output[0].box) == names("דג בא"))
        #expect(visualGlyphs(output[1].box) == names("וה"))
        #expect(abs(output[0].box.width - 45) <= 0.001)
        #expect(abs(output[1].box.width - 20) <= 0.001)
    }

    @Test("testArabicContextualFormsAreReshapedOnEachLine") @MainActor func testArabicContextualFormsAreReshapedOnEachLine() throws {
        let output = try rows("بت تب بت", width: 45)
        #expect(output.count == 2)
        #expect(visualGlyphs(output[0].box) == ["uni0628.fina", "uni062A.init", "space", "uni062A.fina", "uni0628.init"])
        #expect(visualGlyphs(output[1].box) == ["uni062A.fina", "uni0628.init"])
        #expect(abs(output[0].box.width - 45) <= 0.001)
    }

    @Test("testMixedNumbersPunctuationAndInheritedParagraphDirection") @MainActor func testMixedNumbersPunctuationAndInheritedParagraphDirection() throws {
        let rtl = try rows("אב 12 גד EF", width: 70, direction: "rtl")
        #expect(rtl.count == 2)
        #expect(visualGlyphs(rtl[0].box) == names("דג 12 בא"))
        #expect(visualGlyphs(rtl[1].box) == names("EF"))
        #expect(visualGlyphs(try #require(rows("אב - AB", width: 100, direction: "rtl").first).box) == names("AB - בא"))
        #expect(visualGlyphs(try #require(rows("אב - AB", width: 100, direction: "ltr").first).box) == names("בא - AB"))
        #expect(visualGlyphs(try #require(rows("אב (12)", width: 100, direction: "rtl").first).box) == names("(12) בא"))
    }

    @Test("testDirectionalEmbeddingAndIsolateSurviveLineBoundary") @MainActor func testDirectionalEmbeddingAndIsolateSurviveLineBoundary() throws {
        // RLO begins on the preceding line: CD must still reverse to DC on the next.
        let embedded = try rows("אב \u{202E}AB CD\u{202C} גד", width: 20, direction: "rtl")
        #expect(embedded.count == 4)
        #expect(visualGlyphs(embedded[0].box) == names("בא"))
        #expect(visibleGlyphs(embedded[1]) == names("BA"))
        #expect(visibleGlyphs(embedded[2]) == names("DC"))
        #expect(visualGlyphs(embedded[3].box) == names("דג"))
        let isolated = try rows("אב \u{2066}AB CD\u{2069} גד", width: 20, direction: "rtl")
        #expect(isolated.count == 4)
        #expect(visibleGlyphs(isolated[1]) == names("AB"))
        #expect(visibleGlyphs(isolated[2]) == names("CD"))
    }

    @Test("testNoBreakSpacesDrawingAndReportedMinimum") @MainActor func testNoBreakSpacesDrawingAndReportedMinimum() throws {
        for space in ["\u{A0}", "\u{202F}"] {
            let root = MathMLNode(name: "math", attributes: ["dir": "rtl"], children: [MathMLNode(name: "mtext", text: "אב\(space)גד הו")])
            let style = MathStyle(fontSize: 20, color: black, fontName: fontName)
            let output = try MathLayout(root, style: style, maximumWidth: 0)
            #expect(output.rows.count == 2)
            #expect(abs(output.widestUnbreakableWidth - 45) <= 0.001)
            let fitted = try MathLayout(root, style: style, maximumWidth: output.widestUnbreakableWidth)
            #expect(fitted.width <= output.widestUnbreakableWidth + 0.001)
            assertBoxCoversInk(output, "RTL no-break space")
        }
    }

    @Test("testFallbackFontsAndNeighborGeometry") @MainActor func testFallbackFontsAndNeighborGeometry() throws {
        var fonts: Set<String> = []
        func collect(_ box: MathBox) {
            for item in box.items {
                if case .glyphs(let run) = item { fonts.insert(CTFontCopyPostScriptName(run.font) as String) }
                if case .box(let child, _) = item { collect(child) }
            }
        }
        for row in try rows("אב Ω גד", width: 25) { collect(row.box) }
        #expect(fonts.contains(fontName))
        #expect(fonts.count > 1, "The Greek symbol must retain its CoreText fallback font")
        let root = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: "אב Ω גד"), MathMLNode(name: "mi", text: "A")])
        let style = MathStyle(fontSize: 20, color: black, fontName: fontName)
        for width: CGFloat in [0, 30, 55, 100] {
            let output = try MathLayout(root, style: style, maximumWidth: width)
            #expect(output.width <= max(width, output.widestUnbreakableWidth) + 0.001)
            assertBoxCoversInk(output, "RTL fallback \(width)")
        }
    }

    @Test("testAuthorOuterSpacesSurviveFormulaBreaksAndKeepNeighborPlacement") @MainActor func testAuthorOuterSpacesSurviveFormulaBreaksAndKeepNeighborPlacement() throws {
        let style = MathStyle(fontSize: 20, color: black, fontName: fontName)
        for neighbor in [false, true] {
            var children = [MathMLNode(name: "mtext", text: " אב גד ")]
            if neighbor { children.append(MathMLNode(name: "mi", attributes: ["mathvariant": "normal"], text: "A")) }
            children += [MathMLNode(name: "mo", attributes: ["linebreak": "newline"], text: "+"), MathMLNode(name: "mi", text: "B")]
            let root = MathMLNode(name: "math", children: children)
            let output = try MathLayout(root, style: style)
            #expect(output.rows.count == 2)
            #expect(abs(output.rows[0].width - (neighbor ? 65 : 55)) <= 0.001)
            #expect(visualGlyphs(output.rows[0].box) == names(neighbor ? " דג בא A" : " דג בא "))
        }
        let split = try rows(" אב גד ", width: 25)
        #expect(split.map { $0.box.width } == [25, 25])
    }

    @Test("testASCIIParagraphEdgeSpacesSurviveFormulaAndWordBreaks") @MainActor func testASCIIParagraphEdgeSpacesSurviveFormulaAndWordBreaks() throws {
        let style = MathStyle(fontSize: 20, color: black, fontName: fontName)
        let root = MathMLNode(name: "math", children: [
            MathMLNode(name: "mi", text: "A"),
            MathMLNode(name: "mspace", attributes: ["linebreak": "newline"]),
            MathMLNode(name: "mtext", text: " AB CD "),
            MathMLNode(name: "mspace", attributes: ["linebreak": "newline"]),
            MathMLNode(name: "mi", text: "B"),
        ])
        let output = try MathLayout(root, style: style).rows
        #expect(output.count == 3)
        #expect(abs(output[1].box.width - 55) <= 0.001)
        #expect(visualGlyphs(output[1].box).filter { $0 != "space" } == names("ABCD"))
        let split = try rows(" AB CD ", width: 25)
        #expect(split.map { $0.box.width } == [25, 25])
        #expect(visualGlyphs(split[0].box) == names(" AB"))
        #expect(visualGlyphs(split[1].box) == names("CD "))
    }

    @Test("testStackNumericParenthesesStayLTRUnderInheritedRTLTextDirection") @MainActor func testStackNumericParenthesesStayLTRUnderInheritedRTLTextDirection() throws {
        let root = MathMLNode(name: "math", attributes: ["dir": "rtl"], children: [
            MathMLNode(name: "mstack", children: [MathMLNode(name: "mn", text: "(12)")]),
        ])
        let box = try innerBox(root, size: 20, font: fontName)
        #expect(visualGlyphs(box) == names("(12)"))
    }

    @Test("testDecoratedTextRetainsItsBackgroundWhenTheFormulaBreaks") @MainActor func testDecoratedTextRetainsItsBackgroundWhenTheFormulaBreaks() throws {
        let root = MathMLNode(name: "math", children: [
            MathMLNode(name: "mtext", attributes: ["mathbackground": "lime"], text: "אב גד"),
            MathMLNode(name: "mo", attributes: ["linebreak": "newline"], text: "+"),
            MathMLNode(name: "mi", text: "A"),
        ])
        let output = try MathLayout(root, style: MathStyle(fontSize: 20, color: black, fontName: fontName), maximumWidth: 25)
        #expect(output.rows.count == 3)
        #expect(Rendering(output).bounds(.green) != nil)
        assertBoxCoversInk(output, "decorated RTL text")
    }

    @Test("testWorkBoundIsEnforcedForAParagraphWithinInputAndExtentBounds") @MainActor func testWorkBoundIsEnforcedForAParagraphWithinInputAndExtentBounds() throws {
        let root = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: String(repeating: "אב ", count: 2_000))])
        #expect(throws: MathLayoutError.limitExceeded(.textWork)) { try MathLayout(root, style: MathStyle(fontSize: 1, color: black, fontName: fontName), maximumWidth: 0.5) }
    }

    @Test("testSimpleLTRFallbackFontsAndInheritedRTLContext") @MainActor func testSimpleLTRFallbackFontsAndInheritedRTLContext() throws {
        let text = "AB office CD"
        var fonts: Set<String> = []
        for width: CGFloat in [0, 45, 100] {
            let inherited = try rows(text, width: width), rtl = try rows(text, width: width, direction: "rtl")
            #expect(inherited.map(\.width) == rtl.map(\.width))
            for row in inherited {
                for item in placedItems(row.box) {
                    if case .glyphs(let run) = item { fonts.insert(CTFontCopyPostScriptName(run.font) as String) }
                }
            }
        }
        #expect(fonts.contains(fontName))
        #expect(fonts.count > 1, "a word the font lacks is drawn in a fallback font")
    }

    @Test("testSameWordsInAnotherColorKeepTheirColorWhenBroken") @MainActor func testSameWordsInAnotherColorKeepTheirColorWhenBroken() throws {
        let words = "אב גד הו"
        let red = CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)
        let root = MathMLNode(name: "math", children: [
            MathMLNode(name: "mtext", text: words),
            MathMLNode(name: "mspace", attributes: ["linebreak": "newline"]),
            MathMLNode(name: "mtext", attributes: ["mathcolor": "#ff0000"], text: words),
        ])
        let lines = try MathLayout(root, style: MathStyle(fontSize: 20, color: black, fontName: fontName), maximumWidth: 45)
        func colors(_ box: MathBox) -> [CGColor] {
            box.items.flatMap { item -> [CGColor] in
                switch item {
                case .glyphs(let run): [run.color]
                case .box(let child, _): colors(child)
                default: []
                }
            }
        }
        let rowColors = lines.rows.map { colors($0.box) }
        #expect(lines.rows.count > 2)
        #expect(rowColors.allSatisfy { !$0.isEmpty && ($0.allSatisfy { $0 == black } || $0.allSatisfy { $0 == red }) })
        #expect(rowColors.filter { $0.first == black }.count == rowColors.filter { $0.first == red }.count)
    }

    @Test("testLTRTokenWordsKeepTheirOrderInsideBrokenRTLMathematicalRows") @MainActor func testLTRTokenWordsKeepTheirOrderInsideBrokenRTLMathematicalRows() throws {
        func positions(_ box: MathBox, x: CGFloat = 0) -> [CGFloat] {
            box.items.flatMap { item -> [CGFloat] in
                switch item {
                case .glyphs(let run): run.positions.map { x + $0.x }
                case .box(let child, let point): positions(child, x: x + point.x)
                default: []
                }
            }.sorted()
        }
        let style = MathStyle(fontSize: 20, color: black, fontName: fontName)
        let children = [MathMLNode(name: "mtext", attributes: ["dir": "ltr"], text: "AB CD EF")]
        let root = MathMLNode(name: "math", attributes: ["dir": "rtl"], children: children)
        let lines = try MathLayout(root, style: style, maximumWidth: 45).rows
        #expect(lines.count == 2)
        guard lines.count == 2 else { return }
        #expect(visualGlyphs(lines[0].box) == names("ABCD"))
        #expect(abs(lines[0].box.width - 45) <= 0.001)
        let offsets = positions(lines[0].box)
        #expect(abs((offsets[2] - offsets[1]) - 15) <= 0.001, "the separator retains its five-point advance")
        #expect(visualGlyphs(lines[1].box) == names("EF"))

        let mixed = MathMLNode(name: "math", attributes: ["dir": "rtl"], children: [
            MathMLNode(name: "mtext", attributes: ["dir": "ltr"], text: "AB CD"),
            MathMLNode(name: "mo", attributes: ["linebreak": "newline"], text: "+"),
            MathMLNode(name: "mtext", attributes: ["dir": "ltr"], text: "EF"),
        ])
        let broken = try MathLayout(mixed, style: style, maximumWidth: 45).rows
        #expect(broken.count == 2)
        guard broken.count == 2 else { return }
        #expect(visualGlyphs(broken[0].box) == names("ABCD"))
        #expect(abs(broken[0].box.width - 45) <= 0.001)
        #expect(visualGlyphs(broken[1].box) == names("EF+"))
    }

    /// Noto Sans Math has the Arabic letters as symbols and no forms that join them, so a word takes the
    /// font that CoreText falls back to, although the math font has its letters. Here the math font is the
    /// test font under another name, without its substitutions.
    @Test @MainActor func aWordThatTheMathFontCannotJoinTakesTheSystemFont() throws {
        let url = try #require(Bundle.module.url(forResource: "MathMLBidiTest", withExtension: "ttf",
                                                 subdirectory: "fixtures/fonts"))
        var data = try Data(contentsOf: url)
        func replace(_ old: Data, _ new: Data) throws {
            #expect(old.count == new.count)
            var found = 0
            while let range = data.range(of: old) { data.replaceSubrange(range, with: new); found += 1 }
            try #require(found > 0)
        }
        try replace(Data("GSUB".utf8), Data("XSUB".utf8))
        for encoding in [String.Encoding.macOSRoman, .utf16BigEndian] {
            try replace(#require("MathMLBidiTest-".data(using: encoding)), #require("MathMLUnjoined-".data(using: encoding)))
            try replace(#require("MathML Bidi Test".data(using: encoding)), #require("MathML Unjoined ".data(using: encoding)))
        }
        let copy = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID().uuidString).ttf")
        try data.write(to: copy)
        defer { try? FileManager.default.removeItem(at: copy) }
        try #require(CTFontManagerRegisterFontsForURL(copy as CFURL, .process, nil))
        defer { CTFontManagerUnregisterFontsForURL(copy as CFURL, .process, nil) }
        let unjoined = "MathMLUnjoined-Regular"
        try #require(CTFontCopyPostScriptName(CTFontCreateWithName(unjoined as CFString, 20, nil)) as String == unjoined)

        func fonts(_ box: MathBox) -> Set<String> {
            box.items.reduce(into: []) { names, item in
                switch item {
                case .glyphs(let run): names.insert(CTFontCopyPostScriptName(run.font) as String)
                case .box(let child, _): names.formUnion(fonts(child))
                default: break
                }
            }
        }
        func drawn(_ text: String, _ font: String) throws -> MathLayout {
            try MathLayout(MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)]),
                           style: MathStyle(fontSize: 20, color: black, fontName: font))
        }
        let word = try drawn("بت", unjoined), system = try drawn("بت", "STIXTwoMath-Regular")
        #expect(try fonts(#require(word.rows.first).box) == fonts(#require(system.rows.first).box))
        #expect(word.width == system.width)
        #expect(try fonts(#require(drawn("ب", unjoined).rows.first).box) == [unjoined])
    }
}
