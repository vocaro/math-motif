import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// Line breaking (MathML 3, 3.1.7): rows, where they break, how they are indented and stacked.
@Suite(.timeLimit(.minutes(10))) struct LineBreakingTests: MathTestCase {
    let em: CGFloat = 20
    /// The space each side of a binary operator and of a relation.
    var medium: CGFloat { em * 4 / 18 }
    var thick: CGFloat { em * 5 / 18 }
    /// And of a product.
    var product: CGFloat { em * productSpace }

    func broken(_ body: String, width: CGFloat = .infinity, first: CGFloat? = nil, display: Bool = false) throws -> MathLayout {
        try MathLayout(node(body, display: display), style: MathStyle(fontSize: em, color: black), maximumWidth: width,
                       firstRowMaximumWidth: first)
    }

    func width(_ body: String) throws -> CGFloat { try layout(body, size: em).width }

    func mi(_ name: String) -> String { "<mi>\(name)</mi>" }
    func mo(_ text: String, _ attributes: String = "") -> String { "<mo \(attributes)>\(text)</mo>" }
    func red(_ text: String, _ attributes: String = "") -> String { mo(text, "mathcolor=\"red\" \(attributes)") }
    func blue(_ text: String, _ attributes: String = "") -> String { mo(text, "mathcolor=\"blue\" \(attributes)") }

    enum Tint { case any, red, blue }

    /// Draws one row alone, as a host placing rows on text lines does, and returns the bounds of
    /// its ink (or of its ink of one color), in points relative to the row's baseline origin, y up.
    func ink(_ row: MathLayout.Row, _ tint: Tint = .any, margin: CGFloat = 20) -> CGRect? {
        let scale: CGFloat = 2
        let width = Int((row.width + 2 * margin) * scale), height = Int((row.ascent + row.descent + 2 * margin) * scale)
        let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.scaleBy(x: scale, y: scale)
        row.draw(in: context, baselineOrigin: CGPoint(x: margin, y: margin + row.descent))
        let pixels = context.data!.bindMemory(to: UInt8.self, capacity: width * height * 4)
        var minX = Int.max, minY = Int.max, maxX = -1, maxY = -1
        for y in 0..<height {
            for x in 0..<width {
                let pixel = (y * width + x) * 4
                let r = Int(pixels[pixel]), g = Int(pixels[pixel + 1]), b = Int(pixels[pixel + 2]), a = Int(pixels[pixel + 3])
                let matches = switch tint {
                case .any: a > 24
                case .red: r > 96 && g * 3 < r && b * 3 < r
                case .blue: b > 96 && r * 3 < b && g * 3 < b
                }
                if matches { minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y) }
            }
        }
        guard maxX >= 0 else { return nil }
        let top = CGFloat(height - minY) / scale, bottom = CGFloat(height - maxY - 1) / scale
        return CGRect(x: CGFloat(minX) / scale - margin, y: bottom - margin - row.descent,
                      width: CGFloat(maxX - minX + 1) / scale, height: top - bottom)
    }

    /// The index of each row that draws something in `tint`.
    func rows(_ layout: MathLayout, drawing tint: Tint) -> [Int] {
        layout.rows.indices.filter { ink(layout.rows[$0], tint) != nil }
    }

    /// Whether the row's first ink, at its left edge, is of `tint`: the operator a line broke before.
    func starts(_ row: MathLayout.Row, with tint: Tint) -> Bool {
        guard let colored = ink(row, tint), let all = ink(row) else { return false }
        return colored.minX <= all.minX + 0.5
    }

    func ends(_ row: MathLayout.Row, with tint: Tint) -> Bool {
        guard let colored = ink(row, tint), let all = ink(row) else { return false }
        return colored.maxX >= all.maxX - 0.5
    }

    /// Asserts the widths of a layout's rows, top to bottom.
    func assertWidths(_ layout: MathLayout, _ expected: [CGFloat], _ message: String = "", sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(layout.rows.count == expected.count, Comment(rawValue: message), sourceLocation: sourceLocation)
        for (row, width) in zip(layout.rows, expected) {
            #expect(abs(row.width - width) <= 0.01, Comment(rawValue: message), sourceLocation: sourceLocation)
        }
    }

    /// "alpha + beta + …" from names, with `plus` between them.
    func sum(_ names: [String], _ plus: String = "<mo>+</mo>") -> String { names.map(mi).joined(separator: plus) }

    let names = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta"]

    // MARK: Rows

    @Test("testOneRowWithoutAWidthIsTheLayoutItWas") @MainActor func testOneRowWithoutAWidthIsTheLayoutItWas() throws {
        let body = "<mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac>"
        let plain = try MathLayout(node(body, display: true), style: MathStyle(fontSize: em, color: black))
        #expect(plain.rows.count == 1)
        let row = try #require(plain.rows.first)
        #expect(row.origin == .zero)
        #expect(row.origin.y.sign == .plus, "zero, not minus zero")
        #expect([row.width, row.ascent, row.descent] == [plain.width, plain.ascent, plain.descent])
        // A width it fits changes nothing, to the last bit: exactly its own width is enough.
        for width in [plain.width, plain.width + 100, 1e9] {
            let fitted = try broken(body, width: width, display: true)
            #expect(fitted.rows.count == 1)
            #expect([fitted.width, fitted.ascent, fitted.descent] == [plain.width, plain.ascent, plain.descent])
            #expect(ink(fitted) == ink(plain))
        }
        #expect(ink(row) == ink(plain), "the one row draws what the layout draws")
    }

    @Test("testRowsFitTheLineAndTogetherHoldTheFormula") @MainActor func testRowsFitTheLineAndTogetherHoldTheFormula() throws {
        let body = "<mi>y</mi><mo>=</mo>" + sum(names)
        let whole = try width(body)
        for limit in [whole - 1, whole * 0.7, whole * 0.5, whole * 0.3, 120, 90] {
            let layout = try broken(body, width: limit)
            #expect(layout.rows.count > 1, "\(limit)")
            for row in layout.rows { #expect(row.origin.x + row.width <= limit + 0.001, "\(limit)") }
            #expect(layout.widestUnbreakableWidth <= limit)
            // Every break here is before a "+", whose space before it is trimmed and nothing else.
            let content = layout.rows.reduce(0) { $0 + $1.width }
            #expect(abs((content + CGFloat(layout.rows.count - 1) * medium) - whole) <= 0.01, "\(limit)")
            // The layout's box: the first row's baseline, down through the last row.
            #expect(abs(layout.width - (layout.rows.map { $0.origin.x + $0.width }.max()!)) <= 0.001)
            #expect(abs(layout.ascent - layout.rows[0].ascent) <= 0.001)
            #expect(abs(layout.descent - (layout.rows.last!.descent - layout.rows.last!.origin.y)) <= 0.001)
            #expect(layout.rows[0].origin == .zero)
            for (above, below) in zip(layout.rows, layout.rows.dropFirst()) {
                #expect(below.origin.y + below.ascent < above.origin.y - above.descent + 0.001, "rows do not overlap")
            }
        }
        // Fuller rows are preferred: as few rows as the width allows.
        let half = try broken(body, width: whole * 0.55)
        #expect(half.rows.count == 2)
    }

    @Test("testRowsAreDrawnAloneInsideTheirOwnBoxes") @MainActor func testRowsAreDrawnAloneInsideTheirOwnBoxes() throws {
        // Italic letters lean past their advances, more so where an invisible times starts the row.
        let bodies: [(String, CGFloat)] = [
            ("<mi>f</mi><mo>=</mo>" + sum(names), 100),
            (["j", "f", "j", "f", "j", "f", "j", "f"].map(mi).joined(separator: "<mo>\u{2062}</mo>"), 22),
            ("<mi>y</mi><mo>=</mo><msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><mi>f</mi><mo>+</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>+</mo><msqrt><mi>x</mi></msqrt><mo>+</mo><mover><mi>A</mi><mo>~</mo></mover>", 60),
        ]
        for (body, limit) in bodies {
            for display in [false, true] {
                let layout = try broken(body, width: limit, display: display)
                #expect(layout.rows.count > 2, Comment(rawValue: body))
                var union: CGRect?
                for row in layout.rows {
                    guard let ink = ink(row) else { Issue.record(Comment(rawValue: body)); continue }
                    #expect(ink.minX >= -0.5, Comment(rawValue: body))
                    #expect(ink.maxX <= row.width + 0.5, Comment(rawValue: body))
                    #expect(row.origin.x + row.width <= max(limit, layout.widestUnbreakableWidth) + 0.001, Comment(rawValue: body))
                    #expect(ink.maxY <= row.ascent + 0.5, Comment(rawValue: body))
                    #expect(ink.minY >= -row.descent - 0.5, Comment(rawValue: body))
                    let placed = ink.offsetBy(dx: row.origin.x, dy: row.origin.y)
                    union = union.map { $0.union(placed) } ?? placed
                }
                // Drawing the layout draws every row at its origin.
                let all = try #require(ink(layout))
                let rows = try #require(union)
                for (whole, part) in [(all.minX, rows.minX), (all.maxX, rows.maxX), (all.minY, rows.minY), (all.maxY, rows.maxY)] {
                    #expect(abs(whole - part) <= 1, Comment(rawValue: body))
                }
            }
        }
    }

    @Test("testRowsAreStackedLikeLinesOfText") @MainActor func testRowsAreStackedLikeLinesOfText() throws {
        let body = "<mi>y</mi><mo>=</mo>" + sum(names)
        let layout = try broken(body, width: 100)
        #expect(layout.rows.count > 3)
        let font = MathFont.named(nil), constants = FontConstants.named(nil)
        let distance = (CTFontGetAscent(font.base) + CTFontGetDescent(font.base) + constants.mathLeading) * em
        for (above, below) in zip(layout.rows, layout.rows.dropFirst()) {
            #expect(abs((above.origin.y - below.origin.y) - distance) <= 0.001, "rows of plain symbols keep one baseline distance, whatever their ink")
        }
        // A tall row pushes its neighbors away by its own extent and the leading.
        let tall = try broken("<mi>y</mi><mo>=</mo><mi>alpha</mi><mo>+</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac><mo>+</mo><mi>gamma</mi>",
                              width: 100, display: true)
        #expect(tall.rows.count == 3)
        #expect(tall.rows[1].ascent + tall.rows[1].descent > 2 * em)
        let leading = constants.mathLeading * em
        #expect(abs((tall.rows[0].origin.y - tall.rows[1].origin.y) - (CTFontGetDescent(font.base) * em + leading + tall.rows[1].ascent)) <= 0.001)
        #expect(abs((tall.rows[1].origin.y - tall.rows[2].origin.y) - (tall.rows[1].descent + leading + CTFontGetAscent(font.base) * em)) <= 0.001)
        // `lineleading` scales the leading, or replaces it.
        func gap(_ leading: String) throws -> CGFloat {
            let layout = try broken("<mstyle lineleading=\"\(leading)\">\(body)</mstyle>", width: 100)
            return layout.rows[0].origin.y - layout.rows[1].origin.y
        }
        #expect(try abs(gap("100%") - distance) <= 0.001)
        #expect(try abs(gap("300%") - (distance + 2 * leading)) <= 0.001)
        #expect(try abs(gap("0") - (distance - leading)) <= 0.001)
        #expect(try abs(gap("1em") - (distance - leading + em)) <= 0.001)
        // It is read from the operator the line breaks at.
        let own = try broken("<mi>alpha</mi><mo linebreak=\"newline\" lineleading=\"2em\">=</mo><mi>beta</mi><mo linebreak=\"newline\">+</mo><mi>gamma</mi>")
        #expect(abs((own.rows[0].origin.y - own.rows[1].origin.y) - (distance - leading + 2 * em)) <= 0.001)
        #expect(abs((own.rows[1].origin.y - own.rows[2].origin.y) - distance) <= 0.001)
    }

    // MARK: Where lines break

    @Test("testBreaksAtRelationsBeforeSumsBeforeProducts") @MainActor func testBreaksAtRelationsBeforeSumsBeforeProducts() throws {
        // One break to make: at the relation, not at the "+" that would fill the row more.
        let equation = mi("alpha") + blue("+") + mi("beta") + red("=") + mi("gamma") + blue("+") + mi("delta")
        var layout = try broken(equation, width: try width(equation) - 1)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red), "the line breaks before the relation")
        #expect(rows(layout, drawing: .blue) == [0, 1])
        // A sum breaks at its "+", not inside a product.
        let terms = mi("alpha") + red("×") + mi("beta") + blue("+") + mi("gamma") + red("×") + mi("delta")
        layout = try broken(terms, width: try width(terms) - 1)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .blue))
        // So does one whose products are written with invisible times.
        let invisible = mi("alpha") + mo("\u{2062}") + mi("beta") + blue("+") + mi("gamma") + mo("\u{2062}") + mi("delta")
        layout = try broken(invisible, width: try width(invisible) - 1)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .blue))
        // A product breaks at its operators when it must: visible ones, and invisible times.
        layout = try broken(terms, width: try width(mi("alpha") + mo("×") + mi("beta")) - 1)
        #expect(layout.rows.count == 4)
        #expect(starts(layout.rows[1], with: .red))
        #expect(starts(layout.rows[2], with: .blue))
        #expect(starts(layout.rows[3], with: .red))
        layout = try broken(invisible, width: try width(mi("alpha") + mo("\u{2062}") + mi("beta")) - 1)
        #expect(layout.rows.count == 4)
        #expect(try abs(layout.rows[1].width - width(mi("beta"))) <= 0.01, "an invisible times shows nothing where a line breaks")
    }

    @Test("testNestingCostsABreak") @MainActor func testNestingCostsABreak() throws {
        // Flat, the row fills as far as it can: the break is before the last "+" that fits.
        let flat = mi("alpha") + mo("+") + mi("beta") + blue("+") + mi("gamma") + red("+") + mi("delta")
        let limit = try width(flat) - 1
        var layout = try broken(flat, width: limit)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red))
        // With the last two terms in brackets, that "+" is nested and the outer one is chosen.
        for nested in [
            mi("alpha") + mo("+") + mi("beta") + blue("+") + "<mfenced><mrow>" + mi("gamma") + red("+") + mi("delta") + "</mrow></mfenced>",
            mi("alpha") + mo("+") + mi("beta") + blue("+") + "<mrow><mo>(</mo><mrow>" + mi("gamma") + red("+") + mi("delta") + "</mrow><mo>)</mo></mrow>",
            // Brackets written flat in the one row nest what is between them just the same.
            mi("alpha") + mo("+") + mi("beta") + blue("+") + mo("(") + mi("gamma") + red("+") + mi("delta") + mo(")"),
        ] {
            layout = try broken(nested, width: limit)
            #expect(layout.rows.count == 2, Comment(rawValue: nested))
            #expect(starts(layout.rows[1], with: .blue), Comment(rawValue: nested))
            // It still breaks inside the brackets when nothing else will do.
            layout = try broken(nested, width: try width(mo("(") + mi("gamma") + mo("+") + mi("delta") + mo(")")) - 1)
            #expect(rows(layout, drawing: .red).count == 1, Comment(rawValue: nested))
            #expect(starts(layout.rows[rows(layout, drawing: .red)[0]], with: .red), Comment(rawValue: nested))
        }
        // A row that only wraps another, or wraps one operator, is no deeper than what it holds.
        let wrapped = "<mrow><mstyle>" + mi("alpha") + mo("+") + mi("beta") + blue("+") + mi("gamma") + "<mstyle mathcolor=\"red\"><mo>+</mo></mstyle>"
            + mi("delta") + "</mstyle></mrow>"
        layout = try broken(wrapped, width: limit)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red))
    }

    @Test("testABracketPairIsOneLevelHoweverItIsWritten") @MainActor func testABracketPairIsOneLevelHoweverItIsWritten() throws {
        let terms = mi("a") + mo("+") + mi("b")
        // One pair: its fences flat in the row or in a row of their own, around a row or around the terms.
        let writings = [
            "<mfenced><mrow>INNER</mrow></mfenced>", "<mrow><mo>(</mo><mrow>INNER</mrow><mo>)</mo></mrow>",
            "<mrow><mo>(</mo>INNER<mo>)</mo></mrow>", "<mo>(</mo><mrow>INNER</mrow><mo>)</mo>", "<mo>(</mo>INNER<mo>)</mo>",
        ]
        func bracketed(_ writing: String, _ inner: String) -> String { writing.replacingOccurrences(of: "INNER", with: inner) }
        // Every writing breaks alike, at whatever width.
        let lead = mi("x") + mo("+")
        for width: CGFloat in [20, 40, 60, 80, 100] {
            let shapes = try writings.map { writing -> [CGFloat] in
                let one: String = lead + bracketed(writing, terms) + mo("+") + mi("y")
                return try broken(one, width: width).rows.map(\.width)
            }
            for shape in shapes.dropFirst() {
                #expect(shape.count == shapes[0].count, "at \(width)")
                for (row, expected) in zip(shape, shapes[0]) { #expect(abs(row - expected) <= 0.01, "at \(width)") }
            }
        }
        // The break is at the sign outside the pair, though one inside would fill the row more.
        for writing in writings {
            let two: String = lead + bracketed(writing, mi("a") + red("+") + mi("b"))
            let layout = try broken(two, width: try width(two) - 1)
            #expect(layout.rows.count == 2)
            #expect(rows(layout, drawing: .red) == [1], Comment(rawValue: writing))
        }
        // So the sum in a bracket breaks where it would fill its rows, rather than leave the left-hand
        // side alone on the first: three rows of `y = k(a/b + x² + sin θ − (c+d)/e + 12345 × z) + 1`
        // where there were four, the first of them `y`.
        let sum = "<mfrac><mi>a</mi><mi>b</mi></mfrac><mo>+</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mi>sin</mi><mo>\u{2061}</mo><mi>θ</mi>"
            + "<mo>−</mo><mfrac><mrow><mi>c</mi><mo>+</mo><mi>d</mi></mrow><mi>e</mi></mfrac><mo>+</mo><mn>12345</mn><mo>×</mo><mi>z</mi>"
        var rows: [[CGFloat]] = []
        for writing in writings {
            let body: String = mi("y") + mo("=") + mi("k") + bracketed(writing, sum) + mo("+") + "<mn>1</mn>"
            let layout = try MathLayout(node(body), style: MathStyle(fontSize: 18, color: black), maximumWidth: 150)
            #expect(layout.rows.count == 3, Comment(rawValue: writing))
            #expect(layout.rows[0].width > 75, Comment(rawValue: writing))
            for row in layout.rows { #expect(row.origin.x + row.width <= 150.001, Comment(rawValue: writing)) }
            rows.append(layout.rows.map { $0.width })
        }
        for widths in rows.dropFirst() {
            for (width, expected) in zip(widths, rows[0]) { #expect(abs(width - expected) <= 0.01) }
        }
    }

    @Test("testNeverBreaksWhereAnOperatorHoldsItsOperand") @MainActor func testNeverBreaksWhereAnOperatorHoldsItsOperand() throws {
        // On a line of no width every break that is allowed is made, and these are not:
        // before a sign, between a function and its argument, after an opening fence, before a
        // closing fence or a postfix operator.
        let parts = [
            "<mo>−</mo><mi>a</mi>",
            "<mo>+</mo><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi>",
            "<mo>+</mo><mo>(</mo><mi>b</mi>",
            "<mo>−</mo><mi>c</mi><mo>)</mo>",
            "<mo>+</mo><mi>n</mi><mo>!</mo>",
            "<mo>=</mo><mo>−</mo><mn>3</mn>",
            "<mo>×</mo><mo>(</mo><mo>−</mo><mi>d</mi><mo>)</mo>",
        ]
        let layout = try broken(parts.joined(), width: 0)
        #expect(layout.rows.count == parts.count, "one row for each part, and no more")
        // Together the rows hold everything but the space before each operator a line broke at.
        #expect(try abs((layout.rows.reduce(0) { $0 + $1.width } + 4 * medium + product + thick) - width(parts.joined())) <= 0.01)
        #expect(try abs(layout.rows[0].width - width(parts[0])) <= 0.01)
        #expect(abs(layout.widestUnbreakableWidth - layout.rows.map(\.width).max()!) <= 0.001)
        // Separators break after, not before: the comma ends its row.
        let list = mi("f") + mo("\u{2061}") + mo("(") + mi("alpha") + red(",") + mi("beta") + red(",") + mi("gamma") + mo(")")
        let separated = try broken(list, width: 0)
        #expect(separated.rows.count == 3)
        #expect(ends(separated.rows[0], with: .red))
        #expect(ends(separated.rows[1], with: .red))
        #expect(ink(separated.rows[2], .red) == nil)
        // The same from `mfenced`, whose separators are its own.
        let fenced = try broken("<mi>f</mi><mo>\u{2061}</mo><mfenced><mi>alpha</mi><mi>beta</mi><mi>gamma</mi></mfenced>", width: 0)
        assertWidths(fenced, separated.rows.map(\.width))
    }

    @Test("testForcedBreaksApplyAtAnyWidth") @MainActor func testForcedBreaksApplyAtAnyWidth() throws {
        let alpha = try width(mi("alpha")), beta = try width(mi("beta")), gamma = try width(mi("gamma"))
        let equals = try width(mo("=")), plus = try width(mo("+"))
        // Before the operator by default, with no width given at all.
        var layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta") + mo("+") + mi("gamma"))
        #expect(layout.rows.count == 2)
        #expect(abs(layout.rows[0].width - alpha) <= 0.01)
        #expect(abs(layout.rows[1].width - (equals + thick + beta + medium + plus + medium + gamma)) <= 0.01)
        #expect(layout.descent > layout.rows[0].descent + em, "the layout reaches down through its last row")
        // After it with `linebreakstyle="after"`.
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" linebreakstyle=\"after\"") + mi("beta"))
        assertWidths(layout, [alpha + thick + equals, beta])
        // At an `mspace`, and MathML 2's `indentingnewline` means the same.
        for value in ["newline", "indentingnewline"] {
            layout = try broken(mi("alpha") + "<mspace linebreak=\"\(value)\"/>" + mi("beta") + mo("+") + mi("gamma"))
            #expect(layout.rows.count == 2, Comment(rawValue: value))
            #expect(abs(layout.rows[0].width - alpha) <= 0.01)
            #expect(abs(layout.rows[1].width - (beta + medium + plus + medium + gamma)) <= 0.01)
        }
        // An `mspace` with a size is a space, whatever its `linebreak` (MathML 3, 3.2.7.2).
        layout = try broken(mi("alpha") + "<mspace width=\"1em\" linebreak=\"newline\"/>" + mi("beta"))
        #expect(layout.rows.count == 1)
        #expect(abs(layout.width - (alpha + em + beta)) <= 0.01)
        // Even where no automatic break would go: before a sign, inside a nested row.
        layout = try broken("<mrow><mo>(</mo><mrow>" + mo("−", "linebreak=\"newline\"") + mi("alpha") + mo("+") + mi("beta")
            + "</mrow><mo>)</mo></mrow>")
        #expect(layout.rows.count == 2)
        // A break that would leave an empty row is none: before the first unit, after the last.
        layout = try broken("<mspace linebreak=\"newline\"/>" + mi("alpha") + mo("=") + mi("beta")
            + mo("!", "linebreak=\"newline\" linebreakstyle=\"after\""))
        #expect(layout.rows.count == 1)
        // Forced and automatic breaks together: every forced one, and what the width asks between them.
        let long = mi("y") + mo("=") + sum(Array(names.prefix(4))) + red("=", "linebreak=\"newline\"") + sum(Array(names.suffix(4)))
        layout = try broken(long, width: try width(sum(Array(names.prefix(3)))))
        #expect(layout.rows.count > 3)
        let forced = rows(layout, drawing: .red)
        #expect(forced.count == 1)
        #expect(starts(layout.rows[forced[0]], with: .red))
        for row in layout.rows { #expect(try row.origin.x + row.width <= width(sum(Array(names.prefix(3)))) + 0.001) }
        // `mstyle` sets the default its operators inherit.
        layout = try broken("<mstyle linebreak=\"newline\">" + mi("alpha") + mo("=") + mi("beta") + mo("+") + mi("gamma") + "</mstyle>")
        #expect(layout.rows.count == 3)
    }

    @Test("testNoBreakAndBreakHints") @MainActor func testNoBreakAndBreakHints() throws {
        let terms = Array(names.prefix(4))
        let limit = try width(sum(terms)) - 1
        // Without a hint: before the last "+".
        var layout = try broken(sum(Array(terms.prefix(3))) + red("+") + mi(terms[3]), width: limit)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red))
        // `nobreak` there moves the break to the "+" before.
        layout = try broken(sum(Array(terms.prefix(2))) + blue("+") + mi(terms[2]) + red("+", "linebreak=\"nobreak\"") + mi(terms[3]),
                            width: limit)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .blue))
        #expect(rows(layout, drawing: .red) == [1])
        // So does `badbreak`, while a better place fits.
        layout = try broken(sum(Array(terms.prefix(2))) + blue("+") + mi(terms[2]) + red("+", "linebreak=\"badbreak\"") + mi(terms[3]),
                            width: limit)
        #expect(starts(layout.rows[1], with: .blue))
        // `goodbreak` draws the break to an operator it would otherwise pass.
        layout = try broken(sum(Array(terms.prefix(2))) + blue("+", "linebreak=\"goodbreak\"") + mi(terms[2]) + red("+") + mi(terms[3]),
                            width: limit)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .blue))
        // It makes a break possible where there is none by default, here at a division slash.
        let slash = mi("alpha") + mo("/") + mi("beta")
        #expect(try broken(slash, width: 0).rows.count == 1)
        #expect(try broken(mi("alpha") + mo("/", "linebreak=\"goodbreak\"") + mi("beta"), width: 0).rows.count == 2)
        // With every break forbidden the row cannot break: it overflows, and says by how much.
        let rigid = "<mstyle linebreak=\"nobreak\">" + sum(terms) + "</mstyle>"
        layout = try broken(rigid, width: 50)
        #expect(layout.rows.count == 1)
        #expect(try abs(layout.widestUnbreakableWidth - width(sum(terms))) <= 0.01)
        #expect(layout.widestUnbreakableWidth > 50)
        // `nobreak` on one operator does not hold back the break of the next (MathML 3, 3.2.5.2.2).
        layout = try broken(mi("alpha") + mo("+", "linebreak=\"nobreak\"") + mi("beta") + red("+") + mi("gamma"), width: 0)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red))
    }

    @Test("testLinebreakStyles") @MainActor func testLinebreakStyles() throws {
        let alpha = try width(mi("alpha")), beta = try width(mi("beta")), plus = try width(mo("+"))
        let body = { (attributes: String) in self.mi("alpha") + self.red("+", "linebreak=\"newline\" " + attributes) + self.mi("beta") }
        // Before: the operator starts the new row, with its space after it and none before.
        var layout = try broken(body(""))
        assertWidths(layout, [alpha, plus + medium + beta])
        #expect(starts(layout.rows[1], with: .red))
        // After: it ends the row it was on.
        layout = try broken(body("linebreakstyle=\"after\""))
        assertWidths(layout, [alpha + medium + plus, beta])
        #expect(ends(layout.rows[0], with: .red))
        // Duplicate: both.
        layout = try broken(body("linebreakstyle=\"duplicate\""))
        assertWidths(layout, [alpha + medium + plus, plus + medium + beta])
        #expect(ends(layout.rows[0], with: .red))
        #expect(starts(layout.rows[1], with: .red))
        // `infixlinebreakstyle` on an `mstyle` is the default of the operators in it, which may still choose.
        layout = try broken("<mstyle infixlinebreakstyle=\"after\">" + body("") + "</mstyle>")
        #expect(ends(layout.rows[0], with: .red))
        layout = try broken("<mstyle infixlinebreakstyle=\"after\">" + body("linebreakstyle=\"before\"") + "</mstyle>")
        #expect(starts(layout.rows[1], with: .red))
        layout = try broken("<mstyle linebreakstyle=\"before\" infixlinebreakstyle=\"duplicate\">" + body("linebreakstyle=\"infixlinebreakstyle\"")
            + "</mstyle>")
        #expect(rows(layout, drawing: .red) == [0, 1])
        // Automatic breaks follow the style too, and every row still fits.
        let long = "<mstyle infixlinebreakstyle=\"duplicate\">" + sum(names, red("+")) + "</mstyle>"
        layout = try broken(long, width: 150)
        #expect(layout.rows.count > 2)
        for (index, row) in layout.rows.enumerated() {
            #expect(row.origin.x + row.width <= 150.001)
            if index > 0 { #expect(starts(row, with: .red)) }
            if index < layout.rows.count - 1 { #expect(ends(row, with: .red)) }
        }
    }

    @Test("testInvisibleTimesShowsItsCharacterWhereALineBreaks") @MainActor func testInvisibleTimesShowsItsCharacterWhereALineBreaks() throws {
        let alpha = try width(mi("alpha")), beta = try width(mi("beta")), times = try width(mo("×"))
        let formula = { (attributes: String) in self.mi("alpha") + self.mo("\u{2062}", attributes) + self.mi("beta") }
        // Unbroken, the character is not shown.
        #expect(try abs(broken("<mstyle linebreakmultchar=\"×\">" + formula("") + "</mstyle>").width - (alpha + beta)) <= 0.01)
        // Broken without one, nothing is.
        var layout = try broken(formula("linebreak=\"newline\""))
        assertWidths(layout, [alpha, beta])
        // With one, it starts the new row, spaced as the operator it is.
        layout = try broken("<mstyle linebreakmultchar=\"×\" mathcolor=\"red\">" + formula("linebreak=\"newline\"") + "</mstyle>")
        #expect(layout.rows.count == 2)
        #expect(abs(layout.rows[0].width - alpha) <= 0.01)
        #expect(abs(layout.rows[1].width - (times + product + beta)) <= 0.01)
        #expect(ink(layout.rows[1], .red) != nil)
        // On the operator itself, and after or on both sides by `linebreakstyle`.
        layout = try broken(formula("linebreak=\"newline\" linebreakmultchar=\"×\" linebreakstyle=\"after\""))
        #expect(abs(layout.rows[0].width - (alpha + product + times)) <= 0.01)
        #expect(abs(layout.rows[1].width - beta) <= 0.01)
        layout = try broken(formula("linebreak=\"newline\" linebreakmultchar=\"×\" linebreakstyle=\"duplicate\""))
        #expect(abs(layout.rows[0].width - (alpha + product + times)) <= 0.01)
        #expect(abs(layout.rows[1].width - (times + product + beta)) <= 0.01)
        // Automatic breaks count what they add: rows with the character still fit.
        let long = "<mstyle linebreakmultchar=\"·\">" + names.map(mi).joined(separator: mo("\u{2062}")) + "</mstyle>"
        layout = try broken(long, width: 100)
        #expect(layout.rows.count > 2)
        for row in layout.rows { #expect(row.origin.x + row.width <= 100.001) }
        let plain = try broken(names.map(mi).joined(separator: mo("\u{2062}")), width: 100)
        #expect(layout.rows.reduce(0) { $0 + $1.width } > plain.rows.reduce(0) { $0 + $1.width } + 10)
        // Other operators are untouched by it.
        layout = try broken("<mstyle linebreakmultchar=\"×\">" + mi("alpha") + mo("+", "linebreak=\"newline\"") + mi("beta") + "</mstyle>")
        #expect(try abs(layout.rows[1].width - (width(mo("+")) + medium + beta)) <= 0.01)
    }

    @Test("testOperatorsThatShareABreakEachShowWhatTheyShowThere") @MainActor func testOperatorsThatShareABreakEachShowWhatTheyShowThere() throws {
        let alpha = try width(mi("alpha")), beta = try width(mi("beta")), times = try width(mo("×")), dot = try width(mo("⋅"))
        #expect(abs(times - dot) > 1)
        // An operator that breaks after it and the next that breaks before it are one place to break.
        // Here each is an invisible times with a character of its own: one ends the row, the other
        // starts the next, whichever of the two the break is counted as.
        for (first, second) in [("", ""), ("linebreak=\"newline\"", ""), ("", "linebreak=\"newline\""), ("linebreak=\"badbreak\"", "")] {
            let layout = try broken(mi("alpha") + mo("\u{2062}", "linebreakstyle=\"after\" linebreakmultchar=\"×\" \(first)")
                + mo("\u{2062}", "linebreakmultchar=\"⋅\" \(second)") + mi("beta"), width: 0)
            assertWidths(layout, [alpha + product + times, dot + product + beta], "\(first) \(second)")
        }
        // A comma breaks after it and is the better place than the times that follows, which shows its
        // character all the same.
        var layout = try broken(mi("alpha") + mo(",") + mo("\u{2062}", "linebreakmultchar=\"×\"") + mi("beta"), width: 0)
        assertWidths(layout, [alpha + (try width(mo(","))), times + product + beta])
        // So does a times that breaks after it before a relation, the better place again.
        layout = try broken(mi("alpha") + mo("\u{2062}", "linebreakstyle=\"after\" linebreakmultchar=\"×\"") + red("=", "form=\"infix\"")
            + mi("beta"), width: 0)
        assertWidths(layout, [alpha + product + times, (try width(mo("="))) + thick + beta])
        #expect(starts(layout.rows[1], with: .red))
        // A repeated operator starts the new row, and the character of the times it shares the break
        // with comes after it, next to the operand it multiplies.
        let repeated = "linebreak=\"newline\" linebreakstyle=\"duplicate\""
        let plain = try broken(mi("alpha") + mo("=", repeated) + mo("\u{2062}") + mi("beta"))
        layout = try broken(mi("alpha") + red("=", repeated) + mo("\u{2062}", "linebreakmultchar=\"×\"") + mi("beta"))
        assertWidths(layout, [plain.rows[0].width, plain.rows[1].width + times + product])
        #expect(ends(layout.rows[0], with: .red))
        #expect(starts(layout.rows[1], with: .red))
        let black = try #require(ink(layout.rows[1])), equals = try #require(ink(layout.rows[1], .red))
        #expect(black.width > equals.width + times + beta, "the repeated sign, the character and the operand")
        // Automatic breaks count what both add: every row still fits, and holds both characters.
        let pair = mo("\u{2062}", "linebreakstyle=\"after\" linebreakmultchar=\"×\"") + mo("\u{2062}", "linebreakmultchar=\"⋅\"")
        let long = names.map(mi).joined(separator: pair)
        layout = try broken(long, width: 100)
        #expect(layout.rows.count > 2)
        for row in layout.rows { #expect(row.origin.x + row.width <= 100.001) }
        #expect(try abs((layout.rows.reduce(0) { $0 + $1.width }) - (width(long) + CGFloat(layout.rows.count - 1) * (times + dot + 2 * product))) <= 0.01)
    }

    @Test("testBreaksInsideFencesKeepOneBracketSize") @MainActor func testBreaksInsideFencesKeepOneBracketSize() throws {
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>"
        let inner = "<mstyle mathcolor=\"black\">" + tall + mo("+") + mi("beta") + mo("+") + mi("gamma") + mo("+") + mi("delta") + "</mstyle>"
        // The brackets are red, however they are written.
        let bodies = [
            "<mi>f</mi><mo>\u{2061}</mo><mstyle mathcolor=\"red\"><mfenced>\(inner)</mfenced></mstyle>",
            "<mi>f</mi><mo>\u{2061}</mo><mrow>\(red("("))<mrow>\(inner)</mrow>\(red(")"))</mrow>",
            "<mi>f</mi><mo>\u{2061}</mo>\(red("("))\(inner)\(red(")"))",
            "<mstyle displaystyle=\"true\"><semantics><mrow><mi>f</mi><mo>\u{2061}</mo><maction><mstyle mathcolor=\"red\"><mfenced>\(inner)</mfenced></mstyle></maction></mrow></semantics></mstyle>",
        ]
        let plain = try #require(ink(try broken(mo("(") + mi("x") + mo(")"), display: true)))
        for body in bodies {
            let whole = try broken(body, display: true)
            #expect(whole.rows.count == 1, Comment(rawValue: body))
            let unbroken = try #require(ink(whole.rows[0], .red))
            #expect(unbroken.height > plain.height * 2, "stretched to the fraction")
            for share in [0.8, 0.6, 0.4] {
                let layout = try broken(body, width: whole.width * share, display: true)
                #expect(layout.rows.count > 1, Comment(rawValue: body))
                for row in layout.rows { #expect(row.origin.x + row.width <= whole.width * share + 0.001, Comment(rawValue: body)) }
                // The opening bracket is on the first row with the tall fraction, the closing one on
                // the last with plain letters, where a bracket laid out afresh would be small.
                #expect(rows(layout, drawing: .red) == [0, layout.rows.count - 1], Comment(rawValue: body))
                let opening = try #require(ink(layout.rows[0], .red)), closing = try #require(ink(layout.rows.last!, .red))
                #expect(abs(opening.height - unbroken.height) <= 0.5, Comment(rawValue: body))
                #expect(abs(closing.height - opening.height) <= 0.5, Comment(rawValue: body))
                #expect(abs(closing.midY - opening.midY) <= 0.5, "both centered on the one axis")
                #expect(ends(layout.rows.last!, with: .red), Comment(rawValue: body))
            }
        }
    }

    @Test("testBreaksInsideTheBaseOfScripts") @MainActor func testBreaksInsideTheBaseOfScripts() throws {
        let inner = mi("alpha") + mo("+") + mi("beta") + blue("+") + mi("gamma") + mo("+") + mi("delta")
        let base = "<mrow>" + mo("(") + "<mrow>" + inner + "</mrow>" + mo(")") + "</mrow>"
        let scripted = [
            "<msup>\(base)<mn mathcolor=\"red\">2</mn></msup>",
            "<msub>\(base)<mn mathcolor=\"red\">2</mn></msub>",
            "<msubsup>\(base)<mn mathcolor=\"red\">0</mn><mn mathcolor=\"red\">1</mn></msubsup>",
            "<mmultiscripts>\(base)<mn mathcolor=\"red\">0</mn><none/><mprescripts/><none/><mn mathcolor=\"red\">1</mn></mmultiscripts>",
        ]
        for (index, body) in scripted.enumerated() {
            let formula = mi("y") + mo("=") + body + mo("+") + mi("z")
            let whole = try broken(formula)
            #expect(whole.rows.count == 1)
            let unbroken = try #require(ink(whole.rows[0], .red))
            // The base breaks at its operators like any bracketed row, and its scripts stay with it.
            let layout = try broken(formula, width: whole.width * 0.6)
            #expect(layout.rows.count > 1, Comment(rawValue: body))
            for row in layout.rows { #expect(row.origin.x + row.width <= whole.width * 0.6 + 0.001, Comment(rawValue: body)) }
            #expect(rows(layout, drawing: .blue).count == 1, Comment(rawValue: body))
            #expect(starts(layout.rows[rows(layout, drawing: .blue)[0]], with: .blue), "the line broke inside the base")
            // Each script is as high as it was, on the row of the bracket it belongs to.
            let scripts = rows(layout, drawing: .red)
            #expect(scripts.count == (index == 3 ? 2 : 1), Comment(rawValue: body))
            let last = try #require(ink(layout.rows[scripts.last!], .red))
            if index < 3 {
                #expect(abs(last.minY - unbroken.minY) <= 0.5, Comment(rawValue: body))
                #expect(abs(last.maxY - unbroken.maxY) <= 0.5, Comment(rawValue: body))
            }
            // On a line of no width nothing parts a script from its base: one row for each term, no more.
            let narrow = try broken(formula, width: 0)
            #expect(narrow.rows.count == 6, Comment(rawValue: body))
            #expect(rows(narrow, drawing: .red) == (index == 3 ? [1, 4] : [4]), Comment(rawValue: body))
        }
        // A base that is no row, or is an operator, is the unit it was.
        #expect(try broken("<msup><mi>x</mi><mn>2</mn></msup>", width: 0).rows.count == 1)
        #expect(try broken(mi("a") + "<msub><mrow><mo>+</mo></mrow><mn>2</mn></msub>" + mi("b"), width: 0).rows.count == 2)
        // The unbroken layout is what it was.
        #expect(try broken(scripted[0]).width == layout(scripted[0], size: em).width)
    }

    @Test("testAnOperatorThatStartsARowKeepsItsBinarySpacing") @MainActor func testAnOperatorThatStartsARowKeepsItsBinarySpacing() throws {
        let alpha = try width(mi("alpha")), beta = try width(mi("beta")), plus = try width(mo("+")), equals = try width(mo("="))
        let layout = try broken(mi("alpha") + mo("+") + mi("beta") + mo("=") + mi("alpha"), width: 0)
        #expect(layout.rows.count == 3)
        // "+ beta" laid out on its own is a sign and its operand, with no space between them.
        #expect(try abs(width(mo("+") + mi("beta")) - (plus + beta)) <= 0.01)
        // On the row a line break made, the "+" is still the binary operator it was: its space
        // after it, and none before it at the row's edge.
        #expect(abs(layout.rows[1].width - (plus + medium + beta)) <= 0.01)
        #expect(abs(layout.rows[2].width - (equals + thick + alpha)) <= 0.01)
        // The row before ends with its last operand: no space after it.
        #expect(abs(layout.rows[0].width - alpha) <= 0.01)
        let first = try #require(ink(layout.rows[1]))
        #expect(first.minX < 2, "the operator is at the row's left edge")
        // The formula's own edges are where the unbroken row has them.
        let edged = try broken(mo("=") + mi("alpha") + mo("+", "linebreak=\"newline\"") + mi("beta") + mo(","))
        let unbroken = try width(mo("=") + mi("alpha") + mo("+") + mi("beta") + mo(","))
        #expect(abs((edged.rows[0].width + edged.rows[1].width + medium) - unbroken) <= 0.01)
    }

    @Test("testRowsBesideASpaceThatIsTakenBackBreakAsTheyDid") @MainActor func testRowsBesideASpaceThatIsTakenBackBreakAsTheyDid() throws {
        let limit: CGFloat = 150
        let wide = "<mspace width=\"500px\"/>", back = "<mspace width=\"-500px\"/>"
        let plain = try broken(mi("y") + mo("=") + sum(names), width: limit)
        #expect(plain.rows.count == 4)
        // A space and the negative one that takes it back, side by side, are no space at all.
        var layout = try broken(mi("y") + wide + back + mo("=") + sum(names), width: limit)
        assertWidths(layout, plain.rows.map(\.width))
        // With something between them, that is as far to the right as the space is wide, and the
        // stretch that holds it is wider than the line. The rows after it are not: they were, each
        // measured as reaching where that stretch had, so that every term was a row of its own.
        for (body, stretches) in [
            // Ink out there.
            (mi("y") + wide + mi("x") + back + mo("=") + sum(names), 1),
            // A place to break out there: the row before it ends beyond the line.
            (mi("u") + wide + mo("+") + back + mi("y") + mo("=") + sum(names), 2),
        ] {
            layout = try broken(body, width: limit)
            #expect(layout.rows.count == stretches + plain.rows.count, Comment(rawValue: body))
            for row in layout.rows.prefix(stretches) { #expect(row.width > 450, Comment(rawValue: body)) }
            for row in layout.rows.dropFirst(stretches) { #expect(row.origin.x + row.width <= limit + 0.001, Comment(rawValue: body)) }
            // What follows the relation breaks where it does in the plain formula.
            for (row, expected) in zip(layout.rows.suffix(3), plain.rows.suffix(3)) {
                #expect(abs(row.width - expected.width) <= 0.01, Comment(rawValue: body))
            }
            #expect(abs(layout.widestUnbreakableWidth - layout.rows.map(\.width).max()!) <= 0.001, Comment(rawValue: body))
        }
        // The other way about, a negative space first puts ink far to the left, and it was the rows
        // before it that were each measured as starting there.
        layout = try broken(mi("y") + mo("=") + sum(names) + back + mi("z") + wide, width: limit)
        #expect(layout.rows.count == plain.rows.count + 1, "the last term with what is beside it, and the rest in as many rows as it was")
        for row in layout.rows.dropLast() { #expect(row.origin.x + row.width <= limit + 0.001) }
        #expect(layout.rows.last!.width > 450)
        #expect(abs(layout.widestUnbreakableWidth - layout.rows.last!.width) <= 0.001)
        // A repeated operator stands where the operator did: to the right of what follows it when a
        // negative space sets that back, and counted in the row it starts all the same.
        layout = try broken(mi("alpha") + red("−", "linebreak=\"newline\" linebreakstyle=\"duplicate\" rspace=\"-500px\"") + mi("beta"), width: limit)
        #expect(layout.rows.count == 2)
        let repeated = try #require(ink(layout.rows[1], .red, margin: 4)), all = try #require(ink(layout.rows[1], margin: 4))
        #expect(repeated.minX > all.minX + 450)
        #expect(repeated.maxX <= layout.rows[1].width + 0.5)
        #expect(abs(layout.widestUnbreakableWidth - layout.rows[1].width) <= 0.001)
    }
}
