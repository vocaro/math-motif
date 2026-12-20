import CoreGraphics
import CoreText
import Foundation
import MathMotif
import SwiftUI

private struct Formula: Identifiable {
    let title: String
    let display: Bool
    let node: MathMLNode
    var id: String { title }

    static func load() throws -> [Formula] {
        guard let url = Bundle.main.url(forResource: "formulas", withExtension: "tsv") else {
            throw CocoaError(.fileNoSuchFile)
        }
        return try String(contentsOf: url, encoding: .utf8).split(whereSeparator: \.isNewline).map { line in
            let fields = line.split(separator: "\t", maxSplits: 2)
            guard fields.count == 3 else { throw CocoaError(.fileReadCorruptFile) }
            return Formula(title: String(fields[0]), display: fields[1] == "display",
                           node: try MathMLNode.parse(xml: Data(fields[2].utf8)))
        }
    }

    static let images = MathImageProvider { source in
        guard source == "diamond",
              let context = CGContext(data: nil, width: 24, height: 24, bitsPerComponent: 8,
                                      bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.setFillColor(CGColor(red: 0, green: 0.4, blue: 0.6, alpha: 1))
        context.move(to: CGPoint(x: 12, y: 1))
        context.addLine(to: CGPoint(x: 23, y: 12))
        context.addLine(to: CGPoint(x: 12, y: 23))
        context.addLine(to: CGPoint(x: 1, y: 12))
        context.closePath()
        context.fillPath()
        return context.makeImage()
    }
}

private enum ReadingLanguage: String, CaseIterable {
    case system = "System language"
    case uk = "English (UK)"
    case french = "French"

    var locale: Locale {
        switch self {
        case .system: .current
        case .uk: Locale(identifier: "en-GB")
        case .french: Locale(identifier: "fr")
        }
    }
}

@main
struct GalleryApp: App {
    private let formulas = Result { try Formula.load() }

    var body: some Scene {
        WindowGroup("Math Motif Gallery") {
            switch formulas {
            case .success(let formulas) where !formulas.isEmpty:
                GalleryView(formulas: formulas)
                    .frame(minWidth: 280, minHeight: 320)
            case .failure(let error):
                Text(error.localizedDescription)
            default:
                Text("No formulas found")
            }
        }
    }
}

private struct GalleryView: View {
    let formulas: [Formula]
    @State private var selection = 0
    @State private var language = ReadingLanguage.system
    @State private var explicitSTIX = false

    var body: some View {
        let formula = formulas[selection]
        let reading = formula.node.accessibilityDescription(locale: language.locale)

        GeometryReader { geometry in
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    VStack(alignment: .leading) {
                        Text("Formula")
                        Picker("Formula", selection: $selection) {
                            ForEach(formulas.indices, id: \.self) { index in
                                Text(formulas[index].title).tag(index)
                            }
                        }
                        .labelsHidden()
                        .pickerStyle(.menu)
                        .accessibilityLabel("Formula")
                    }
                    VStack(alignment: .leading) {
                        Text("Spoken description language")
                        Picker("Spoken description language", selection: $language) {
                            ForEach(ReadingLanguage.allCases, id: \.self) { option in
                                Text(option.rawValue).tag(option)
                            }
                        }
                        .labelsHidden()
                        .pickerStyle(.menu)
                        .accessibilityLabel("Spoken description language")
                    }
                    Toggle("Explicitly select STIX Two Math", isOn: $explicitSTIX)
                    FormulaDrawing(formula: formula, width: max(1, geometry.size.width - 32),
                                   explicitSTIX: explicitSTIX)
                        .accessibilityLabel(Text(reading.text))
                    Text("Spoken formula").font(.headline)
                    Text("\(reading.language): \(reading.text)")
                        .textSelection(.enabled)
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

private struct FormulaDrawing: View {
    let formula: Formula
    let width: CGFloat
    let explicitSTIX: Bool

    var body: some View {
        let font = CTFontCreateUIFontForLanguage(.system, 28, nil)!
        let prefix = CTLineCreateWithAttributedString(NSAttributedString(
            string: formula.display ? "" : "Let  ",
            attributes: [.init(kCTFontAttributeName as String): font,
                         .init(kCTForegroundColorAttributeName as String): CGColor(gray: 0, alpha: 1)]))
        let prefixWidth = CGFloat(CTLineGetTypographicBounds(prefix, nil, nil, nil))
        let available = max(1, width - 24 - prefixWidth)
        let style = MathStyle(fontSize: 28, color: CGColor(gray: 0, alpha: 1),
                              isDisplay: formula.display,
                              fontName: explicitSTIX ? "STIXTwoMath-Regular" : nil,
                              imageProvider: Formula.images)
        if let layout = try? MathLayout(formula.node, style: style, maximumWidth: available) {
            let ascent = max(layout.ascent, formula.display ? 0 : CTFontGetAscent(font))
            let descent = max(layout.descent, formula.display ? 0 : CTFontGetDescent(font))
            Canvas { context, size in
                context.withCGContext { cg in
                    cg.translateBy(x: 0, y: size.height)
                    cg.scaleBy(x: 1, y: -1)
                    let baseline = size.height - 12 - ascent
                    cg.textPosition = CGPoint(x: 12, y: baseline)
                    CTLineDraw(prefix, cg)
                    let x = formula.display ? max(12, (size.width - layout.width) / 2) : 12 + prefixWidth
                    layout.draw(in: cg, baselineOrigin: CGPoint(x: x, y: baseline))
                }
            }
            .frame(height: ascent + descent + 24)
            .background(.white)
            .accessibilityElement(children: .ignore)
        } else {
            Text("Unable to lay out formula")
        }
    }
}
