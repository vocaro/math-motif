import CoreGraphics
import Foundation
import MathMotif
import SwiftUI

/// A formula with a native text field in each of its blanks. `answers` has an entry for the `id` of each blank,
/// empty until it is filled in.
struct FormulaWithBlanks: View {
    private let layout: MathLayout
    private let reading: MathReading
    private let blanks: [Blank]
    @Binding private var answers: [String: String]

    private struct Blank: Identifiable {
        let id: String
        /// From the top left of the formula, y down.
        let frame: CGRect
    }

    init(_ formula: MathMLNode, answers: Binding<[String: String]>, width: CGFloat = .infinity) throws {
        let layout = try MathLayout(formula, style: MathStyle(fontSize: 28, color: CGColor(gray: 0, alpha: 1)), maximumWidth: width)
        blanks = layout.rows.flatMap { row in
            row.elements.compactMap { element in
                guard let id = element.id, answers.wrappedValue[id] != nil else { return nil }
                let left = row.origin.x + element.frame.minX, top = row.origin.y + element.frame.maxY
                return Blank(id: id, frame: CGRect(origin: CGPoint(x: left, y: layout.ascent - top), size: element.frame.size))
            }
        }
        // An answer is read in its place, and a blank without one as "blank".
        reading = formula.accessibilityDescription(locale: .current, blanks: answers.wrappedValue)
        self.layout = layout
        _answers = answers
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Canvas { context, size in
                context.withCGContext { cg in
                    cg.translateBy(x: 0, y: size.height)
                    cg.scaleBy(x: 1, y: -1)
                    layout.draw(in: cg, baselineOrigin: CGPoint(x: 0, y: layout.descent))
                }
            }
            .accessibilityElement()
            .accessibilityLabel(reading.text)
            ForEach(blanks) { blank in
                if let answer = Binding($answers[blank.id]) {
                    TextField("Answer", text: answer, prompt: Text(""))
                        .textFieldStyle(.plain)
                        .font(.system(size: blank.frame.height * 0.6))
                        .multilineTextAlignment(.center)
                        .frame(width: blank.frame.width, height: blank.frame.height)
                        .border(.gray)
                        .offset(x: blank.frame.minX, y: blank.frame.minY)
                }
            }
        }
        .frame(width: layout.width, height: layout.ascent + layout.descent, alignment: .topLeading)
    }
}
