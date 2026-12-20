import CoreGraphics
import CoreText
import Foundation
import ImageIO
import MathMotif
import UniformTypeIdentifiers

/// Draws the same display formulas with each font at the same point size. Fonts loaded
/// from files are registered for this process only.
@main
struct CompareMathFonts {
    struct Face {
        let label: String
        let postScriptName: String?
    }

    static func main() throws {
        guard CommandLine.arguments.count == 4 else {
            throw failure("usage: compare-math-fonts LATIN_MODERN_OTF NOTO_SANS_MATH_TTF OUTPUT_PNG")
        }
        let latinModern = try register(CommandLine.arguments[1])
        let noto = try register(CommandLine.arguments[2])
        let faces = [Face(label: "macOS default", postScriptName: nil),
                     Face(label: "Latin Modern Math", postScriptName: latinModern),
                     Face(label: "Noto Sans Math", postScriptName: noto),
                     Face(label: "Times New Roman (no MATH)", postScriptName: "TimesNewRomanPSMT")]
        let examples: [(title: String, latex: String, size: CGFloat)] = [
            ("Quadratic · 28 pt", #"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"#, 28),
            ("Nested · 18 pt", #"\frac{a_i^2 + \frac{b_j}{c_k}}{\sqrt{1+x^2}}"#, 18),
            ("Large operator · 28 pt", #"\sum_{i=1}^{n} \frac{x_i^2}{1+x_i^2}"#, 28),
        ]
        let labelWidth: CGFloat = 230, cellWidth: CGFloat = 340, rowHeight: CGFloat = 150
        let headerHeight: CGFloat = 42, scale: CGFloat = 2
        let width = labelWidth + cellWidth * CGFloat(examples.count)
        let height = headerHeight + rowHeight * CGFloat(faces.count)
        guard let context = CGContext(data: nil, width: Int(width * scale), height: Int(height * scale),
                                      bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw failure("Cannot create canvas")
        }
        context.scaleBy(x: scale, y: scale)
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        context.setShouldAntialias(true)
        for (column, sample) in examples.enumerated() {
            text(sample.title, at: CGPoint(x: labelWidth + CGFloat(column) * cellWidth + 12, y: height - 28), in: context)
        }
        for (row, face) in faces.enumerated() {
            let top = height - headerHeight - CGFloat(row) * rowHeight
            let bottom = top - rowHeight
            context.setStrokeColor(CGColor(gray: 0.86, alpha: 1))
            context.setLineWidth(0.5)
            context.move(to: CGPoint(x: 0, y: top))
            context.addLine(to: CGPoint(x: width, y: top))
            context.strokePath()
            text(face.label, at: CGPoint(x: 12, y: top - 30), in: context)
            let name = face.postScriptName ?? "STIXTwoMath-Regular"
            let font = CTFontCreateWithName(name as CFString, 10, nil)
            guard CTFontCopyPostScriptName(font) as String == name else { throw failure("Substituted font: \(name)") }
            let hasMath = CTFontCopyTable(font, 0x4D415448, []) != nil
            print("\(face.label) (\(name)), MATH=\(hasMath)")
            for (column, sample) in examples.enumerated() {
                let formula = try MathMLNode.parse(latex: sample.latex)
                let style = MathStyle(fontSize: sample.size, color: CGColor(gray: 0, alpha: 1),
                                      isDisplay: true, fontName: face.postScriptName)
                let layout = try MathLayout(formula, style: style)
                guard layout.width <= cellWidth - 24, layout.ascent + layout.descent <= rowHeight - 16 else {
                    throw failure("Formula does not fit \(face.label): \(sample.title) (\(layout.width) × \(layout.ascent + layout.descent))")
                }
                let origin = CGPoint(x: labelWidth + CGFloat(column) * cellWidth + (cellWidth - layout.width) / 2,
                                     y: bottom + (rowHeight - layout.ascent - layout.descent) / 2 + layout.descent)
                layout.draw(in: context, baselineOrigin: origin)
                print(String(format: "  %@ width %.2f, ascent %.2f, descent %.2f", sample.title,
                             layout.width, layout.ascent, layout.descent))
            }
        }
        let output = URL(fileURLWithPath: CommandLine.arguments[3])
        guard let image = context.makeImage(),
              let destination = CGImageDestinationCreateWithURL(output as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            throw failure("Cannot create PNG")
        }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { throw failure("Cannot write PNG") }
        print(ProcessInfo.processInfo.operatingSystemVersionString)
    }

    private static func register(_ path: String) throws -> String {
        let url = URL(fileURLWithPath: path)
        var error: Unmanaged<CFError>?
        guard CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error) else {
            throw failure("Cannot register \(path): \(String(describing: error?.takeRetainedValue()))")
        }
        guard let descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor],
              descriptors.count == 1,
              let name = CTFontDescriptorCopyAttribute(descriptors[0], kCTFontNameAttribute) as? String else {
            throw failure("Expected one font face in \(path)")
        }
        return name
    }

    private static func text(_ value: String, at point: CGPoint, in context: CGContext) {
        let attrs: [NSAttributedString.Key: Any] = [
            NSAttributedString.Key(kCTFontAttributeName as String): CTFontCreateWithName("Helvetica" as CFString, 14, nil),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(gray: 0.15, alpha: 1),
        ]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: value, attributes: attrs))
        context.textPosition = point
        CTLineDraw(line, context)
    }

    private static func failure(_ message: String) -> NSError {
        NSError(domain: "CompareMathFonts", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
    }
}
