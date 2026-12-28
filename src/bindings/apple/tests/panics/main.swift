// The package's tests of a panic in the core: the call throws `internalError`, and the library works afterwards.
// They are a program and not part of the package's test target, whose core is the one that is shipped and cannot
// be made to panic. scripts/build-panic-tests.sh builds them, with the package's sources, on a core that can.
import CoreGraphics
import Foundation

/// Makes one call of this thread into the core panic: the next, before it does anything, or the next that parses
/// or lays out, once it has its result (src/capi/src/hooks.rs).
@_silgen_name("math_motif_test_panic")
func panicNext(_ isAfterWork: Bool)

nonisolated(unsafe) var failures = 0

func check(_ condition: Bool, _ what: String, line: Int = #line) {
    if condition { return }
    failures += 1
    print("main.swift:\(line): \(what)")
}

func checkInternalError(_ what: String, line: Int = #line, _ work: () throws -> Void) {
    do {
        try work()
        check(false, "\(what) did not throw", line: line)
    } catch {
        check(error as? MathLayoutError == .internalError, "\(what) threw \(error)", line: line)
    }
}

let xml = Data("<math><mfrac><mi>a</mi><msqrt><mn>2</mn></msqrt></mfrac></math>".utf8)
let latex = "\\frac{a}{\\sqrt{2}}"
let style = MathStyle(fontSize: 20, color: CGColor(gray: 0, alpha: 1))

/// What the library makes of the formula: its tree from both parsers, its size, its rows and its reading.
struct Results: Equatable, Sendable {
    let node, latexNode: MathMLNode
    let size: [CGFloat]
    let rows: Int
    let reading: String

    init() throws {
        node = try MathMLNode.parse(xml: xml)
        latexNode = try MathMLNode.parse(latex: latex)
        let layout = try MathLayout(node, style: style)
        size = [layout.width, layout.ascent, layout.descent, layout.axisHeight]
        rows = layout.rows.count
        reading = node.accessibilityDescription
    }
}

func onAnotherThread(_ work: @escaping @Sendable () -> Void) {
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread {
        work()
        done.signal()
    }
    done.wait()
}

let before = try Results()
check(before.size.allSatisfy { $0 > 0 } && before.rows == 1 && !before.reading.isEmpty, "the formula is laid out and read")

/// The library gives what it gave before any panic, on this thread and on another, and an error of the markup is
/// still that error, with its own detail.
func checkWorks(_ after: String, line: Int = #line) {
    let work: @Sendable () -> Void = {
        do { check(try Results() == before, "another result after \(after)", line: line) } catch {
            check(false, "\(error) after \(after)", line: line)
        }
        do {
            _ = try MathLayout(MathMLNode(name: "video"), style: style)
            check(false, "an unsupported element was laid out after \(after)", line: line)
        } catch {
            check(error as? MathLayoutError == .unsupported("video"), "\(error) after \(after)", line: line)
        }
    }
    work()
    onAnotherThread(work)
}

let tests: [(String, @Sendable () -> Void)] = [
    ("a panic before a parse", {
        panicNext(false)
        checkInternalError("the MathML parser") { _ = try MathMLNode.parse(xml: xml) }
        panicNext(false)
        checkInternalError("the LaTeX parser") { _ = try MathMLNode.parse(latex: latex) }
        checkWorks("a panic before a parse")
    }),
    ("a panic after a parse", {
        panicNext(true)
        checkInternalError("the MathML parser") { _ = try MathMLNode.parse(xml: xml) }
        panicNext(true)
        checkInternalError("the LaTeX parser") { _ = try MathMLNode.parse(latex: latex) }
        checkWorks("a panic after a parse")
    }),
    ("a panic in a layout", {
        panicNext(true)
        checkInternalError("the layout") { _ = try MathLayout(before.node, style: style) }
        checkWorks("a panic in a layout")
    }),
    ("a panic on another thread", {
        onAnotherThread {
            panicNext(true)
            checkInternalError("the layout") { _ = try MathLayout(before.node, style: style) }
        }
        checkWorks("a panic on another thread")
    }),
    ("many panics", {
        for _ in 0..<100 {
            panicNext(true)
            checkInternalError("the layout") { _ = try MathLayout(before.node, style: style) }
        }
        checkWorks("many panics")
    }),
]
var failed = 0
for (name, test) in tests {
    failures = 0
    test()
    if failures > 0 {
        failed += 1
        print("FAILED \(name)")
    }
}
print("\(tests.count - failed) of \(tests.count) Swift panic tests passed")
exit(failed == 0 ? 0 : 1)
