import AppKit
import CoreText
import Foundation
import MathMotif
import SwiftMath

/// Times markup to a finished layout, with nothing drawn, for peer_chart.py.
/// `Compare layouts formulas.json font.otf size warmups batches batch-milliseconds engine...`
struct LayoutFormula: Codable { let id: String, display: Bool, latex: String, mathml: String }
struct LayoutTimes: Codable { let formula: String, engine: String, width: CGFloat, callsPerBatch: Int, microseconds: [Double] }

@MainActor func timeLayouts(_ arguments: [String]) throws {
    guard arguments.count > 6, let size = Double(arguments[2]), let warmups = Int(arguments[3]), let batches = Int(arguments[4]),
          let milliseconds = Double(arguments[5]) else { throw Failure.usage }
    let formulas = try JSONDecoder().decode([LayoutFormula].self, from: Data(contentsOf: URL(fileURLWithPath: arguments[0])))
    let fontURL = URL(fileURLWithPath: arguments[1])
    guard let provider = CGDataProvider(url: fontURL as CFURL), let font = CGFont(provider), let name = font.postScriptName as String?,
          let labelFont = MTFontManager().latinModernFont(withSize: size) else { throw Failure.font }
    _ = CTFontManagerRegisterFontsForURL(fontURL as CFURL, .process, nil)
    var results: [LayoutTimes] = []
    for engine in arguments[6...] {
        for formula in formulas {
            let style = MathStyle(fontSize: size, color: CGColor(gray: 0, alpha: 1), isDisplay: formula.display, fontName: name)
            let label = MTMathUILabel(frame: CGRect(x: 0, y: 0, width: 1024, height: 512))
            label.font = labelFont
            label.labelMode = formula.display ? .display : .text
            let layout: () throws -> CGFloat
            switch engine {
            case "Math Motif": layout = { try MathLayout(MathMLNode.parse(latex: formula.latex), style: style).width }
            case "Math Motif, MathML": layout = { try MathLayout(MathMLNode.parse(xml: Data(formula.mathml.utf8)), style: style).width }
            case "SwiftMath": layout = {
                label.latex = formula.latex
                layoutLabel(label)
                guard label.error == nil, let display = label.displayList else { throw Failure.layout }
                return display.width
            }
            default: throw Failure.usage
            }
            let width = try layout()
            func batch(_ calls: Int) throws -> Double {
                let (_, time) = try elapsed { try autoreleasepool { for _ in 0..<calls { guard try layout() == width else { throw Failure.layout } } } }
                return Double(time) / 1000
            }
            let each = try batch(warmups) / Double(warmups)
            let calls = max(1, Int((milliseconds * 1000 / each).rounded(.up)))
            results.append(LayoutTimes(formula: formula.id, engine: engine, width: width, callsPerBatch: calls,
                                       microseconds: try (0..<batches).map { _ in try batch(calls) / Double(calls) }))
        }
    }
    FileHandle.standardOutput.write(try JSONEncoder().encode(results))
}
