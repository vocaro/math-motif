import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// MathML 3 3.1.5: progression reverses, vertical shifts and child glyphs do not.
@Suite(.timeLimit(.minutes(10))) struct RTLSchemaTests {
    private func space(_ width: Int, _ color: String = "red", height: Int = 10) -> String {
        "<mspace width='\(width)px' height='\(height)px' mathbackground='\(color)'/>"
    }

    private func box(_ body: String, rtl: Bool, font: String? = nil) throws -> MathBox {
        try innerBox(mathML(body, attributes: "dir='\(rtl ? "rtl" : "ltr")'"), font: font)
    }

    private func rectangles(_ box: MathBox, origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .rect(let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let child, let point): rectangles(child, origin: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    private func runs(_ box: MathBox) -> [GlyphRun] {
        box.items.flatMap { item -> [GlyphRun] in
            switch item {
            case .glyphs(let run): [run]
            case .box(let child, _): runs(child)
            default: []
            }
        }
    }

    @Test("testSubSupAndMultiscriptSlotsHaveNumericRTLGeometry") @MainActor func testSubSupAndMultiscriptSlotsHaveNumericRTLGeometry() throws {
        let base = space(40, "black")
        let scriptSpace = constant(\.spaceAfterScript)
        for name in ["msub", "msup", "msubsup", "mmultiscripts"] {
            let pair = name == "msubsup" || name == "mmultiscripts"
            let body = "<\(name)>\(base)\(space(10))\(pair ? space(20, "blue") : "")</\(name)>"
            let ltr = try box(body, rtl: false), rtl = try box(body, rtl: true)
            let expectedWidth = 40 + (pair ? 20 : 10) + scriptSpace
            #expect(abs(rtl.width - expectedWidth) <= 0.001, Comment(rawValue: name))
            let a = rectangles(ltr), b = rectangles(rtl)
            #expect(a.count == b.count)
            #expect(abs(b[0].minX - (expectedWidth - 40)) <= 0.001)
            #expect(abs(b[1].minX - (expectedWidth - 50)) <= 0.001)
            if pair { #expect(abs(b[2].minX - scriptSpace) <= 0.001) }
            for (left, right) in zip(a, b) {
                #expect(abs(right.minX - (rtl.width - left.maxX)) <= 0.001)
                #expect(abs(right.minY - left.minY) <= 0.001)
            }
            #expect(abs(rtl.ascent - ltr.ascent) <= 0.001)
            #expect(abs(rtl.descent - ltr.descent) <= 0.001)
        }
        let body = "<mmultiscripts>\(base)\(space(10))<none/>\(space(20, "blue"))<none/>"
            + "<mprescripts/>\(space(30, "lime"))<none/>\(space(15, "black"))<none/></mmultiscripts>"
        let rtl = try box(body, rtl: true), r = rectangles(rtl)
        #expect(abs(rtl.width - (115 + 4 * scriptSpace)) <= 0.001)
        // Prescript source order progresses toward the base; postscripts progress away.
        #expect(r[0].minX > r[1].minX)
        #expect(r[1].minX > r[2].maxX)
        #expect(abs(r[2].minX - r[3].maxX) <= 0.001)
        #expect(r[3].minX > r[4].maxX)
        let ltr = try box(body, rtl: false)
        for (a, b) in zip(rectangles(ltr), r) { #expect(abs(b.minX - (rtl.width - a.maxX)) <= 0.001) }
    }

    @Test("testRadicalIndexBarAndBeveledFractionReverseOnlyHorizontalPlacement") @MainActor func testRadicalIndexBarAndBeveledFractionReverseOnlyHorizontalPlacement() throws {
        for font in [nil, "Helvetica"] {
            for body in ["<msqrt>\(space(50))</msqrt>", "<mroot>\(space(50))\(space(12, "blue"))</mroot>",
                         "<mfrac bevelled='true'>\(space(30))\(space(45, "blue"))</mfrac>"] {
                let ltr = try box(body, rtl: false, font: font), rtl = try box(body, rtl: true, font: font)
                #expect(abs(rtl.width - ltr.width) <= 0.001)
                #expect(abs(rtl.ascent - ltr.ascent) <= 0.001)
                #expect(abs(rtl.descent - ltr.descent) <= 0.001)
                for (a, b) in zip(rectangles(ltr), rectangles(rtl)) {
                    #expect(abs(b.minX - (rtl.width - a.maxX)) <= 0.001, Comment(rawValue: body))
                    #expect(abs(b.minY - a.minY) <= 0.001, Comment(rawValue: body))
                }
                let r = rectangles(rtl)
                if body.contains("mroot") {
                    #expect(r[0].minX > r.last!.maxX, "index is to the right of the radicand")
                    #expect(r[0].minY > 0)
                } else if body.contains("bevelled") {
                    #expect(r[0].minX > r[1].minX, "numerator leads on the right")
                } else { #expect(abs(r.last!.minX - 0) <= 0.001) }
            }
        }
    }

    /// Compare a reflected draw of the decoration alone with the RTL decoration's draw.
    /// This exercises font variants, large assemblies and stroked fallback contours.
    @Test("testRadicalSignContoursReflectForNaturalTallAndFallbackSigns") @MainActor func testRadicalSignContoursReflectForNaturalTallAndFallbackSigns() throws {
        for font in [nil, "Helvetica"] {
            for height: CGFloat in [10, 300] {
                let radical = "<msqrt><mspace width='45px' height='\(height)px'/></msqrt>"
                let ltr = try box(radical, rtl: false, font: font), rtl = try box(radical, rtl: true, font: font)
                func pixels(_ box: MathBox, reflected: Bool) -> (pixels: [UInt8], width: Int) {
                    let scale: CGFloat = 4, margin: CGFloat = 4
                    let width = Int(ceil((box.width + 2 * margin) * scale))
                    let height = Int(ceil((box.height + 2 * margin) * scale))
                    let canvas = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                                           bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
                                           bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue)!
                    canvas.scaleBy(x: scale, y: scale)
                    canvas.translateBy(x: margin + (reflected ? box.width : 0), y: margin + box.descent)
                    if reflected { canvas.scaleBy(x: -1, y: 1) }
                    box.draw(in: canvas, at: .zero)
                    return (Array(UnsafeBufferPointer(start: canvas.data!.assumingMemoryBound(to: UInt8.self), count: width * height)), width)
                }
                let expected = pixels(ltr, reflected: true), actual = pixels(rtl, reflected: false)
                #expect(actual.pixels.count == expected.pixels.count)
                let mass = expected.pixels.reduce(0) { $0 + Int($1) }
                #expect(mass > 1000)
                // Drawing font outlines and drawing glyphs differ in hinting, especially
                // on assembly stems. Permit one device pixel (0.25 pt) in either direction.
                func unmatched(_ a: [UInt8], _ b: [UInt8], width: Int) -> Int {
                    a.indices.filter { index in
                        guard a[index] > 128 else { return false }
                        for dy in -1...1 {
                            for dx in -1...1 {
                                let x = index % width + dx, neighbor = index + dy * width + dx
                                if x >= 0, x < width, b.indices.contains(neighbor), b[neighbor] > 128 { return false }
                            }
                        }
                        return true
                    }.count
                }
                #expect(unmatched(actual.pixels, expected.pixels, width: actual.width) == 0)
                #expect(unmatched(expected.pixels, actual.pixels, width: expected.width) == 0)
            }
        }
    }

    @Test("testLeadingPaddingPhysicalFractionAlignmentAndEnclosureSides") @MainActor func testLeadingPaddingPhysicalFractionAlignmentAndEnclosureSides() throws {
        let padded = "<mpadded width='80px' lspace='10px' voffset='3px'>\(space(30))</mpadded>"
        let p = rectangles(try box(padded, rtl: true))
        #expect(abs(p[0].minX - 40) <= 0.001)
        #expect(abs(p[0].minY - 3) <= 0.001)
        for alignment in ["left", "right"] {
            let body = "<mfrac numalign='\(alignment)'>\(space(20))\(space(50, "blue"))</mfrac>"
            let ltr = rectangles(try box(body, rtl: false)), rtl = rectangles(try box(body, rtl: true))
            #expect(abs(rtl[1].minX - ltr[1].minX) <= 0.001, "physical numalign \(alignment)")
        }
        for notation in ["longdiv", "actuarial", "madruwb", "radical box", "phasorangle"] {
            let body = "<menclose notation='\(notation)'>\(space(40))</menclose>"
            let ltr = try box(body, rtl: false), rtl = try box(body, rtl: true)
            #expect(abs(rectangles(rtl)[0].minX - (rtl.width - rectangles(ltr)[0].maxX)) <= 0.001)
            let a = try #require(ltr.inkBounds), b = try #require(rtl.inkBounds)
            #expect(abs(b.minX - (rtl.width - a.maxX)) <= 0.001)
            #expect(abs(b.maxX - (rtl.width - a.minX)) <= 0.001)
        }
        for notation in ["left", "right", "updiagonalstrike", "downdiagonalstrike", "updiagonalarrow", "northeastarrow"] {
            let body = "<menclose notation='\(notation)'>\(space(40))</menclose>"
            let ltr = try box(body, rtl: false), rtl = try box(body, rtl: true)
            #expect(ltr.inkBounds == rtl.inkBounds, "physical notation \(notation)")
        }
    }

    @Test("testRTLFallbackFencesKeepTheirPhysicalOpeningAndClosingShapes") @MainActor func testRTLFallbackFencesKeepTheirPhysicalOpeningAndClosingShapes() throws {
        for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("⌈", "⌉"), ("⌊", "⌋")] {
            let body = "<mfenced open='\(open)' close='\(close)'>\(space(40, height: 100))</mfenced>"
            let ltr = try typeset(body, font: "Helvetica")
            let rtl = try typeset("<mstyle dir='rtl'>\(body)</mstyle>", font: "Helvetica")
            #expect(abs(rtl.width - ltr.width) <= 0.001)
            #expect(Rendering(rtl).pixels == Rendering(ltr).pixels, "physical fences \(open)\(close)")
        }
    }

    @Test("testArabicHebrewTokenMarksKeepTheirLocalShapedCoordinates") @MainActor func testArabicHebrewTokenMarksKeepTheirLocalShapedCoordinates() throws {
        for text in ["ب<malignmark/> 12 אב", "אב<malignmark/> 12 ب"] {
            let token = "<mtext mathbackground='red'>\(text)</mtext>"
            func marked(_ body: String) throws -> (box: MathBox, mark: CGFloat) { try markedBox(mathML(body).children[0], rtl: true) }
            let reference = try marked("<mstyle scriptlevel='1'>\(token)</mstyle>")
            let scripted = try marked("<msup>\(space(40, "black"))\(token)</msup>")
            let scriptRect = try #require(rectangles(scripted.box).last)
            #expect(abs((scripted.mark - scriptRect.minX) - reference.mark) <= 0.001)
            let rootReference = try marked(token)
            let radical = try marked("<msqrt>\(token)</msqrt>")
            let radicand = try #require(rectangles(radical.box).last)
            #expect(abs((radical.mark - radicand.minX) - rootReference.mark) <= 0.001)
        }
    }

    @Test("testUnderOverCenteringAndPhysicalAccentAttachments") @MainActor func testUnderOverCenteringAndPhysicalAccentAttachments() throws {
        for name in ["munder", "mover", "munderover"] {
            let body = "<\(name)>\(space(40))\(space(10))\(name == "munderover" ? space(20, "blue") : "")</\(name)>"
            let ltr = try box(body, rtl: false), rtl = try box(body, rtl: true)
            #expect(rectangles(ltr) == rectangles(rtl), "centered \(name)")
        }
        let accent = "<mover accent='true'><mi dir='ltr'>f</mi><mo dir='ltr'>^</mo></mover>"
        let ltr = try box(accent, rtl: false), rtl = try box(accent, rtl: true)
        #expect(ltr.inkBounds == rtl.inkBounds, "the unchanged f keeps its physical accent attachment")
        for name in ["munder", "mover", "munderover"] {
            let body = "<\(name)><mo movablelimits='true'>∑</mo>\(space(10))\(name == "munderover" ? space(20, "blue") : "")</\(name)>"
            let inline = try box(body, rtl: true), display = try innerBox(mathML(body, display: true, attributes: "dir='rtl'"), display: true)
            let r = rectangles(inline)
            #expect(r[0].maxX < inline.width, "inline movable limit follows on the left")
            #expect(display.height > inline.height)
        }
    }

    @Test("testArabicHebrewAndMixedLocalOverridesPreserveChildShapingAndInk") @MainActor func testArabicHebrewAndMixedLocalOverridesPreserveChildShapingAndInk() throws {
        let bodies = [
            "<msubsup><mi>س</mi><mtext mathcolor='red'>אב 12</mtext><mn>23</mn></msubsup>",
            "<mmultiscripts><mi>א</mi><mi>ب</mi><mn>2</mn><mprescripts/><mi>ج</mi><mn>3</mn></mmultiscripts>",
            "<mroot><mrow><mi>س</mi><mo>+</mo><mi>א</mi></mrow><mn>12</mn></mroot>",
            "<munderover><mo>∫</mo><mtext>אב</mtext><mtext>ب 12</mtext></munderover>",
            "<mfenced><msup><mi>س</mi><mn>2</mn></msup><msqrt><mi>א</mi></msqrt></mfenced>",
            "<mstyle dir='ltr'><msup><mi>f</mi><mn>2</mn></msup><msqrt><mi>س</mi></msqrt></mstyle>",
            "<msup dir='ltr'><mrow dir='rtl'><mi>א</mi><mi>س</mi></mrow><mn>2</mn></msup>",
            "<msqrt><mstyle dir='ltr'><mi>x</mi><mo>+</mo><msup dir='rtl'><mi>س</mi><mn>2</mn></msup></mstyle></msqrt>",
        ]
        for font in [nil, "Helvetica"] {
            for body in bodies {
                for direction in ["rtl", "ltr"] {
                    let root = try mathML(body, attributes: "dir='\(direction)'"), style = MathStyle(fontSize: em, color: black, fontName: font)
                    let layout = try MathLayout(root, style: style)
                    assertBoxCoversInk(layout, "\(direction) \(body)")
                }
            }
        }
        // Numeric text and LTR Latin letters are moved intact; Arabic is shaped exactly as
        // it would be on its own with the same inherited text direction and script level.
        let child = "<mtext mathcolor='red'>ب 12 אב</mtext>"
        let embedded = runs(try box("<msup>\(space(40))\(child)</msup>", rtl: true))
        let reference = runs(try box("<mstyle scriptlevel='1'>\(child)</mstyle>", rtl: true))
        #expect(embedded.count == reference.count)
        for (a, b) in zip(embedded, reference) {
            #expect(a.reflectionWidth == nil, "token glyphs keep their shaped orientation")
            #expect(a.glyphs == b.glyphs)
            let shift = a.positions[0].x - b.positions[0].x, rise = a.positions[0].y - b.positions[0].y
            for (p, q) in zip(a.positions, b.positions) {
                #expect(abs(p.x - q.x - shift) <= 1e-9 && abs(p.y - q.y - rise) <= 1e-9)
            }
            #expect(CTFontCopyPostScriptName(a.font) == CTFontCopyPostScriptName(b.font))
        }
        // A local schema override gives the same placement as the standalone LTR schema.
        let body = "<msup dir='ltr'>\(space(40))\(space(10))</msup>"
        #expect(rectangles(try box(body, rtl: true)) == rectangles(try box(body, rtl: false)))
    }

    @Test("testExplicitMarksTrackPlacedChildrenInsideSchemataAndTables") @MainActor func testExplicitMarksTrackPlacedChildrenInsideSchemataAndTables() throws {
        let marked = "<mrow>\(space(13, "blue"))<malignmark/>\(space(7))</mrow>"
        let bodies = [
            "<msup>\(space(40))\(marked)</msup>",
            "<mmultiscripts>\(space(40))<none/><none/><mprescripts/>\(marked)<none/></mmultiscripts>",
            "<msqrt>\(marked)</msqrt>", "<mroot>\(space(40))\(marked)</mroot>",
            "<mfrac bevelled='true'>\(marked)\(space(40))</mfrac>",
            "<mover>\(space(40))\(marked)</mover>",
            "<mpadded width='80px' lspace='10px'>\(marked)</mpadded>",
            "<menclose notation='longdiv'>\(marked)</menclose>",
        ]
        for body in bodies {
            let node = try mathML(body).children[0]
            let (result, mark) = try markedBox(node, rtl: true)
            let blue = try #require(rectangles(result).first { abs($0.width - 13) < 0.001 })
            #expect(abs(mark - blue.minX) <= 0.001, Comment(rawValue: body))
            // Structural marks remain useful to an outer group; alignment moves the whole
            // schema rather than splitting a script, bar or enclosure from its child.
            let table = "<mtable rowspacing='0'><mtr><mtd><maligngroup/>\(body)</mtd></mtr>"
                + "<mtr><mtd><maligngroup/><mrow>\(space(13, "blue"))<malignmark/>\(space(45))</mrow></mtd></mtr></mtable>"
            let rects = rectangles(try box(table, rtl: true)).filter { abs($0.width - 13) < 0.001 }
            #expect(rects.count == 2)
            #expect(abs(rects[0].minX - rects[1].minX) <= 0.001, Comment(rawValue: body))
            assertBoxCoversInk(try typeset("<mstyle dir='rtl'>\(table)</mstyle>"), body)
        }
    }

    @Test("testRTLWrappedSchemasFitTheirReportedMinimumAndKeepInkContained") @MainActor func testRTLWrappedSchemasFitTheirReportedMinimumAndKeepInkContained() throws {
        let terms = (0..<6).map { _ in "<mi>س</mi><mo>+</mo><mi>אב</mi>" }.joined(separator: "<mo>+</mo>")
        for body in ["<msup><mrow>\(terms)</mrow><mn>2</mn></msup>", "<msqrt>\(terms)</msqrt>",
                     "<mroot><mrow>\(terms)</mrow><mn>3</mn></mroot>",
                     "<menclose notation='longdiv'>\(terms)</menclose>",
                     "<msup dir='ltr'><mrow>\(terms)</mrow><mn>2</mn></msup>"] {
            let root = try mathML(body, attributes: "dir='rtl'"), style = MathStyle(fontSize: em, color: black)
            let full = try MathLayout(root, style: style)
            let width = max(full.widestUnbreakableWidth, full.width * 0.45)
            let layout = try MathLayout(root, style: style, maximumWidth: width)
            #expect(layout.width <= width + 0.01, Comment(rawValue: body))
            assertBoxCoversInk(layout, body)
            let minimum = try MathLayout(root, style: style, maximumWidth: layout.widestUnbreakableWidth)
            #expect(minimum.width <= layout.widestUnbreakableWidth + 0.01, Comment(rawValue: body))
            assertBoxCoversInk(minimum, body)
        }
    }
}
