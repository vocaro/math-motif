import CoreGraphics
import CoreText
import Foundation
import MathMotif

// Exits with a nonzero status if any check fails.

var checks = 0
var failures = 0

@MainActor func check(_ passed: Bool, _ what: String) {
    checks += 1
    if !passed { failures += 1 }
    print("\(passed ? "ok  " : "FAIL") \(what)")
}

let black = CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1)

func style(_ fontName: String? = nil, display: Bool = true) -> MathStyle {
    MathStyle(fontSize: 40, color: black, isDisplay: display, fontName: fontName)
}

func mathML(_ body: String) throws -> MathMLNode {
    try MathMLNode.parse(xml: Data("<math xmlns=\"http://www.w3.org/1998/Math/MathML\">\(body)</math>".utf8))
}

enum Ink: CaseIterable { case black, red, green, blue }

/// What a drawing inked, in points from the bitmap's lower left corner.
struct Drawing {
    var bounds: [Ink: CGRect] = [:]
    var pixels: [UInt8] = []
    var all: CGRect { bounds.values.reduce(.null) { $0.union($1) } }
}

let scale = 4
let margin: CGFloat = 20

/// Draws into a transparent bitmap with `margin` points around the layout's box.
@MainActor func draw(_ layout: MathLayout, _ body: (CGContext, CGPoint) -> Void) -> Drawing {
    let width = Int((layout.width + 2 * margin).rounded(.up)) * scale
    let height = Int((layout.ascent + layout.descent + 2 * margin).rounded(.up)) * scale
    let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    body(context, CGPoint(x: margin, y: layout.descent + margin))

    var drawing = Drawing()
    drawing.pixels = Array(UnsafeBufferPointer(start: context.data!.assumingMemoryBound(to: UInt8.self),
                                               count: width * height * 4))
    for y in 0..<height {
        for x in 0..<width {
            let i = (y * width + x) * 4
            let (r, g, b, a) = (Int(drawing.pixels[i]), Int(drawing.pixels[i + 1]),
                                Int(drawing.pixels[i + 2]), Int(drawing.pixels[i + 3]))
            guard a > 96 else { continue }
            let ink: Ink = r > a / 2 && g < a / 4 ? .red : b > a / 2 && r < a / 4 ? .blue
                : g > a / 4 && r < a / 4 && b < a / 4 ? .green : .black
            // The first row of the bitmap's memory is its top.
            let pixel = CGRect(x: CGFloat(x) / CGFloat(scale), y: CGFloat(height - 1 - y) / CGFloat(scale),
                               width: 1 / CGFloat(scale), height: 1 / CGFloat(scale))
            drawing.bounds[ink] = drawing.bounds[ink]?.union(pixel) ?? pixel
        }
    }
    return drawing
}

@MainActor func draw(_ layout: MathLayout) -> Drawing {
    draw(layout) { layout.draw(in: $0, baselineOrigin: $1) }
}

/// Whether the ink lies within the layout's box, allowing for the two device pixels of antialiasing.
@MainActor func contained(_ drawing: Drawing, _ layout: MathLayout) -> Bool {
    let box = CGRect(x: margin, y: margin, width: layout.width, height: layout.ascent + layout.descent)
    return box.insetBy(dx: -1, dy: -1).contains(drawing.all)
}

