import Foundation
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct SpeechBoundsRegressionTests {
    private let base = MathMLNode(name: "mi", text: "x")

    private func multiscripts(skipped name: String, count: Int) -> MathMLNode {
        MathMLNode(name: "mmultiscripts", children: [base] + Array(repeating: MathMLNode(name: name), count: count))
    }

    /// Silent script placeholders still consume the node budget, including a shared child list
    /// visited under many parents. No elapsed-time threshold is needed to detect the missing count.
    @Test("testSilentMultiscriptChildrenCountTowardSpeechBound") @MainActor func testSilentMultiscriptChildrenCountTowardSpeechBound() {
        for name in ["none", "mprescripts"] {
            let parent = multiscripts(skipped: name, count: 10_000)
            let root = MathMLNode(name: "math", children: Array(repeating: parent, count: 9_000))
            #expect(root.accessibilityDescription.split(separator: " ").count == 2, Comment(rawValue: name))
            for language in MathReading.languages {
                #expect(root.accessibilityDescription(locale: Locale(identifier: language)).text.split(separator: " ").count == 2, "\(name), \(language)")
            }
        }
    }

    @Test @MainActor func aReadingSaysWhatBoundItIsPast() {
        func exceeded(_ root: MathMLNode) -> MathLimit? { root.accessibilityDescription(locale: Locale(identifier: "fr")).exceededLimit }
        func nested(_ levels: Int) -> MathMLNode { (1..<levels).reduce(base) { inner, _ in MathMLNode(name: "mrow", children: [inner]) } }
        func row(_ nodes: Int) -> MathMLNode { MathMLNode(name: "math", children: Array(repeating: base, count: nodes - 1)) }
        func text(_ units: Int) -> MathMLNode { MathMLNode(name: "mtext", text: String(repeating: "a", count: units)) }
        #expect(exceeded(nested(MathLimits.depth)) == nil && exceeded(nested(MathLimits.depth + 1)) == .depth && exceeded(nested(5_000)) == .depth)
        #expect(exceeded(row(MathLimits.nodes)) == nil && exceeded(row(MathLimits.nodes + 1)) == .nodes)
        #expect(exceeded(text(MathLimits.textLength)) == nil && exceeded(text(MathLimits.textLength + 1)) == .textLength)
        // More of an app's tree than is handed over, in what is not read aloud: the tree alone knows of it.
        let hidden = MathMLNode(name: "mphantom", children: Array(repeating: base, count: 5 * MathLimits.nodes))
        #expect(exceeded(MathMLNode(name: "math", children: [hidden, base])) == .nodes)
    }

    @Test("testMultiscriptSpeechIncludesLastAllowedNode") @MainActor func testMultiscriptSpeechIncludesLastAllowedNode() {
        for name in ["none", "mprescripts"] {
            // math, mmultiscripts, base, placeholders, then the last allowed token.
            let parent = multiscripts(skipped: name, count: MathLimits.nodes - 4)
            let root = MathMLNode(name: "math", children: [parent, MathMLNode(name: "mi", text: "last"), MathMLNode(name: "mi", text: "past")])
            #expect(root.accessibilityDescription == "x last", Comment(rawValue: name))
        }
    }

    @Test("testPositionalScriptIncludesLastAllowedNodeAndOmitsBoundedLabels") @MainActor func testPositionalScriptIncludesLastAllowedNodeAndOmitsBoundedLabels() {
        for prescript in [false, true] {
            for superscript in [false, true] {
                // math, multiscripts, base, silent slots/marker, then last and past.
                let marker = prescript ? [MathMLNode(name: "mprescripts")] : []
                let slots = MathLimits.nodes - 4 - marker.count
                // Choose slot parity for the last token, adding one empty row outside
                // the multiscripts when necessary so the total budget stays identical.
                let extra = (slots % 2 == 1) == superscript ? 0 : 1
                let placeholders = Array(repeating: MathMLNode(name: "none"), count: slots - extra)
                let children = [base] + marker + placeholders + [MathMLNode(name: "mi", text: "last"), MathMLNode(name: "mi", text: "past")]
                let parent = MathMLNode(name: "mmultiscripts", children: children)
                let root = MathMLNode(name: "math", children: Array(repeating: MathMLNode(name: "mrow"), count: extra) + [parent])
                let side = prescript ? "left" : "right", kind = superscript ? "superscript" : "subscript"
                #expect(root.accessibilityDescription == "x \(side) \(kind) last")
                for language in MathReading.languages {
                    let text = root.accessibilityDescription(locale: Locale(identifier: language)).text
                    #expect(text.hasSuffix(" last"), Comment(rawValue: language))
                    #expect(!text.contains("past"), Comment(rawValue: language))
                }
            }
        }
    }

    @Test("testMultiscriptDepthBoundLeavesNoDanglingScriptLabels") @MainActor func testMultiscriptDepthBoundLeavesNoDanglingScriptLabels() {
        let token = MathMLNode(name: "mi", text: "last")
        for extra in [0, 1] {
            let script = (0..<(MathLimits.depth - 3 + extra)).reduce(token) { inner, _ in
                MathMLNode(name: "mrow", children: [inner])
            }
            let parent = MathMLNode(name: "mmultiscripts", children: [base, script, MathMLNode(name: "none")])
            let root = MathMLNode(name: "math", children: [parent])
            #expect(root.accessibilityDescription == (extra == 0 ? "x right subscript last" : "x"))
            for language in MathReading.languages {
                let text = root.accessibilityDescription(locale: Locale(identifier: language)).text
                if extra == 0 { #expect(text.hasSuffix(" last"), Comment(rawValue: language)) }
                else { #expect(text == "x", Comment(rawValue: language)) }
            }
        }
    }

    @Test("testMultiscriptTextBoundCountsUTF16AndLeavesNoDanglingLabels") @MainActor func testMultiscriptTextBoundCountsUTF16AndLeavesNoDanglingLabels() {
        for text in [String(repeating: "a", count: MathLimits.textLength - 1),
                     String(repeating: "𝑥", count: (MathLimits.textLength - 2) / 2)] {
            // The base spends one UTF-16 unit; the script fills or nearly fills the remaining budget.
            let script = MathMLNode(name: "mi", text: text)
            let parent = MathMLNode(name: "mmultiscripts", children: [base, script, MathMLNode(name: "mi", text: "past")])
            let root = MathMLNode(name: "math", children: [parent])
            #expect(root.accessibilityDescription == "x right subscript \(text)")
            for language in MathReading.languages {
                let reading = root.accessibilityDescription(locale: Locale(identifier: language)).text
                #expect(reading.hasSuffix(text), Comment(rawValue: language))
                #expect(!reading.contains("past"), Comment(rawValue: language))
            }
        }
        let script = MathMLNode(name: "mi", text: String(repeating: "a", count: MathLimits.textLength))
        let parent = MathMLNode(name: "mmultiscripts", children: [base, script, MathMLNode(name: "mi", text: "past")])
        let root = MathMLNode(name: "math", children: [parent])
        for language in MathReading.languages {
            #expect(root.accessibilityDescription(locale: Locale(identifier: language)).text == "x", Comment(rawValue: language))
        }
    }

    @Test("testSilentMultiscriptChildrenCountTowardLayoutBound") @MainActor func testSilentMultiscriptChildrenCountTowardLayoutBound() throws {
        let style = MathStyle(fontSize: 1, color: black)
        for name in ["none", "mprescripts"] {
            // A multiscripts and its base consume two nodes; an even number of none children
            // forms complete pairs, so the first case is valid and exactly at the bound.
            _ = try MathLayout(multiscripts(skipped: name, count: MathLimits.nodes - 2), style: style)
            #expect(throws: MathLayoutError.limitExceeded(.nodes), Comment(rawValue: name)) { try MathLayout(multiscripts(skipped: name, count: MathLimits.nodes), style: style) }
        }
    }

    @Test("testSharedSilentMultiscriptChildrenCountOnEveryLayoutVisit") @MainActor func testSharedSilentMultiscriptChildrenCountOnEveryLayoutVisit() {
        for name in ["none", "mprescripts"] {
            let parent = multiscripts(skipped: name, count: 10_000)
            let root = MathMLNode(name: "math", children: [parent, parent])
            #expect(throws: MathLayoutError.limitExceeded(.nodes), Comment(rawValue: name)) { try MathLayout(root, style: MathStyle(fontSize: 1, color: black)) }
        }
    }

    @Test("testIncompletePairsDiscardedByPrescriptsCountTowardLayoutBound") @MainActor func testIncompletePairsDiscardedByPrescriptsCountTowardLayoutBound() throws {
        let pair = [MathMLNode(name: "mi", text: "discarded"), MathMLNode(name: "mprescripts")]
        func root(_ pairs: Int) -> MathMLNode {
            MathMLNode(name: "mmultiscripts", children: [base] + Array(repeating: pair, count: pairs).flatMap { $0 })
        }
        let style = MathStyle(fontSize: 1, color: black)
        _ = try MathLayout(root((MathLimits.nodes - 2) / 2), style: style)
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(root(MathLimits.nodes / 2), style: style) }
    }
}
