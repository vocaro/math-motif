import CoreGraphics
import Foundation
import MathMotif
import SwiftUI
import Testing

// Blanks: boxes that an app fills in itself, and doc/examples/Blanks.swift, which puts a text field in each.

// Blanks.swift begins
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
// Blanks.swift ends

@Suite(.timeLimit(.minutes(10))) struct BlankTests: MathTestCase {
    let em: CGFloat = 20

    func blank(_ id: String) -> String { "<mpadded id=\"\(id)\" width=\"2em\" height=\"1em\" depth=\"0.25em\"><mi/></mpadded>" }

    @Test("testALayoutHasThePlaceOfABlankWithoutLinks") @MainActor func testALayoutHasThePlaceOfABlankWithoutLinks() throws {
        let formula = try node("<mi>a</mi><mo>+</mo>\(blank("first"))<mo linebreak=\"newline\">=</mo><mfrac>\(blank("second"))<mn>2</mn></mfrac>")
        let layout = try MathLayout(formula, style: MathStyle(fontSize: em, color: black))
        #expect(layout.rows.map { $0.elements.map(\.id) } == [["first"], ["second"]])
        let first = layout.rows[0].elements[0].frame
        #expect(abs(first.minY + 5) < 0.001 && abs(first.width - 40) < 0.001 && abs(first.height - 25) < 0.001 && first.minX > 0)
        #expect(layout.rows[1].elements[0].frame.minY > 0, "it is over the fraction bar")
    }

    @Test("testABlankIsReadInTheWordsOfTheApp") @MainActor func testABlankIsReadInTheWordsOfTheApp() throws {
        let formula = try node("<mn>3</mn><mo>+</mo>\(blank("a"))<mo>=</mo>\(blank("b"))")
        let english = Locale(identifier: "en")
        #expect(formula.accessibilityDescription(locale: english).text == "3 plus blank equals blank")
        #expect(formula.accessibilityDescription(locale: english, blanks: ["a": "first answer", "b": "", "c": "none"]).text == "3 plus first answer equals blank")
        #expect(formula.accessibilityDescription(locale: Locale(identifier: "fr"), blanks: ["a": "première réponse"]).text.hasPrefix("3 plus première réponse"))
    }

    @Test("testTheExampleIsTheOneInTheDocuments") @MainActor func testTheExampleIsTheOneInTheDocuments() throws {
        let here = URL(fileURLWithPath: #filePath)
        let example = here.deletingLastPathComponent().appendingPathComponent("../../doc/examples/Blanks.swift").standardized
        let shown = try String(contentsOf: example, encoding: .utf8)
        let parts = try String(contentsOf: here, encoding: .utf8).components(separatedBy: "// Blanks.swift begins\n")
        let tested = parts[1].components(separatedBy: "// Blanks.swift ends\n")[0]
        #expect(shown == "import CoreGraphics\nimport Foundation\nimport MathMotif\nimport SwiftUI\n\n" + tested, "make doc/examples/Blanks.swift the same as the code between the marks in BlankTests.swift")
    }

    #if os(macOS)
    /// The text fields of the example, in a view that is in no window, are where the layout has the blanks.
    @Test("testTheExampleHasATextFieldInEachBlank") @MainActor func testTheExampleHasATextFieldInEachBlank() throws {
        let formula = try MathMLNode.parse(latex: #"x+\mathblank{a}{2em}{0.8em}{0.3em}=\frac{\mathblank{b}{1.5em}{0.8em}{0.3em}}{2}"#)
        let host = NSHostingView(rootView: try FormulaWithBlanks(formula, answers: .constant(["a": "7", "b": ""])))
        host.frame = CGRect(origin: .zero, size: host.fittingSize)
        host.layoutSubtreeIfNeeded()
        func fields(in view: NSView) -> [NSTextField] { view.subviews.flatMap { ($0 as? NSTextField).map { [$0] } ?? fields(in: $0) } }
        let found = fields(in: host).map { (text: $0.stringValue, frame: host.convert($0.bounds, from: $0)) }.sorted { $0.frame.minX < $1.frame.minX }
        let layout = try MathLayout(formula, style: MathStyle(fontSize: 28, color: black))
        let expected = layout.rows[0].elements.map { CGRect(x: $0.frame.minX, y: layout.ascent - $0.frame.maxY, width: $0.frame.width, height: $0.frame.height) }
        #expect(found.map(\.text) == ["7", ""])
        #expect(expected.count == 2)
        for (field, blank) in zip(found, expected) {
            // AppKit gives a text field two points more at each side than its text has.
            #expect(blank.insetBy(dx: -3, dy: -1).contains(field.frame), "\(field.frame) in \(blank)")
            #expect(abs(field.frame.midX - blank.midX) < 1 && abs(field.frame.midY - blank.midY) < 1, "\(field.frame) in \(blank)")
        }
    }
    #endif
}
