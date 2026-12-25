// Draws LaTeX formulas with SwiftMath, for the contact sheet.
// Usage: Draw formulas.json output-folder font-name size pixels-per-point
import AppKit
import Foundation
import ImageIO
import SwiftMath
import UniformTypeIdentifiers

struct Formula: Codable { let id: String, tex: String, display: Bool }
struct Drawing: Codable { let id: String, baseline: CGFloat?, error: String? }
struct Failure: Error, CustomStringConvertible { let description: String }

@main struct Draw {
    static let bounds = CGRect(x: 0, y: 0, width: 300, height: 160)

    @MainActor static func main() throws {
        let arguments = CommandLine.arguments
        guard arguments.count == 6, let size = Double(arguments[4]), let scale = Double(arguments[5]) else {
            throw Failure(description: "usage: Draw formulas.json output-folder font-name size pixels-per-point")
        }
        _ = NSApplication.shared
        let formulas = try JSONDecoder().decode([Formula].self, from: Data(contentsOf: URL(fileURLWithPath: arguments[1])))
        let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        guard let font = MTFontManager().font(withName: arguments[3], size: size) else { throw Failure(description: "no font") }
        let drawings = formulas.map { formula in
            do {
                return Drawing(id: formula.id, baseline: try draw(formula, font: font, scale: scale, output: output), error: nil)
            } catch { return Drawing(id: formula.id, baseline: nil, error: "\(error)") }
        }
        try JSONEncoder().encode(drawings).write(to: output.appendingPathComponent("drawings.json"))
    }

    /// Draws one formula on white and returns the pixels from the picture's top to its baseline.
    @MainActor static func draw(_ formula: Formula, font: MTFont, scale: CGFloat, output: URL) throws -> CGFloat {
        let label = MTMathUILabel(frame: bounds)
        label.font = font
        label.labelMode = formula.display ? .display : .text
        label.contentInsets = NSEdgeInsets(top: 0, left: 20, bottom: 0, right: 0)
        label.latex = formula.tex
        if let error = label.error { throw Failure(description: error.localizedDescription) }
        label.layout()
        guard let display = label.displayList else { throw Failure(description: "no display list") }
        guard let context = CGContext(data: nil, width: Int(bounds.width * scale), height: Int(bounds.height * scale),
                                      bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw Failure(description: "no bitmap")
        }
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: context.width, height: context.height))
        // The label puts the middle of the formula's height in its own middle; the baseline goes there instead.
        let height = max(display.ascent + display.descent, font.fontSize / 2)
        context.scaleBy(x: scale, y: scale)
        context.translateBy(x: 0, y: bounds.midY - ((bounds.height - height) / 2 + display.descent))
        // SwiftMath draws rules with NSBezierPath, which draws in the current AppKit context.
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        display.draw(context)
        guard let image = context.makeImage(), let destination = CGImageDestinationCreateWithURL(
            output.appendingPathComponent("\(formula.id).png") as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            throw Failure(description: "no picture")
        }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { throw Failure(description: "no picture") }
        return (bounds.height - bounds.midY) * scale
    }
}
