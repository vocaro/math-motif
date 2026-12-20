import AppKit
import CoreText
import Foundation
import ImageIO
import MathMotif
import SwiftMath
import UniformTypeIdentifiers

struct Formula {
    let id: String
    let display: Bool
    let latex: String
}

struct Sample: Codable {
    let formula: String
    let engine: String
    let stage: String
    let nanoseconds: [UInt64]
}

struct Geometry: Codable {
    let formula: String
    let engine: String
    let width: CGFloat
    let ascent: CGFloat
    let descent: CGFloat
}

struct Report: Codable {
    let font: String
    let firstEngine: String
    let samples: [Sample]
    let geometry: [Geometry]
    let errors: [String]
}

enum Failure: Error { case usage, font, raster, layout, parse }

@MainActor func elapsed<T>(_ work: () throws -> T) rethrows -> (T, UInt64) {
    let begin = DispatchTime.now().uptimeNanoseconds
    let result = try work()
    return (result, DispatchTime.now().uptimeNanoseconds - begin)
}

func bitmap() throws -> CGContext {
    guard let context = CGContext(data: nil, width: 1024, height: 512, bitsPerComponent: 8,
        bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { throw Failure.raster }
    return context
}

func writeImage(_ context: CGContext, _ url: URL) throws {
    guard let image = context.makeImage(), let destination = CGImageDestinationCreateWithURL(
        url as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw Failure.raster }
    CGImageDestinationAddImage(destination, image, nil)
    guard CGImageDestinationFinalize(destination) else { throw Failure.raster }
}

@MainActor func measure(_ formulas: [Formula], fontURL: URL, output: URL, first: String, iterations: Int) throws -> Report {
    _ = CTFontManagerRegisterFontsForURL(fontURL as CFURL, .process, nil)
    guard let provider = CGDataProvider(url: fontURL as CFURL), let font = CGFont(provider),
          let fontName = font.postScriptName as String? else { throw Failure.font }
    let selected = CTFontCreateWithName(fontName as CFString, 28, nil)
    guard CTFontCopyPostScriptName(selected) as String == fontName,
          let selectedURL = CTFontCopyAttribute(selected, kCTFontURLAttribute) as? URL,
          try Data(contentsOf: selectedURL) == Data(contentsOf: fontURL) else { throw Failure.font }
    let color = CGColor(gray: 0, alpha: 1)
    let bounds = CGRect(x: 0, y: 0, width: 1024, height: 512)
    func drawSwift(_ display: MTMathListDisplay, in context: CGContext) {
        // MTMathUILabel positions the display at a vertically centered baseline.
        // Translate that baseline to the same origin as Math Motif in the offscreen bitmap.
        let labelBaseline = (bounds.height - max(display.ascent + display.descent, 14)) / 2 + display.descent
        context.saveGState()
        context.translateBy(x: 16, y: 256 - labelBaseline)
        display.draw(context)
        context.restoreGState()
    }
    var samples: [Sample] = [], geometry: [Geometry] = [], errors: [String] = []
    for engine in first == "swiftmath" ? ["swiftmath", "motif"] : ["motif", "swiftmath"] {
        for formula in formulas {
            do {
                let context = try bitmap()
                // SwiftMath uses NSBezierPath for fraction and radical rules, so its
                // current AppKit graphics context must point to the same bitmap as CoreText.
                NSGraphicsContext.saveGraphicsState()
                NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
                defer { NSGraphicsContext.restoreGraphicsState() }
                var timings: [String: [UInt64]] = [:]
                func record(_ name: String, _ value: UInt64) { timings[name, default: []].append(value) }
                // First render is collected separately; allocations and font initialization are included.
                // Warm results use a preallocated bitmap. Repeated drawing clears the bitmap outside the timer.
                if engine == "motif" {
                    let style = MathStyle(fontSize: 28, color: color, isDisplay: formula.display, fontName: fontName)
                    let (initial, ns) = try elapsed {
                        let layout = try MathLayout(MathMLNode.parse(latex: formula.latex), style: style)
                        layout.draw(in: context, baselineOrigin: CGPoint(x: 16, y: 256))
                        return layout
                    }
                    record("first", ns)
                    geometry.append(Geometry(formula: formula.id, engine: engine, width: initial.width, ascent: initial.ascent, descent: initial.descent))
                    try writeImage(context, output.appendingPathComponent("\(formula.id)-\(engine).png"))
                    for index in 0..<(iterations + 10) {
                        context.clear(bounds)
                        let (node, parse) = try elapsed { try MathMLNode.parse(latex: formula.latex) }
                        let (layout, layoutTime) = try elapsed { try MathLayout(node, style: style) }
                        let (_, draw) = elapsed { layout.draw(in: context, baselineOrigin: CGPoint(x: 16, y: 256)) }
                        context.clear(bounds)
                        let (_, end) = try elapsed {
                            try MathLayout(MathMLNode.parse(latex: formula.latex), style: style).draw(in: context, baselineOrigin: CGPoint(x: 16, y: 256))
                        }
                        context.clear(bounds)
                        let (_, redraw) = elapsed { initial.draw(in: context, baselineOrigin: CGPoint(x: 16, y: 256)) }
                        if index >= 10 { record("parse", parse); record("layout", layoutTime); record("draw", draw); record("render", end); record("redraw", redraw) }
                    }
                } else {
                    func makeLabel() throws -> MTMathUILabel {
                        guard let font = MTFontManager().latinModernFont(withSize: 28) else { throw Failure.font }
                        let label = MTMathUILabel(frame: bounds)
                        label.font = font
                        label.labelMode = formula.display ? .display : .text
                        return label
                    }
                    let (initial, ns) = try elapsed {
                        let label = try makeLabel()
                        label.latex = formula.latex
                        guard label.error == nil else { throw Failure.parse }
                        label.layout()
                        guard let display = label.displayList else { throw Failure.layout }
                        drawSwift(display, in: context)
                        return label
                    }
                    record("first", ns)
                    guard let firstDisplay = initial.displayList else { throw Failure.layout }
                    geometry.append(Geometry(formula: formula.id, engine: engine, width: firstDisplay.width, ascent: firstDisplay.ascent, descent: firstDisplay.descent))
                    try writeImage(context, output.appendingPathComponent("\(formula.id)-\(engine).png"))
                    let label = try makeLabel()
                    for index in 0..<(iterations + 10) {
                        context.clear(bounds)
                        let (_, parse) = elapsed { label.latex = formula.latex }
                        guard label.error == nil else { throw Failure.parse }
                        let (_, layoutTime) = elapsed { label.layout() }
                        guard let display = label.displayList else { throw Failure.layout }
                        let (_, draw) = elapsed { drawSwift(display, in: context) }
                        context.clear(bounds)
                        let (_, end) = elapsed { label.latex = formula.latex; label.layout(); if let display = label.displayList { drawSwift(display, in: context) } }
                        context.clear(bounds)
                        let (_, redraw) = elapsed { drawSwift(firstDisplay, in: context) }
                        if index >= 10 { record("parse-and-set-label", parse); record("label-layout", layoutTime); record("draw", draw); record("render", end); record("redraw", redraw) }
                    }
                }
                samples += timings.keys.sorted().map { Sample(formula: formula.id, engine: engine, stage: $0, nanoseconds: timings[$0]!) }
            } catch { errors.append("\(formula.id) \(engine): \(error)") }
        }
    }
    return Report(font: fontName, firstEngine: first, samples: samples, geometry: geometry, errors: errors)
}

@main struct Compare {
    @MainActor static func main() throws {
        let args = CommandLine.arguments
        guard args.count == 6, let iterations = Int(args[5]), iterations > 0,
              ["motif", "swiftmath"].contains(args[4]) else { throw Failure.usage }
        _ = NSApplication.shared
        let fixture = try String(contentsOfFile: args[1], encoding: .utf8)
        let formulas = try fixture.split(separator: "\n").dropFirst().map { line in
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            guard fields.count == 3, ["inline", "display"].contains(fields[1]) else { throw Failure.usage }
            return Formula(id: fields[0], display: fields[1] == "display", latex: fields[2])
        }
        let output = URL(fileURLWithPath: args[3], isDirectory: true)
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        let report = try measure(formulas, fontURL: URL(fileURLWithPath: args[2]), output: output, first: args[4], iterations: iterations)
        let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(report).write(to: output.appendingPathComponent("report.json"))
    }
}