@MainActor func parsing() throws {
    let tree = try mathML("<msup><mi>x</mi><mn>2</mn></msup>")
    check(tree.name == "math" && tree.children.first?.name == "msup"
          && tree.children.first?.children.map(\.text) == ["x", "2"], "parses MathML")
    let latex = try MathMLNode.parse(latex: #"\frac{a}{b}"#)
    check(contains(latex, "mfrac"), "parses LaTeX")
    do {
        _ = try mathML("<mi>x")
        check(false, "refuses XML that does not parse")
    } catch is MathLayoutError {
        check(true, "refuses XML that does not parse")
    }
}

func contains(_ node: MathMLNode, _ name: String) -> Bool {
    node.name == name || node.children.contains { contains($0, name) }
}

@MainActor func layoutAndDrawing() throws {
    let formula = try MathMLNode.parse(latex: #"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"#)
    let layout = try MathLayout(formula, style: style())
    check(layout.width > 40 && layout.ascent > 20 && layout.descent > 10 && layout.axisHeight > 0
          && layout.rows.count == 1, "lays out a display formula")
    let drawing = draw(layout)
    check(drawing.bounds[.black].map { $0.width > 40 && $0.height > 30 } == true, "draws ink in the style's color")
    check(contained(drawing, layout), "draws within the layout's box")

    let sum = try mathML("<mrow>" + String(repeating: "<mi>a</mi><mo>+</mo>", count: 20) + "<mi>a</mi></mrow>")
    let wrapped = try MathLayout(sum, style: style(), maximumWidth: 200)
    check(wrapped.rows.count > 1 && wrapped.rows.allSatisfy { $0.width <= 200 }, "breaks lines at a maximum width")
    let whole = draw(wrapped)
    let byRow = draw(wrapped) { context, origin in
        for row in wrapped.rows {
            row.draw(in: context, baselineOrigin: CGPoint(x: origin.x + row.origin.x, y: origin.y + row.origin.y))
        }
    }
    check(!whole.all.isNull && whole.pixels == byRow.pixels, "draws row by row as it draws whole")
}

@MainActor func integralScripts() throws {
    func integral(stretchy: Bool) throws -> (MathLayout, Drawing) {
        let tree = try mathML("""
            <mrow><msubsup><mo stretchy="\(stretchy)">∫</mo><mn mathcolor="blue">0</mn><mn mathcolor="red">1</mn></msubsup>
            <mstyle mathcolor="green"><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac></mstyle></mrow>
            """)
        let layout = try MathLayout(tree, style: style())
        return (layout, draw(layout))
    }
    let (_, plain) = try integral(stretchy: false)
    let (layout, stretched) = try integral(stretchy: true)
    guard let sign = stretched.bounds[.black], let lower = stretched.bounds[.blue],
          let upper = stretched.bounds[.red], let body = stretched.bounds[.green],
          let small = plain.bounds[.black] else {
        check(false, "draws an integral, both scripts and the integrand")
        return
    }
    check(true, "draws an integral, both scripts and the integrand")
    print("     sign \(sign), unstretched height \(small.height), lower \(lower), upper \(upper), integrand \(body)")
    check(sign.height > small.height * 1.25 && sign.height >= body.height * 0.8, "stretches the integral to its integrand")
    check(abs(upper.midY - sign.maxY) <= upper.height && upper.midY > sign.midY + sign.height / 4,
          "puts the superscript at the top of the stretched integral")
    check(abs(lower.midY - sign.minY) <= lower.height && lower.midY < sign.midY - sign.height / 4,
          "puts the subscript at the bottom of the stretched integral")
    check(upper.minX > sign.midX && lower.minX > sign.minX + sign.width / 4 && upper.minX > lower.minX + 1,
          "leans the scripts with the integral")
    check(body.minX > max(upper.maxX, lower.maxX), "puts the integrand after the scripts")
    check(contained(stretched, layout), "draws the scripted integral within its box")
}

@MainActor func speech() throws {
    let square = try mathML("<mrow><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></mrow>")
    check(square.accessibilityDescription == "x squared plus 1", "reads in English: \(square.accessibilityDescription)")
    let french = square.accessibilityDescription(locale: Locale(identifier: "fr_FR"))
    check(french.language.hasPrefix("fr") && !french.text.isEmpty && french.text != square.accessibilityDescription,
          "reads in French (\(french.language)): \(french.text)")
    let fallback = square.accessibilityDescription(locale: Locale(identifier: "ja_JP"))
    check(fallback.language == "en" && fallback.text == "x squared plus 1", "falls back to English")
    check(["en", "fr", "de", "es", "it"].allSatisfy(MathReading.supportedLocales.contains), "has the built-in vocabularies")
    let integral = try MathMLNode.parse(latex: #"\int_0^1 x\,dx"#).accessibilityDescription
    check(integral.localizedCaseInsensitiveContains("integral"), "reads an integral: \(integral)")
}

@MainActor func fonts() throws {
    let system = "STIXTwoMath-Regular"
    let installed = CTFontCopyPostScriptName(CTFontCreateWithName(system as CFString, 1, nil)) as String
    check(installed == system, "the system has \(system)")

    let formula = try MathMLNode.parse(latex: #"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}"#)
    func rendering(_ name: String?) throws -> Drawing { draw(try MathLayout(formula, style: style(name))) }
    let standard = try rendering(nil)
    check(!standard.all.isNull, "draws with the default font")
    check(try rendering(system).pixels == standard.pixels, "the default font is the system's \(system)")
    check(try rendering("No-Such-Font").pixels == standard.pixels, "a missing font falls back to the default")
    let other = try rendering("TimesNewRomanPSMT")
    check(!other.all.isNull && other.pixels != standard.pixels, "a named system font replaces the default")
}

print("Running on \(ProcessInfo.processInfo.operatingSystemVersionString)")
do {
    try parsing()
    try layoutAndDrawing()
    try integralScripts()
    try speech()
    try fonts()
} catch {
    check(false, "no error is thrown: \(error)")
}
print("\(checks) checks, \(failures) failed")
exit(failures == 0 ? 0 : 1)
