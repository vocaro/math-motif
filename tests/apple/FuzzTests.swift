import CoreGraphics
import Darwin
import Foundation
@testable import MathMotif
import Testing

/// The same per-seed trees as the Rust sweeps, before layout or conversion to XML.
/// See src/core/tests/common/fuzz.rs for the byte format and the two aggregate checks.
struct FuzzChecksums {
    private let generator: String
    private let expected: [UInt64]

    init(_ generator: String, count: Int) throws {
        self.generator = generator
        let file = try #require(Bundle.module.url(forResource: generator, withExtension: "tsv", subdirectory: "fixtures/fuzz"))
        let lines = try String(contentsOf: file, encoding: .utf8).split(separator: "\n")
        try #require(lines.count == count, "\(generator) needs \(count) seed checksums")
        expected = try lines.enumerated().map { seed, line in
            let fields = line.split(separator: "\t")
            try #require(fields.count == 2 && fields[0] == String(seed), "\(generator) seed \(seed)")
            return try #require(UInt64(fields[1], radix: 16), "\(generator) seed \(seed)")
        }
    }

    func check(_ root: MathMLNode, seed: UInt64) {
        guard seed < expected.count else { return }
        let actual = Self.checksum(root)
        #expect(actual == expected[Int(seed)], "\(generator) seed \(seed) checksum \(String(actual, radix: 16))")
    }

    private static func checksum(_ root: MathMLNode) -> UInt64 {
        var hash: UInt64 = 0xcbf2_9ce4_8422_2325
        func add(_ text: String) {
            for byte in text.utf8 { hash = (hash ^ UInt64(byte)) &* 0x100_0000_01b3 }
        }
        func field(_ tag: String, _ text: String) {
            add("\(tag)\(text.utf8.count):")
            add(text)
        }
        var pending = [root]
        while let node = pending.popLast() {
            field("N", node.name)
            add("A\(node.attributes.count)")
            for (key, value) in node.attributes.sorted(by: { $0.key.utf8.lexicographicallyPrecedes($1.key.utf8) }) {
                field("K", key)
                field("V", value)
            }
            field("T", node.text)
            add("C\(node.children.count)")
            pending.append(contentsOf: node.children.reversed())
        }
        return hash
    }
}

/// A seeded generator of hostile `MathMLNode` trees: every element the engine knows and some it
/// does not, nested in any order, with absurd attribute values, odd text and U+FFFC anywhere.
/// Trees are built directly, as a host would from its own DOM, so they include shapes the XML
/// parser cannot produce (tokens with any children, text on any element).
struct MathFuzzer {
    private var state: UInt64
    /// Nodes this tree may still add.
    private var budget = 0

    init(seed: UInt64) { state = seed &* 0x9E37_79B9_7F4A_7C15 &+ 0xD1B5_4A32_D192_ED03 }

