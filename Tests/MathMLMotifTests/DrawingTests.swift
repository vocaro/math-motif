import CoreGraphics
import CoreText
import Foundation
@testable import MathMLMotif
import Testing

/// `MathLayout.draw(in:baselineOrigin:)`: where the ink lands, what it does to the host's
/// context, and whether the ink the engine computes is the ink it draws.
@Suite(.timeLimit(.minutes(10))) struct DrawingTests {
    /// Formulas that between them draw every kind of item: glyph runs, rules, stroked paths,
    /// dashed paths, backgrounds, assembled and drawn stretchy operators.
    private let samples: [(body: String, font: String?)] = [
        ("<mi>f</mi><mo>(</mo><mi>x</mi><mo>)</mo><mo>=</mo><mfrac><msqrt><mi>j</mi></msqrt><msup><mi>g</mi><mn>2</mn></msup></mfrac>", nil),
        ("<menclose notation=\"box circle updiagonalstrike\"><mi mathbackground=\"yellow\">x</mi></menclose><merror><mtext>e</mtext></merror>", nil),
        ("<mtable frame=\"dashed\" rowlines=\"solid\" columnlines=\"dashed\"><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>", nil),
        ("<mo>{</mo><mtable><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd></mtr><mtr><mtd><mn>4</mn></mtd></mtr><mtr><mtd><mn>5</mn></mtd></mtr><mtr><mtd><mn>6</mn></mtd></mtr></mtable><mo>}</mo>", nil),
        ("<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mover><mrow><mi>a</mi><mi>b</mi><mi>c</mi></mrow><mo>→</mo></mover><munder><mrow><mi>x</mi><mi>y</mi><mi>z</mi></mrow><mo>⏟</mo></munder>", nil),
        ("<mo>[</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac><mo>]</mo><msqrt><mfrac><mi>a</mi><mi>b</mi></mfrac></msqrt><mover><mrow><mi>a</mi><mi>b</mi><mi>c</mi></mrow><mo>→</mo></mover><mroot><mi>x</mi><mn>3</mn></mroot>", "Helvetica"),
        ("<mo>⟨</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>|</mo><mfrac><mi>c</mi><mi>d</mi></mfrac><mo>⟩</mo><mo>{</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>}</mo><mover><mrow><mi>a</mi><mi>b</mi><mi>c</mi></mrow><mo>⏞</mo></mover><munder><mrow><mi>a</mi><mi>b</mi></mrow><mo>_</mo></munder>", "Helvetica"),
        ("<mtext>速度</mtext><mo>=</mo><mi>α</mi><mfrac bevelled=\"true\"><mi>a</mi><mi>b</mi></mfrac><mmultiscripts><mi>X</mi><mn>1</mn><mn>2</mn><mprescripts/><mn>3</mn><mn>4</mn></mmultiscripts>", nil),
    ]

    private func layouts(display: Bool = true) throws -> [(label: String, layout: MathLayout)] {
        try samples.map { (String($0.body.prefix(60)), try typeset($0.body, display: display, font: $0.font)) }
    }

    // MARK: Where the ink lands

    @Test("testInkFollowsTheBaselineOrigin") @MainActor func testInkFollowsTheBaselineOrigin() throws {
        for (label, layout) in try layouts() {
            let reference = try #require(Rendering(layout).bounds(), Comment(rawValue: label))
            for offset in [CGPoint(x: 7, y: 0), CGPoint(x: 0, y: -5), CGPoint(x: 3.5, y: 6.25), CGPoint(x: -9, y: -4.75)] {
                // Bounds are measured from the origin, so they must not move with it.
                let moved = try #require(Rendering(layout, margin: 30, origin: offset).bounds(), Comment(rawValue: label))
                #expect(abs(moved.minX - reference.minX) <= 0.3, "\(label) moved by \(offset)")
                #expect(abs(moved.maxX - reference.maxX) <= 0.3, "\(label) moved by \(offset)")
                #expect(abs(moved.minY - reference.minY) <= 0.3, "\(label) moved by \(offset)")
                #expect(abs(moved.maxY - reference.maxY) <= 0.3, "\(label) moved by \(offset)")
            }
        }
    }

    @Test("testInkFollowsTheContextsScale") @MainActor func testInkFollowsTheContextsScale() throws {
        for (label, layout) in try layouts() {
            let reference = try #require(Rendering(layout, scale: 4).bounds(), Comment(rawValue: label))
            for scale in [CGFloat(1), 2, 3, 8] {
                let scaled = try #require(Rendering(layout, scale: scale).bounds(), Comment(rawValue: label))
                let pixel = 1 / scale + 0.3
                #expect(abs(scaled.minX - reference.minX) <= pixel, "\(label) at \(scale)x"); #expect(abs(scaled.maxX - reference.maxX) <= pixel, "\(label) at \(scale)x")
                #expect(abs(scaled.minY - reference.minY) <= pixel, "\(label) at \(scale)x"); #expect(abs(scaled.maxY - reference.maxY) <= pixel, "\(label) at \(scale)x")
            }
        }
    }

    /// The root's box is grown from the ink the engine computes, and hosts clip to that box. So
    /// the computed ink must cover the drawn ink, and should not be much larger than it.
    @Test("testComputedInkIsTheDrawnInk") @MainActor func testComputedInkIsTheDrawnInk() throws {
        var cases = samples
        cases += FormulaCorpus.all.map { ($0.markup, nil) }
        for notation in ["box", "roundedbox", "circle", "longdiv", "actuarial", "madruwb", "radical", "updiagonalarrow", "left right", "top bottom", "verticalstrike horizontalstrike"] {
            cases.append(("<menclose notation=\"\(notation)\"><mi>x</mi><mo>+</mo><mi>y</mi></menclose>", nil))
        }
        for (body, font) in cases {
            for display in [false, true] {
                let layout = try typeset(body, display: display, font: font)
                let label = "\(body.prefix(70)) display \(display)"
                guard let drawn = Rendering(layout, scale: 3).bounds() else { continue }
                let computed = try #require(try computedInk(body, display: display, font: font), Comment(rawValue: label))
                #expect(computed.insetBy(dx: -0.6, dy: -0.6).contains(drawn), "drawn ink \(drawn) is outside the computed ink \(computed): \(label)")
                #expect(drawn.insetBy(dx: -1.5, dy: -1.5).contains(computed), "computed ink \(computed) is much larger than the drawn ink \(drawn): \(label)")
            }
        }
    }

    // MARK: Color

    @Test("testTheStylesColorIsUsedAsGiven") @MainActor func testTheStylesColorIsUsedAsGiven() throws {
        let bar = try mathML("<mfrac linethickness=\"10px\"><mspace width=\"2em\" height=\"1ex\"/><mspace width=\"2em\" height=\"1ex\"/></mfrac>", display: true)
        let axis = constant(\.axisHeight)
        func sample(_ color: CGColor) throws -> (red: CGFloat, green: CGFloat, blue: CGFloat, alpha: CGFloat) {
            let layout = try MathLayout(bar, style: MathStyle(fontSize: em, color: color, isDisplay: true))
            return Rendering(layout).color(at: CGPoint(x: layout.width / 2, y: axis))
        }
        let opaque = try sample(CGColor(srgbRed: 0.2, green: 0.4, blue: 0.8, alpha: 1))
        #expect(abs(opaque.red - 0.2) <= 0.02); #expect(abs(opaque.green - 0.4) <= 0.02); #expect(abs(opaque.blue - 0.8) <= 0.02)
        #expect(abs(opaque.alpha - 1) <= 0.01)
        let translucent = try sample(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 0.5))
        #expect(abs(translucent.alpha - 0.5) <= 0.02); #expect(abs(translucent.red - 1) <= 0.03)
        let gray = try sample(CGColor(gray: 0.5, alpha: 1))
        #expect(abs(gray.red - gray.green) <= 0.02); #expect(abs(gray.green - gray.blue) <= 0.02); #expect(abs(gray.alpha - 1) <= 0.01)
        #expect(gray.red > 0.3); #expect(gray.red < 0.75)
        // Glyphs take it too.
        let glyph = Rendering(try MathLayout(mathML("<mi>x</mi>"), style: MathStyle(fontSize: 60, color: CGColor(srgbRed: 0, green: 0.6, blue: 0, alpha: 1))))
        #expect(glyph.bounds(.green) != nil); #expect(glyph.bounds(.black) == nil); #expect(glyph.bounds(.red) == nil)
    }

    // MARK: The host's context

    @Test("testDrawingRestoresTheGraphicsState") @MainActor func testDrawingRestoresTheGraphicsState() throws {
        let layout = try typeset(samples[1].body, display: true)
        let context = try #require(CGContext(data: nil, width: 300, height: 200, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.translateBy(x: 11, y: 13); context.scaleBy(x: 1.5, y: 1.5)
        context.clip(to: CGRect(x: 2, y: 3, width: 150, height: 90))
        let transform = context.ctm, clip = context.boundingBoxOfClipPath
        layout.draw(in: context, baselineOrigin: CGPoint(x: 20, y: 40))
        #expect(context.ctm == transform)
        #expect(context.boundingBoxOfClipPath == clip)
        // And it draws what the host's own state says: a second draw after a host color change is unaffected by it.
        context.setFillColor(CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1))
        layout.draw(in: context, baselineOrigin: CGPoint(x: 20, y: 40))
        #expect(context.ctm == transform)
    }

    /// The text matrix is not part of the graphics state that `saveGState` saves, so setting it
    /// to draw glyphs changes it for the host. A host that set its own (a flip, for text drawn
    /// with CoreText in a y-down context) must find it unchanged after a formula is drawn.
    @Test("testDrawingPreservesTheHostsTextMatrix") @MainActor func testDrawingPreservesTheHostsTextMatrix() throws {
        let layout = try typeset("<mi>x</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac>")
        let context = try #require(CGContext(data: nil, width: 200, height: 100, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        let flipped = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 5, ty: 7)
        context.textMatrix = flipped
        layout.draw(in: context, baselineOrigin: CGPoint(x: 20, y: 40))
        #expect(context.textMatrix == flipped, "draw(in:baselineOrigin:) changed the context's text matrix")
        // A host that places an inline formula's rows draws each row itself.
        try #require(layout.rows.first).draw(in: context, baselineOrigin: CGPoint(x: 20, y: 40))
        #expect(context.textMatrix == flipped, "Row.draw(in:baselineOrigin:) changed the context's text matrix")
    }

    @Test("testAHostsTextMatrixDoesNotAffectTheDrawing") @MainActor func testAHostsTextMatrixDoesNotAffectTheDrawing() throws {
        // Whatever text matrix the host left behind, the formula is drawn upright in the same place.
        let layout = try typeset("<mi>f</mi><mo>=</mo><msqrt><mi>x</mi></msqrt>")
        func pixels(_ matrix: CGAffineTransform) throws -> Data {
            let context = try #require(CGContext(data: nil, width: 240, height: 120, bitsPerComponent: 8, bytesPerRow: 240 * 4, space: CGColorSpaceCreateDeviceRGB(),
                                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
            context.scaleBy(x: 2, y: 2)
            context.textMatrix = matrix
            layout.draw(in: context, baselineOrigin: CGPoint(x: 10, y: 25))
            return Data(bytes: try #require(context.data), count: 240 * 120 * 4)
        }
        let reference = try pixels(.identity)
        #expect(try pixels(CGAffineTransform(scaleX: 1, y: -1)) == reference)
        #expect(try pixels(CGAffineTransform(a: 2, b: 0.5, c: 0, d: 3, tx: 40, ty: -9)) == reference)
    }

    // MARK: Repeatability

    @Test("testDrawingIsRepeatableAndThreadSafe") @MainActor func testDrawingIsRepeatableAndThreadSafe() throws {
        for (label, layout) in try layouts() {
            let reference = Rendering(layout, scale: 2).pixels
            #expect(Rendering(layout, scale: 2).pixels == reference, "drawn twice: \(label)")
            // One layout drawn from many threads at once.
            let matches = UnsafeMutableBufferPointer<Bool>.allocate(capacity: 16)
            defer { matches.deallocate() }
            let shared = Flags(buffer: matches)
            DispatchQueue.concurrentPerform(iterations: 16) { index in shared.buffer[index] = Rendering(layout, scale: 2).pixels == reference }
            #expect(Array(matches) == Array(repeating: true, count: 16), "drawn concurrently: \(label)")
        }
    }

    @Test("testEmptyLayoutsDrawNothing") @MainActor func testEmptyLayoutsDrawNothing() throws {
        for body in ["", "<mrow/>", "<mspace width=\"2em\" height=\"1em\"/>", "<mphantom><mfrac><mi>a</mi><mi>b</mi></mfrac></mphantom>", "<mo>&#x2062;</mo>", "<mtext> </mtext>",
                     "<mi mathcolor=\"transparent\">x</mi>", "<mtable><mtr><mtd/></mtr></mtable>"] {
            #expect(Rendering(try typeset(body)).bounds() == nil, Comment(rawValue: body))
        }
        let empty = try typeset("")
        #expect([empty.width, empty.ascent, empty.descent] == [0, 0, 0])
    }

    @Test("testDrawsIntoAVectorContext") @MainActor func testDrawsIntoAVectorContext() throws {
        // A PDF context records the same calls a bitmap rasterizes: printing and export.
        let data = NSMutableData()
        var mediaBox = CGRect(x: 0, y: 0, width: 400, height: 200)
        let consumer = try #require(CGDataConsumer(data: data))
        let context = try #require(CGContext(consumer: consumer, mediaBox: &mediaBox, nil))
        context.beginPDFPage(nil)
        var x: CGFloat = 10
        for (_, layout) in try layouts() { layout.draw(in: context, baselineOrigin: CGPoint(x: x, y: 100)); x += 20 }
        context.endPDFPage(); context.closePDF()
        #expect(data.length > 1_000)
        #expect(String(decoding: (data as Data).prefix(5), as: UTF8.self) == "%PDF-")
    }
}

private struct Flags: @unchecked Sendable {
    let buffer: UnsafeMutableBufferPointer<Bool>
}