    /// SplitMix64: the same trees for the same seed on every machine and Swift version.
    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }

    mutating func below(_ bound: Int) -> Int { Int(next() % UInt64(max(bound, 1))) }
    mutating func chance(_ percent: Int) -> Bool { below(100) < percent }
    mutating func pick<T>(_ items: [T]) -> T { items[below(items.count)] }

    static let elementary = ["mstack", "mlongdiv", "msgroup", "msrow", "mscarries", "mscarry", "msline", "none"]
    static let tokens = ["mn", "mn", "mn", "mi", "mo", "mo", "mtext", "ms"]
    static let others = [
        "mglyph", "mglyph", "mrow", "mstyle", "mstyle", "mfrac", "msqrt", "mroot", "msub", "msup", "msubsup", "munder",
        "mover", "munderover", "mmultiscripts", "mprescripts", "mtable", "mtr", "mtd", "mlabeledtr", "mpadded",
        "mphantom", "menclose", "mfenced", "semantics", "annotation", "annotation-xml", "maction", "merror", "mspace",
        "math", "malignmark", "maligngroup",
    ]
    static let garbage = ["", "MSTACK", "foo", "m:mn", " mn", "\u{FFFC}", "mstack "]
    /// How many children an element is usually given, where the engine checks.
    static let arity = ["mfrac": 2, "mroot": 2, "msub": 2, "msup": 2, "msubsup": 3, "munder": 2, "mover": 2, "munderover": 3]

    static let integers = [
        "0", "1", "-1", "2", "-2", "3", "5", "-7", "19", "100", "-100", "20000", "-20000", "19999", "20001", "2147483647",
        "-2147483648", "2147483648", "-2147483649", "4294967296", "9223372036854775807", "-9223372036854775808",
        "9223372036854775808", "99999999999999999999", "-99999999999999999999", "+3", "1.5", "1e3", " 4 ", "", "x",
        "0x10", "\u{0663}", "nan", "inf", "-0", "+", "-", "００３", "+9223372036854775807", "-9223372036854775807",
    ]
    static let lengths = [
        "0", "1", "-1", "1em", "-1em", "0.5ex", "10px", "3pt", "1e308", "1e308em", "nan", "inf", "infinity", "-inf",
        "99999999999999999999em", "-99999999999999999999em", "1e9em", "999999999em", "1000000%", "-1000000%", "50%",
        "200%", ".", "..", "1..2em", "1.em", ".5em", "em", "", " ", "thin", "medium", "thick", "loose", "tight", "+5em",
        "-5em", "+", "-", "0.0000001pt", "5 em", "100width", "-100height", "2depth", "1e-320em", "veryverythickmathspace",
        "negativeveryverythickmathspace", "1in", "1000cm", "0.000000000000000000000000000001em", "small", "normal", "big",
        "999999999999999999999999999999999999999999999999999999999999999",
        "179769313486231570000000000000000000000000000000000000000000em",
    ]
    static let colors = ["red", "#fff", "#12345678", "transparent", "#gggggg", "", "#", "#1234567890", "#f00f", "BLUE"]
    static let booleans = ["true", "false", "TRUE", "", "1", " true "]
    static let keywords: [String: [String]] = [
        "longdivstyle": [
            "lefttop", "stackedrightright", "mediumstackedrightright", "shortstackedrightright", "righttop",
            "left/\\right", "left)(right", ":right=right", "stackedleftleft", "stackedleftlinetop", "mediumrightright",
            "", "LEFTTOP", " righttop ", "left/right", "x",
        ],
        "location": ["w", "nw", "n", "ne", "e", "se", "s", "sw", "", "x", "N", " s "],
        "crossout": [
            "none", "updiagonalstrike", "downdiagonalstrike", "verticalstrike", "horizontalstrike",
            "updiagonalstrike downdiagonalstrike verticalstrike horizontalstrike", "none updiagonalstrike", "", "x", "  ",
            "UPDIAGONALSTRIKE\tverticalstrike",
        ],
        "stackalign": ["left", "center", "right", "decimalpoint", "", "x", "LEFT"],
        "charalign": ["left", "center", "right", "", "x"],
        "align": [
            "top", "bottom", "center", "baseline", "axis", "top 1", "bottom -1", "center 2", "baseline 0", "axis 3",
            "top 9223372036854775807", "bottom -9223372036854775808", "center 99999999999999999999", "top -2", "x 1", "",
            " ", "top x", "1", "-1 top", "top 1 2", "axis -1", "baseline 2", "bottom 20000",
        ],
        "decimalpoint": [".", ",", "", " ", "\u{066B}", "1", "ab", "\u{FFFC}", "7"],
        "scriptsizemultiplier": ["0.6", "10", "0.11", "0.1", "0", "-1", "1e308", "nan", "inf", "10.0000001", "1", "", "x"],
        "mathvariant": ["bold", "italic", "double-struck", "fraktur", "normal", "bold-italic", "monospace", "x", ""],
        "src": ["one", "small", "wide", "tall", "nil", "", "other", "big"],
        "alt": ["", "alt", "x\u{FFFC}y", " ", "a  b\n", "\u{FFFC}", String(repeating: "w", count: 200), "1"],
        "notation": [
            "longdiv", "box", "roundedbox", "circle", "left right top bottom", "updiagonalstrike downdiagonalstrike",
            "verticalstrike horizontalstrike", "actuarial", "radical", "madruwb", "phasorangle", "", "x",
        ],
        "open": ["(", "", "[", "\u{FFFC}", "((("], "close": [")", "", "]", "|"], "separators": [",", "", ";,", " ", "\u{FFFC}"],
        "lquote": ["\u{FFFC}", "", "\u{AB}"], "rquote": ["\u{FFFC}", "", "\u{BB}"],
        "form": ["prefix", "infix", "postfix", ""], "display": ["block", "inline", ""],
        "columnalign": ["left", "center right", "", "x"], "rowalign": ["top", "bottom axis", "baseline", ""],
        "frame": ["solid", "dashed", "none"], "rowlines": ["solid", "dashed none"], "columnlines": ["solid", "none dashed"],
        "side": ["left", "right", "leftoverlap"], "bevelled": ["true", "false"],
        "numalign": ["left", "right"], "denomalign": ["left", "right"],
        "fontweight": ["bold", "normal"], "fontstyle": ["italic", "normal"],
    ]
    static let integerNames = ["position", "position", "shift", "shift", "length", "length", "selection", "scriptlevel", "rowspan", "columnspan"]
    static let lengthNames = [
        "charspacing", "leftoverhang", "rightoverhang", "mslinethickness", "width", "height", "depth", "valign",
        "mathsize", "fontsize", "lspace", "rspace", "scriptminsize", "linethickness", "voffset", "rowspacing",
        "columnspacing", "minsize", "maxsize",
    ]
    static let colorNames = ["mathbackground", "mathcolor", "color"]
    static let booleanNames = [
        "displaystyle", "stretchy", "symmetric", "largeop", "movablelimits", "accent", "accentunder", "fence", "separator",
        "equalrows", "equalcolumns",
    ]
    static let texts = [
        "", "0", "1", "7", "12", "345", "1,234", "3.14", "2,327", " 1 156 ", "\u{0663}\u{066B}\u{0661}\u{0664}", "0.5", ".", ",",
        "..", "1.2.3", "-", "+", "\u{D7}", "\u{F7}", "=", "\u{2212}", "(", ")", "\u{2211}", "\u{222B}", "x", "sin", "\u{FFFC}",
        "\u{FFFC}\u{FFFC}\u{FFFC}", "a\u{FFFC}b", "1\u{FFFC}2.\u{FFFC}", " \u{FFFC} ", "\u{2061}", "\u{2062}", "e\u{301}",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", "\u{1F1EB}\u{1F1F7}", "\u{0}", "\t\n\r ", "  7  ", "\u{5D0}\u{5D1}",
        "\u{661}\u{662}\u{663}", "\u{200B}", "\u{202E}abc", "\u{FE0F}", "\u{0301}", "\u{1D7D8}", "A\u{0308}\u{0301}\u{0327}",
        "\u{FFFD}", "'", "\u{E000}", "\u{10FFFF}", "1 000 000", "9\u{FFFC}", "\u{FFFC}.", "|", "\u{2192}", "\u{23DE}", "^",
        String(repeating: "9", count: 40), String(repeating: "1.", count: 30),
    ]

    mutating func attributes(for name: String) -> [String: String] {
        var result: [String: String] = [:]
        // What an element reads, most of the time; anything at all, sometimes.
        let likely: [String] = switch name {
        case "mstack", "mlongdiv": ["align", "stackalign", "charalign", "charspacing", "longdivstyle", "decimalpoint"]
        case "msgroup": ["position", "shift"]
        case "msrow": ["position"]
        case "mscarries": ["position", "location", "crossout", "scriptsizemultiplier"]
        case "mscarry": ["location", "crossout"]
        case "msline": ["position", "length", "leftoverhang", "rightoverhang", "mslinethickness"]
        case "mglyph": ["src", "src", "alt", "width", "height", "valign", "mathbackground"]
        case "mstyle": ["decimalpoint", "scriptsizemultiplier", "scriptlevel", "mathsize", "scriptminsize"]
        case "maction": ["selection"]
        case "mtable": ["align", "rowspacing", "columnspacing", "columnalign", "rowalign", "frame", "rowlines", "columnlines",
                        "equalrows", "equalcolumns", "width", "side"]
        case "mtr", "mlabeledtr", "mtd": ["rowspan", "columnspan", "rowalign", "columnalign"]
        case "mo": ["form", "stretchy", "symmetric", "largeop", "movablelimits", "accent", "fence", "separator", "lspace",
                    "rspace", "minsize", "maxsize"]
        case "mfrac": ["linethickness", "bevelled", "numalign", "denomalign"]
        case "mpadded": ["width", "height", "depth", "lspace", "voffset"]
        case "mspace": ["width", "height", "depth"]
        case "menclose": ["notation"]
        case "mfenced": ["open", "close", "separators"]
        case "munder", "mover", "munderover": ["accent", "accentunder", "align"]
        case "ms": ["lquote", "rquote"]
        default: []
        }
        for _ in 0..<below(4) {
            let all = Self.integerNames + Self.lengthNames + Self.colorNames + Self.booleanNames + Array(Self.keywords.keys).sorted()
            let attribute = !likely.isEmpty && chance(75) ? pick(likely) : pick(all)
            if chance(4) {
                result[attribute] = pick(Self.integers + Self.lengths + Self.texts)
            } else if let values = Self.keywords[attribute] {
                result[attribute] = pick(values)
            } else if Self.integerNames.contains(attribute) {
                result[attribute] = chance(60) ? String(below(9) - 4) : pick(Self.integers)
            } else if Self.lengthNames.contains(attribute) {
                result[attribute] = pick(Self.lengths)
            } else if Self.colorNames.contains(attribute) {
                result[attribute] = pick(Self.colors)
            } else {
                result[attribute] = pick(Self.booleans)
            }
        }
        return result
    }

    mutating func name(inStack: Bool) -> String {
        let roll = below(200)
        if roll == 0 { return pick(Self.garbage) }
        if roll < (inStack ? 110 : 60) { return pick(Self.elementary) }
        if roll < 165 { return pick(Self.tokens) }
        return pick(Self.others)
    }

    mutating func node(_ name: String, depth: Int, maxDepth: Int) -> MathMLNode {
        budget -= 1
        var node = MathMLNode(name: name, attributes: attributes(for: name))
        let isToken = Self.tokens.contains(name)
        if isToken || chance(3) { node.text = pick(Self.texts) }
        guard depth < maxDepth, budget > 0 else { return node }
        var count: Int
        if isToken || name == "mglyph" || name == "none" || name == "msline" || name == "mspace" {
            // These have no element children, apart from a token's `mglyph`s. A host's tree may.
            count = chance(isToken ? 25 : 6) ? 1 + below(3) : 0
        } else if let fixed = Self.arity[name], chance(92) {
            count = fixed
        } else if chance(2) {
            count = 40 + below(160)
        } else {
            count = [0, 1, 1, 2, 2, 2, 3, 3, 4, 5, 7][below(11)]
            if name == "mlongdiv", chance(92) { count = max(count, 2 + below(3)) }
        }
        let inStack = Self.elementary.contains(name)
        while count > 0, budget > 0 {
            count -= 1
            let child = isToken && chance(80) ? "mglyph" : self.name(inStack: inStack)
            node.children.append(self.node(child, depth: depth + 1, maxDepth: maxDepth))
        }
        return node
    }

    /// One tree. Most are small and shallow, so that layout gets past its first error; a few are
    /// wide, and a few nest past the engine's depth bound.
    mutating func tree() -> MathMLNode {
        budget = [12, 30, 60, 60, 120, 250][below(6)]
        let maxDepth = chance(3) ? 70 : 3 + below(7)
        let root = chance(70) ? pick(["mstack", "mlongdiv", "mstack", "mlongdiv", "msgroup", "msrow", "mscarries"]) : "math"
        var tree = node(root, depth: 0, maxDepth: maxDepth)
        if maxDepth == 70 {
            // A chain to the bottom: random trees seldom reach the bound on their own.
            for _ in 0..<(40 + below(40)) {
                let wrapper = pick(["mstack", "msrow", "msgroup", "mscarries", "mscarry", "mlongdiv", "mstyle", "mrow", "mn", "msqrt"])
                var children = [tree]
                if wrapper == "mlongdiv" { children = [MathMLNode(name: "mn", text: "3"), MathMLNode(name: "none"), tree] }
                tree = MathMLNode(name: wrapper, attributes: attributes(for: wrapper), children: children)
            }
        }
        return chance(50) ? MathMLNode(name: "math", children: [tree]) : tree
    }
}

/// Layout, drawing and speech must return for any tree: no trap, no hang, bounded results. A class,
/// so that its lazy fixtures are made once per test, when first used.
@Suite(.timeLimit(.minutes(10))) final class FuzzTests: MathTestCase {
    private let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!

    private func bitmap(_ width: Int, _ height: Int) -> CGContext {
        CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: sRGB,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    }

    private func image(_ width: Int, _ height: Int) -> CGImage {
        let context = bitmap(width, height)
        context.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage()!
    }

    private lazy var images: MathImageProvider = {
        let images = ["one": image(1, 1), "small": image(16, 8), "wide": image(2000, 1), "tall": image(1, 2000),
                      "other": image(3, 5), "big": image(600, 400)]
        return MathImageProvider { images[$0] }
    }()

    private lazy var canvas = bitmap(64, 64)
    private let locales = ["en", "fr-CA", "de", "es-MX", "it", "ja"].map(Locale.init(identifier:))

    /// How much a host handed over: speech and layout may not do work out of proportion to it.
    private func size(of node: MathMLNode) -> Int {
        var total = 0, pending = [node]
        while let next = pending.popLast() {
            total += 1 + next.text.utf8.count + next.attributes.reduce(0) { $0 + $1.key.utf8.count + $1.value.utf8.count }
            pending.append(contentsOf: next.children)
        }
        return total
    }

    private func xml(_ node: MathMLNode) -> String {
        func escaped(_ text: String) -> String {
            text.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
                .replacingOccurrences(of: "\"", with: "&quot;")
        }
        var result = "<\(node.name)"
        for (key, value) in node.attributes.sorted(by: { $0.key < $1.key }) { result += " \(key)=\"\(escaped(value))\"" }
        result += ">"
        // An `mglyph` goes where its marker is, as the parser reads it back.
        var glyphs = node.children.filter { $0.name == "mglyph" }[...]
        for scalar in node.text.unicodeScalars {
            if scalar == "\u{FFFC}", let glyph = glyphs.popFirst() { result += xml(glyph) } else { result += escaped(String(scalar)) }
        }
        for child in node.children where child.name != "mglyph" { result += xml(child) }
        for glyph in glyphs { result += xml(glyph) }
        return result + "</\(node.name)>"
    }

    /// Lays out, draws and reads one tree, and checks what must hold of any result. Returns
    /// whether layout succeeded.
    @discardableResult
    private func exercise(_ tree: MathMLNode, style: MathStyle, _ label: String, sourceLocation: SourceLocation = #_sourceLocation) -> Bool {
        var succeeded = false
        do {
            let layout = try MathLayout(tree, style: style)
            succeeded = true
            for extent in [layout.width, layout.ascent, layout.descent] {
                #expect(extent.isFinite && extent >= 0 && extent <= MathLimits.extent, "\(label): extent \(extent)", sourceLocation: sourceLocation)
            }
            layout.draw(in: canvas, baselineOrigin: CGPoint(x: 4, y: 24))
        } catch let error as MathLayoutError {
            switch error {
            case .unsupported, .invalidMarkup, .limitExceeded: break
            default: Issue.record("\(label): \(error)", sourceLocation: sourceLocation)
            }
        } catch {
            Issue.record("\(label): \(error)", sourceLocation: sourceLocation)
        }
        // A reading says each node at most once, in a few words.
        let bound = 200 * (size(of: tree) + 1)
        for locale in locales {
            let reading = tree.accessibilityDescription(locale: locale)
            #expect(reading.text.utf8.count <= bound, "\(label): \(locale.identifier) reading", sourceLocation: sourceLocation)
        }
        return succeeded
    }

    private func run(seeds: Range<UInt64>, trace: Bool = false) throws -> (laidOut: Int, slowest: (seed: UInt64, seconds: Double)) {
        var laidOut = 0, slowest: (seed: UInt64, seconds: Double) = (0, 0)
        let checksums = try FuzzChecksums("trees", count: 400)
        for seed in seeds {
            if trace { FileHandle.standardError.write(Data("seed \(seed)\n".utf8)) }
            var fuzzer = MathFuzzer(seed: seed)
            let tree = fuzzer.tree()
            checksums.check(tree, seed: seed)
            let fontSize: CGFloat = fuzzer.chance(80) ? 20 : fuzzer.pick([1, 0.5, 7, 100, 1000, 0, -3])
            let style = MathStyle(fontSize: fontSize, color: black, isDisplay: fuzzer.chance(30),
                                  imageProvider: fuzzer.chance(70) ? images : nil)
            let start = Date()
            if exercise(tree, style: style, "seed \(seed)") { laidOut += 1 }
            // The same markup through the parser, which drops what XML cannot say: whole, then
            // damaged (cut short, with bytes changed, or in UTF-16), which it mostly refuses.
            if seed % 4 == 0 {
                let markup = xml(tree)
                var damaged = Data(markup.utf8)
                switch fuzzer.below(3) {
                case 0: damaged = damaged.prefix(fuzzer.below(damaged.count))
                case 1: for _ in 0...fuzzer.below(3) { damaged[fuzzer.below(damaged.count)] = UInt8(truncatingIfNeeded: fuzzer.next()) }
                default: damaged = markup.data(using: fuzzer.chance(50) ? .utf16 : .utf16BigEndian) ?? damaged
                }
                for (data, label) in [(Data(markup.utf8), "parsed"), (damaged, "damaged")] {
                    if let parsed = try? MathMLNode.parse(xml: data) { exercise(parsed, style: style, "seed \(seed) \(label)") }
                }
            }
            let seconds = Date().timeIntervalSince(start)
            if seconds > slowest.seconds { slowest = (seed, seconds) }
        }
        return (laidOut, slowest)
    }

    /// The regression guard: a fixed range of seeds and bounded layout/speech output.
    ///
    /// For hunting, `FUZZ_SEEDS=start:count` runs that range instead, and `FUZZ_TRACE=1` names each
    /// seed on stderr before it runs, so the last line before a crash is the seed that crashed.
    @Test("testRandomTreesNeitherTrapNorHang") @MainActor func testRandomTreesNeitherTrapNorHang() throws {
        let environment = ProcessInfo.processInfo.environment
        let asked = (environment["FUZZ_SEEDS"] ?? "").split(separator: ":").compactMap { UInt64($0) }
        let seeds: Range<UInt64> = asked.count == 2 ? asked[0]..<(asked[0] + asked[1]) : 0..<400
        let result = try run(seeds: seeds, trace: environment["FUZZ_TRACE"] != nil)
        print("FUZZ \(seeds): laid out \(result.laidOut); slowest seed \(result.slowest.seed) \(result.slowest.seconds)s")
        // Enough of the trees must get through layout for this to test more than its errors.
        if seeds.count >= 100 { #expect(result.laidOut > seeds.count / 4) }
        // Timing names slow seeds for investigation. Complexity regressions have directed
        // same-shape CPU growth guards; these varied trees assert geometry and speech budgets.
    }

    // MARK: Directed cases

    private func n(_ name: String, _ attributes: [String: String] = [:], _ children: [MathMLNode] = [],
                   text: String = "") -> MathMLNode {
        MathMLNode(name: name, attributes: attributes, children: children, text: text)
    }

    private let one = MathMLNode(name: "mn", text: "1")

    /// Stack consumed from the pthread's top to an image-provider callback at the bottom
    /// of the deepest supplied tree that lays out, including the caller's frames.
    private static func stackUse(_ trees: [MathMLNode]) -> UInt {
        final class Lowest: @unchecked Sendable { var address = UInt.max }
        let lowest = Lowest()
        let provider = MathImageProvider { _ in
            var marker = 0
            withUnsafeMutablePointer(to: &marker) { lowest.address = min(lowest.address, UInt(bitPattern: $0)) }
            return nil
        }
        let style = MathStyle(fontSize: 20, color: CGColor(gray: 0, alpha: 1), imageProvider: provider)
        for tree in trees {
            lowest.address = UInt.max
            let top = UInt(bitPattern: pthread_get_stackaddr_np(pthread_self()))
            if (try? MathLayout(tree, style: style)) != nil, lowest.address < top { return top - lowest.address }
        }
        return 0
    }

    /// Structural elements have different frame sizes. Each must leave room for host callbacks
    /// on workers, even when a more affordable shape reaches the depth ceiling.
    @Test("testNestedStacksLeaveRoomForHostCallbacks") @MainActor func testNestedStacksLeaveRoomForHostCallbacks() {
        let none = n("none")
        let others: [(MathMLNode) -> MathMLNode] = [
            { self.n("munderover", [:], [$0, self.one, self.one]) }, { self.n("menclose", ["notation": "longdiv"], [$0]) },
            { self.n("mtable", [:], [self.n("mtr", [:], [self.n("mtd", [:], [$0])])]) }, { self.n("mpadded", [:], [$0]) },
            { self.n("mfrac", [:], [$0, self.one]) }, { self.n("msqrt", [:], [$0]) },
        ]
        let elementary: [(String, (MathMLNode) -> MathMLNode)] = [
            ("mstack", { self.n("mstack", [:], [$0]) }),
            ("divisor", { self.n("mlongdiv", [:], [$0, none, self.one]) }),
            ("result", { self.n("mlongdiv", ["longdivstyle": "stackedrightright"], [none, $0, self.one]) }),
            ("dividend", { self.n("mlongdiv", [:], [none, none, $0]) }),
            ("msrow", { self.n("msrow", [:], [$0]) }),
            ("mstyle", { self.n("mstack", [:], [self.n("mstyle", [:], [$0])]) }),
            ("msgroup", { self.n("mstack", [:], [self.n("msgroup", [:], [$0])]) }),
            ("mscarries", { self.n("mscarries", [:], [$0]) }),
            ("mscarry", { self.n("mscarry", [:], [$0, self.one]) }),
        ]
        let leaf = n("mtext", [:], [n("mglyph", ["src": "s", "alt": "a"])])
        let cases = (others.enumerated().map { ("structural \($0.offset)", $0.element) } + elementary).map { name, wrap in
            (name, stride(from: MathLimits.depth, to: 0, by: -1).map { levels in
                (0..<levels).reduce(leaf) { inner, _ in wrap(inner) }
            })
        }
        // Issues are recorded on the test's own task, so the thread hands its measurements back.
        nonisolated(unsafe) var measured: [(name: String, used: UInt, available: UInt)] = []
        #expect(LineBreakingFuzzTests.onThread(stack: 512 << 10) {
            // The 128 KB reserve is checked at element entry. The token/font/provider path
            // spends some of it afterwards; this fixture must still leave at least half.
            let available = UInt(pthread_get_stacksize_np(pthread_self()) - (64 << 10))
            for (name, trees) in cases {
                measured.append((name, Self.stackUse(trees), available))
            }
        } == nil)
        #expect(measured.count == cases.count)
        for (name, used, available) in measured {
            #expect(used > 0, Comment(rawValue: name))
            #expect(used <= available, "\(name) nested to the affordable depth")
        }
    }

    /// Speech is bounded as layout is: in text, and in nodes whichever element they are children of.
    @Test("testSpeechIsBoundedInTextAndInWidth") @MainActor func testSpeechIsBoundedInTextAndInWidth() {
        func reading(_ node: MathMLNode) -> String { node.accessibilityDescription(locale: Locale(identifier: "fr")).text }
        func words(_ node: MathMLNode) -> Int { reading(node).split(separator: " ").count }
        // A host's tree may hold one long string many times over: 5 MB of it in each of these.
        let long = String(repeating: "a", count: 1_000), bound = MathLimits.textLength + 2 * long.count
        #expect(reading(n("math", [:], Array(repeating: n("mtext", [:], [], text: long), count: 5_000))).utf16.count <= bound)
        #expect(reading(n("math", [:], Array(repeating: n("mglyph", ["alt": long]), count: 5_000))).utf16.count <= bound)
        let glyphs = Array(repeating: n("mglyph", ["alt": long]), count: 5_000)
        #expect(reading(n("mi", [:], glyphs)).utf16.count <= bound)
        // And none of it is gathered past the bound: 1 GB of `alt` here, which took a minute to join.
        let longer = n("mglyph", ["alt": String(repeating: "a", count: 50_000)])
        let small = n("mi", [:], Array(repeating: longer, count: 1_900))
        let large = n("mi", [:], Array(repeating: longer, count: 19_000))
        // The text budget is exhausted in the first few glyphs for both inputs. Checking
        // growth catches joining all 1 GB before truncating it, regardless of CPU speed.
        assertCPUScaling(factor: 5, "glyph text past the budget", baseline: {
            #expect(reading(small).utf16.count <= bound)
        }, larger: {
            #expect(reading(large).utf16.count <= bound)
        })
        let fences = Array(repeating: n("mfenced", ["open": long, "close": long]), count: 5_000)
        #expect(reading(n("math", [:], fences)).utf16.count <= bound)
        let powers = Array(repeating: n("msup", [:], [one, n("mn", [:], [], text: long)]), count: 5_000)
        #expect(reading(n("math", [:], powers)).utf16.count <= 20 * bound)
        // Within the bound nothing is lost.
        #expect(reading(n("mtext", [:], [], text: String(repeating: "a", count: MathLimits.textLength))).utf16.count == MathLimits.textLength)
        // Past the node bound an element says nothing of its children: no row, script or separator.
        let limit = MathLimits.nodes, many = Array(repeating: one, count: 100_000)
        for name in ["mtable", "mmultiscripts", "mfenced", "mrow", "msqrt"] {
            #expect(words(n(name, [:], many)) <= 4 * limit, Comment(rawValue: name))
        }
        #expect(words(n("mtable", [:], Array(repeating: n("mtr"), count: 100_000))) <= 4 * limit)
        #expect(words(n("mtable", [:], [n("mtr", [:], many)])) <= 4 * limit)
    }
}
