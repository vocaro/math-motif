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

    // MARK: Indentation

    @Test("testDefaultIndentation") @MainActor func testDefaultIndentation() throws {
        let body = mi("y") + mo("=") + sum(names)
        // Display style: rows are flush left and the rows after the first are indented by an em.
        let display = try broken(body, width: 150, display: true)
        #expect(display.rows.count > 2)
        #expect(display.rows.map(\.origin.x) == [0] + [CGFloat](repeating: em, count: display.rows.count - 1))
        for row in display.rows { #expect(row.origin.x + row.width <= 150.001) }
        // An inline formula does not indent: its rows continue the text's lines.
        let inline = try broken(body, width: 150)
        #expect(inline.rows.count > 2)
        #expect(inline.rows.map(\.origin.x) == [CGFloat](repeating: 0, count: inline.rows.count))
        // Forced breaks indent the same way.
        let forced = try broken(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta"), display: true)
        #expect(forced.rows.map(\.origin.x) == [0, em])
        #expect(abs(forced.width - max(forced.rows[0].width, em + forced.rows[1].width)) <= 0.001)
        // The em is the formula's.
        let large = try MathLayout(node(body, display: true), style: MathStyle(fontSize: 30, color: black), maximumWidth: 150)
        #expect(large.rows[1].origin.x == 30)
        // An unbreakable unit too wide for what the indentation leaves gives the indentation up.
        let wide = try width(mo("=") + mi("abcdefghijklmnop"))
        let tight = try broken(mi("y") + mo("=") + mi("abcdefghijklmnop") + mo("+") + mi("z"), width: wide - thick + 5, display: true)
        #expect(tight.rows.count == 3)
        #expect(abs(tight.rows[1].origin.x - 5) <= 0.01)
        #expect(tight.rows[2].origin.x == em)
        #expect(tight.widestUnbreakableWidth <= wide - thick + 5)
    }

    @Test("testIndentAlignAndShift") @MainActor func testIndentAlignAndShift() throws {
        let body = mi("y") + mo("=") + sum(names)
        func styled(_ attributes: String, width: CGFloat = 150, display: Bool = true) throws -> MathLayout {
            try broken("<mstyle \(attributes)>\(body)</mstyle>", width: width, display: display)
        }
        // Explicit alignment always applies, in either style, within the line's width.
        for display in [false, true] {
            var layout = try styled("indentalign=\"left\"", display: display)
            #expect(layout.rows.count > 2)
            for row in layout.rows { #expect(row.origin.x == 0) }
            layout = try styled("indentalign=\"center\"", display: display)
            for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - 75) <= 0.001) }
            layout = try styled("indentalign=\"right\"", display: display)
            for row in layout.rows { #expect(abs((row.origin.x + row.width) - 150) <= 0.001) }
            #expect(abs(layout.width - 150) <= 0.001)
        }
        // `indentshift` moves every row from where its alignment puts it; a share is of the line's width.
        var layout = try styled("indentalign=\"left\" indentshift=\"1.5em\"")
        for row in layout.rows { #expect(abs(row.origin.x - (1.5 * em)) <= 0.001) }
        layout = try styled("indentshift=\"10%\"")
        for row in layout.rows { #expect(abs(row.origin.x - 15) <= 0.001) }
        layout = try styled("indentalign=\"right\" indentshift=\"-12px\"")
        for row in layout.rows { #expect(abs((row.origin.x + row.width) - 138) <= 0.001) }
        layout = try styled("indentalign=\"center\" indentshift=\"10px\"")
        for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - 85) <= 0.001) }
        for row in layout.rows { #expect(row.origin.x + row.width <= 150.001) }
        // The first and last rows have their own.
        layout = try styled("indentalign=\"left\" indentshift=\"2em\" indentshiftfirst=\"0\" indentalignlast=\"right\" indentshiftlast=\"0\"")
        #expect(layout.rows.count > 3)
        #expect(layout.rows[0].origin.x == 0)
        for row in layout.rows.dropFirst().dropLast() { #expect(abs(row.origin.x - (2 * em)) <= 0.001) }
        #expect(abs((layout.rows.last!.origin.x + layout.rows.last!.width) - 150) <= 0.001)
        layout = try styled("indentalignfirst=\"center\" indentshiftlast=\"3em\"")
        #expect(abs((layout.rows[0].origin.x + layout.rows[0].width / 2) - 75) <= 0.001)
        #expect(layout.rows[1].origin.x == em, "the rest are `auto`: the default indentation")
        #expect(abs(layout.rows.last!.origin.x - (3 * em)) <= 0.001)
        // With exactly two rows the second is the last (MathML 3, 3.2.5.2.3).
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"1em\" indentshiftlast=\"4em\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [0, 4 * em])
        // The first row's apply to a formula of one row, with or without a width.
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>")
        #expect(layout.rows[0].origin.x == 2 * em)
        #expect(abs(layout.width - (2 * em + layout.rows[0].width)) <= 0.001)
        layout = try broken("<mstyle indentalignfirst=\"right\">" + mi("alpha") + "</mstyle>", width: 200)
        #expect(abs((layout.rows[0].origin.x + layout.rows[0].width) - 200) <= 0.001)
        // The attributes are read at the operator the line breaks at, which may set its own.
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"3em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentalign=\"left\"") + mi("gamma"), display: true)
        #expect(layout.rows.map(\.origin.x) == [0, 3 * em, 0])
        // And on `math` itself.
        var root = try node(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta"))
        root.attributes["indentshift"] = "25px"
        root.attributes["indentshiftfirst"] = "5px"
        let rooted = try MathLayout(root, style: MathStyle(fontSize: em, color: black))
        #expect(rooted.rows.map(\.origin.x) == [5, 25])
        // With no line to align within, centered and right-aligned rows align within the widest row.
        let free = "<mstyle indentalign=\"ALIGN\">" + sum(Array(names.prefix(3))) + mo("=", "linebreak=\"newline\"") + mi("x")
            + mo("+", "linebreak=\"newline\"") + mi("yy") + "</mstyle>"
        layout = try broken(free.replacingOccurrences(of: "ALIGN", with: "center"))
        #expect(layout.rows.count == 3)
        #expect(layout.rows[0].origin.x == 0)
        #expect(abs(layout.width - layout.rows[0].width) <= 0.001)
        for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - (layout.width / 2)) <= 0.001) }
        layout = try broken(free.replacingOccurrences(of: "ALIGN", with: "right"))
        for row in layout.rows { #expect(abs((row.origin.x + row.width) - layout.width) <= 0.001) }
        // Values that do not parse change nothing.
        layout = try styled("indentalign=\"middle\" indentshift=\"wide\" lineleading=\"tall\" linebreak=\"maybe\"")
        let plain = try broken(body, width: 150, display: true)
        #expect(layout.rows.map(\.origin) == plain.rows.map(\.origin))
    }

    @Test("testIndentationIsReadAtTheOperatorALineBreaksAt") @MainActor func testIndentationIsReadAtTheOperatorALineBreaksAt() throws {
        // On an operator the attributes "control linebreaking and indentation of the following line"
        // (MathML 3, 3.1.7.1): the row after the break there, and no row after that.
        var layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"3em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 3 * em, 0])
        // They "apply if a linebreak occurs at that element" (3.2.5.2.3): where none does, they do nothing.
        layout = try broken(mi("alpha") + mo("=", "indentshift=\"3em\" indentshiftfirst=\"2em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 0])
        // Whose `indentshiftfirst` places the first row the specification leaves open. Here it is the
        // operator the first row ends at,
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshiftfirst=\"2em\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em, 0])
        // not one that a later row ends at,
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentshiftfirst=\"2em\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 0, 0])
        // and failing that the row the formula starts in, which is all a formula of one row has.
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>" + mo("=") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em])
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>" + mo("=", "linebreak=\"newline\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em, 0])
    }

    @Test("testIndentTargetAlignsWithAnElementAbove") @MainActor func testIndentTargetAlignsWithAnElementAbove() throws {
        // MathML 3's own example (3.2.5.9): the second "=" under the first, the last "+" under the first.
        let lhs = "<mrow><mi>f</mi><mo>\u{2061}</mo><mo>(</mo><mi>x</mi><mo>)</mo></mrow>"
        let power = "<msup><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mn>4</mn></msup>"
        let first = "<msup><mi>x</mi><mn>4</mn></msup>"
        let body = "<mrow>\(lhs)<mo id='eq1-equals'>=</mo><mrow>\(power)"
            + "<mo linebreak='newline' linebreakstyle='before' indentalign='id' indenttarget='eq1-equals'>=</mo>"
            + "<mrow>\(first)<mo id='eq1-plus'>+</mo><mrow><mn>4</mn><mo>\u{2062}</mo><msup><mi>x</mi><mn>3</mn></msup></mrow>"
            + "<mo>+</mo><mrow><mn>6</mn><mo>\u{2062}</mo><msup><mi>x</mi><mn>2</mn></msup></mrow>"
            + "<mo linebreak='newline' linebreakstyle='before' indentalignlast='id' indenttarget='eq1-plus'>+</mo>"
            + "<mrow><mn>4</mn><mo>\u{2062}</mo><mi>x</mi></mrow><mo>+</mo><mn>1</mn></mrow></mrow></mrow>"
        let equals = try width(lhs) + thick
        for display in [false, true] {
            let layout = try broken(body, display: display)
            #expect(layout.rows.count == 3)
            #expect(layout.rows[0].origin.x == 0)
            #expect(abs(layout.rows[1].origin.x - equals) <= 0.01, "the row starts where the first \"=\" does")
            let plus = equals + (try width(mo("="))) + thick + (try width(first)) + medium
            #expect(abs(layout.rows[2].origin.x - plus) <= 0.01, "on the second row, the first \"+\" is that far in")
            #expect(abs(layout.width - max(layout.rows[1].origin.x + layout.rows[1].width, layout.rows[0].width)) <= 0.001)
        }
        // The target may be any element of the row above: an operand, a nested row.
        var layout = try broken(mi("alpha") + mo("=") + "<mrow id=\"rhs\">" + mi("beta") + mo("+") + mi("gamma") + "</mrow>"
            + mo("+", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"rhs\"") + mi("delta"), display: true)
        #expect(try abs(layout.rows[1].origin.x - (width(mi("alpha")) + 2 * thick + (try width(mo("="))))) <= 0.01)
        // `indentshift` is from there.
        layout = try broken(mi("alpha") + mo("=", "id=\"eq\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"eq\" indentshift=\"1em\"") + mi("delta"))
        #expect(try abs(layout.rows[1].origin.x - (width(mi("alpha")) + thick + em)) <= 0.01)
        // It follows automatic breaks too, row after row, and the rows still fit.
        let long = "<mstyle indentalign=\"id\" indenttarget=\"rhs\">" + mi("y") + mo("=") + "<mrow id=\"rhs\">" + sum(names) + "</mrow></mstyle>"
        layout = try broken(long, width: 160, display: true)
        #expect(layout.rows.count > 3)
        let rhs = try width(mi("y")) + 2 * thick + (try width(mo("=")))
        for row in layout.rows.dropFirst() { #expect(abs(row.origin.x - rhs) <= 0.01) }
        for row in layout.rows { #expect(row.origin.x + row.width <= 160.001) }
        // An element that is not on a row above (unknown, on the same row, or later) makes it `auto`.
        for target in ["nowhere", "same", "later"] {
            layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"\(target)\"")
                + "<mi id=\"same\">beta</mi>" + mo("+", "linebreak=\"newline\"") + "<mi id=\"later\">gamma</mi>", display: true)
            #expect(layout.rows[1].origin.x == em, Comment(rawValue: target))
        }
    }

    @Test("testIndentTargetPreservesNestedWrapperOrigins") @MainActor func testIndentTargetPreservesNestedWrapperOrigins() throws {
        // 3.2.5.2.3 references the element's left side, not its first child's left side.
        // A leading operator with explicit space distinguishes the two positions.
        for wrapper in ["mrow", "mstyle"] {
            let body = mi("alpha") + "<\(wrapper) id='group'><mrow>"
                + mo("=", "lspace='2em'") + mi("beta") + "</mrow></\(wrapper)>"
                + mo("=", "linebreak='newline' indentalign='id' indenttarget='group'") + mi("x")
            let result = try broken(body)
            #expect(result.rows.count == 2)
            #expect(try abs(result.rows[1].origin.x - width(mi("alpha"))) <= 0.01, Comment(rawValue: wrapper))
        }
    }

    @Test("testIndentTargetUsesWrapperFirstFragmentAfterDiscardingLeadingSpace") @MainActor func testIndentTargetUsesWrapperFirstFragmentAfterDiscardingLeadingSpace() throws {
        let body = mi("alpha") + "<mstyle><mrow id='group'>"
            + mo("=", "linebreak='newline' indentshift='3em' lspace='2em'") + mi("beta") + "</mrow></mstyle>"
            + mo("=", "linebreak='newline' indentalign='id' indenttarget='group'") + mi("x")
        let result = try broken(body, width: 400)
        #expect(result.rows.count == 3)
        #expect(abs(result.rows[1].origin.x - (3 * em)) <= 0.01)
        #expect(abs(result.rows[2].origin.x - result.rows[1].origin.x) <= 0.01)
    }

    @Test("testIndentTargetUsesFinallyAlignedNestedCoordinates") @MainActor func testIndentTargetUsesFinallyAlignedNestedCoordinates() throws {
        for alignment in ["center", "right"] {
            for limit in [CGFloat.infinity, 400] {
                // Leave room after a right-aligned target; a renderer may drop indentation
                // when the continuation cannot fit there (3.2.5.2.3).
                let aboveTail = limit.isFinite ? "alphabetagamma" : "y"
                let belowTail = limit.isFinite ? "x" : "alphabetagamma"
                let body = "<mstyle indentalignfirst='\(alignment)' indentshiftfirst='1em'><mrow>"
                    + mi("x") + "<mstyle><mrow>" + red("=", "id='nested'") + mi(aboveTail)
                    + "</mrow></mstyle>"
                    + blue("=", "linebreak='newline' indentalign='left' indentalignlast='id' indenttarget='nested' indentshiftlast='1em'")
                    + mi(belowTail) + "</mrow></mstyle>"
                let result = try broken(body, width: limit)
                #expect(result.rows.count == 2)
                let above = try #require(ink(result.rows[0], .red))
                let below = try #require(ink(result.rows[1], .blue))
                #expect(abs((result.rows[1].origin.x + below.minX) - (result.rows[0].origin.x + above.minX + em)) <= 0.6, "\(alignment), \(limit)")
                if alignment == "right", !limit.isFinite {
                    // A longer ID continuation extends the chosen frame. Recentring against
                    // its new right edge would move the anchor again without a finite solution.
                    #expect(result.width > result.rows[0].origin.x + result.rows[0].width)
                }
            }
        }
    }

    @Test("testIndentTargetInsideOpaqueStyleAndPhantomRows") @MainActor func testIndentTargetInsideOpaqueStyleAndPhantomRows() throws {
        for wrapper in ["mstyle mathbackground='white'", "mphantom"] {
            let closing = wrapper.hasPrefix("mstyle") ? "mstyle" : "mphantom"
            let body = mi("alpha") + "<\(wrapper)><mrow>" + mi("beta") + mo("=", "id='hidden'")
                + mi("gamma") + "</mrow></\(closing)>"
                + mo("=", "linebreak='newline' indentalign='id' indenttarget='hidden'") + mi("x")
            let result = try broken(body)
            #expect(result.rows.count == 2)
            #expect(try abs(result.rows[1].origin.x - (width(mi("alpha")) + (try width(mi("beta"))) + thick)) <= 0.01, Comment(rawValue: wrapper))
        }
    }

    @Test("testNestedIndentTargetFollowsResizedFenceCoordinates") @MainActor func testNestedIndentTargetFollowsResizedFenceCoordinates() throws {
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>"
        let body = mo("(") + mi("x") + mo(")") + "<mstyle><mrow>"
            + red("=", "id='after-fence'") + mi("y") + "</mrow></mstyle>"
            + blue("=", "linebreak='newline' indentalign='id' indenttarget='after-fence'") + tall
        let result = try broken(body, width: 400)
        #expect(result.rows.count == 2)
        let above = try #require(ink(result.rows[0], .red))
        let below = try #require(ink(result.rows[1], .blue))
        #expect(abs((result.rows[0].origin.x + above.minX) - (result.rows[1].origin.x + below.minX)) <= 0.6)
    }

    @Test("testOpaqueIndentTargetsPreserveNegativeChildOffsets") @MainActor func testOpaqueIndentTargetsPreserveNegativeChildOffsets() throws {
        let opening = mi("alpha") + mo("=", "linebreak='newline' linebreakstyle='after' indentshift='3em'")
        let target = "<mrow><mspace width='-1em'/>" + red("=", "id='negative'") + mi("x") + "</mrow>"
        let continuation = blue("=", "linebreak='newline' indentalign='id' indenttarget='negative'") + mi("y")
        let visible = try broken(opening + "<mstyle mathbackground='white'>" + target + "</mstyle>" + continuation,
                                 width: 400)
        #expect(visible.rows.count == 3)
        let above = try #require(ink(visible.rows[1], .red))
        let below = try #require(ink(visible.rows[2], .blue))
        #expect(abs((visible.rows[1].origin.x + above.minX) - (visible.rows[2].origin.x + below.minX)) <= 0.6)
        let hidden = try broken(opening + "<mphantom>" + target + "</mphantom>" + continuation, width: 400)
        #expect(hidden.rows.count == 3)
        let transparent = try broken(opening + target + continuation, width: 400)
        #expect(abs(hidden.rows[2].origin.x - transparent.rows[2].origin.x) <= 0.01)
    }

    @Test("testUnavailableAndAmbiguousIndentTargetsRevertToAuto") @MainActor func testUnavailableAndAmbiguousIndentTargetsRevertToAuto() throws {
        let continuation = mo("=", "linebreak='newline' indentalign='id' indenttarget='target'") + mi("x")
        for body in [
            mi("alpha") + mo("=", "id='target'") + mi("beta") + continuation + "<mi id='target'>z</mi>",
            mi("alpha") + "<mfrac><mi id='target'>x</mi><mi>y</mi></mfrac>" + continuation,
            mi("alpha") + continuation + "<mi id='target'>z</mi>",
            mi("alpha") + continuation,
        ] {
            let result = try broken(body, display: true)
            #expect(result.rows.count == 2)
            #expect(abs(result.rows[1].origin.x - em) <= 0.01)
        }
    }

    @Test("testIndentTargetCanReachMoreThanSearchWindowRowsAbove") @MainActor func testIndentTargetCanReachMoreThanSearchWindowRowsAbove() throws {
        let first = mi("alpha") + "<mrow><mstyle>" + mo("=", "id='early'") + mi("beta") + "</mstyle></mrow>"
        let middle = (0..<100).map { index in
            mo("+", "linebreak='newline'") + "<mi id='unrelated\(index)'>x</mi>"
        }.joined()
        let last = mo("=", "linebreak='newline' indentalignlast='id' indenttarget='early'") + mi("x")
        let result = try broken(first + middle + last, width: 400)
        #expect(result.rows.count == 102)
        #expect(try abs(#require(result.rows.last).origin.x - (width(mi("alpha")) + thick)) <= 0.01)
    }

    @Test("testAutomaticIndentTargetsInsideNestedStyles") @MainActor func testAutomaticIndentTargetsInsideNestedStyles() throws {
        let prefix = mi("y") + "<mstyle><mrow>" + mo("=", "id='relation'") + mi("z") + "</mrow></mstyle>"
        let body = "<mstyle indentalign='id' indenttarget='relation'>" + prefix + mo("+") + sum(names) + "</mstyle>"
        let result = try broken(body, width: 160)
        #expect(result.rows.count > 3)
        for row in result.rows.dropFirst() {
            #expect(try abs(row.origin.x - (width(mi("y")) + thick)) <= 0.01)
            #expect(row.origin.x + row.width <= 160.001)
        }
    }

    // MARK: Text and tables

    @Test("testLongTextWrapsAtItsSpaces") @MainActor func testLongTextWrapsAtItsSpaces() throws {
        let sentence = "the future value of the account after ten years of compound interest"
        let body = "<mtext>\(sentence)</mtext>"
        let whole = try width(body)
        let space = try width("<mtext>a b</mtext>") - (try width("<mtext>a</mtext>")) - (try width("<mtext>b</mtext>"))
        #expect(space > 2)
        for limit in [whole * 0.7, 200, 120] {
            let layout = try broken(body, width: limit)
            #expect(layout.rows.count > 1)
            for row in layout.rows { #expect(row.origin.x + row.width <= limit + 0.001) }
            // The rows hold all of the text but the space each break replaced.
            // (and a hair where a row's last letter leans past its advance).
            #expect(abs((layout.rows.reduce(0) { $0 + $1.width } + CGFloat(layout.rows.count - 1) * space) - whole) <= 1.5)
        }
        // Each row is the words it holds, measured as text.
        let two = try broken("<mtext>alpha beta gamma delta</mtext>", width: try width("<mtext>alpha beta gamma</mtext>") + 1)
        assertWidths(two, [try width("<mtext>alpha beta gamma</mtext>"), try width("<mtext>delta</mtext>")])
        // A word wider than the line overflows alone, and is what cannot break.
        let narrow = try broken(body, width: 30)
        #expect(narrow.rows.count == sentence.split(separator: " ").count)
        #expect(try abs(narrow.widestUnbreakableWidth - width("<mtext>compound</mtext>")) <= 0.6)
        #expect(try abs(broken(body).widestUnbreakableWidth - narrow.widestUnbreakableWidth) <= 0.001, "whatever the width")
        // Text among operators: the relation is the better place, the text's spaces the next.
        let mixed = "<mtext>the future value</mtext>" + red("=") + "<mtext>the principal and its growth</mtext>"
        var layout = try broken(mixed, width: try width(mixed) - 1)
        #expect(layout.rows.count == 2)
        #expect(starts(layout.rows[1], with: .red), "an operator that is first after an mtext is still the relation it is")
        layout = try broken(mixed, width: try width("<mtext>the future</mtext>") + 1)
        #expect(layout.rows.count > 4)
        for row in layout.rows { #expect(try row.origin.x + row.width <= width("<mtext>the future</mtext>") + 1.001) }
        // A no-break space keeps its words together, and so does `linebreak="nobreak"` above the text.
        #expect(try broken("<mtext>alpha\u{A0}beta gamma</mtext>", width: 0).rows.count == 2)
        #expect(try broken("<mstyle linebreak=\"nobreak\"><mtext>alpha beta gamma</mtext></mstyle>", width: 0).rows.count == 1)
        // RTL breaks consume logical words in order; each selected line resolves its visual order.
        #expect(try broken("<mtext>שלום עולם טוב</mtext>", width: 0).rows.count == 3)
        // Other tokens do not break at spaces.
        #expect(try broken("<mi>alpha beta</mi><mn>1 000 000</mn><ms>a b</ms>", width: 0).rows.count == 1)
    }

    @Test("testTableCellsWrap") @MainActor func testTableCellsWrap() throws {
        let cases = "<mtable columnalign=\"left left\"><mtr><mtd><msup><mi>x</mi><mn>2</mn></msup></mtd>"
            + "<mtd><mtext>if x is greater than or equal to zero</mtext></mtd></mtr>"
            + "<mtr><mtd><mrow><mo>−</mo><mi>x</mi></mrow></mtd><mtd><mtext>otherwise, when it is negative</mtext></mtd></mtr></mtable>"
        let natural = try broken(cases, display: true)
        #expect(natural.rows.count == 1)
        for limit in [natural.width - 1, natural.width * 0.75, natural.width * 0.5] {
            let layout = try broken(cases, width: limit, display: true)
            #expect(layout.rows.count == 1, "a table is one unit: it narrows, its cells wrap")
            #expect(layout.width <= limit + 0.001)
            #expect(layout.widestUnbreakableWidth <= limit + 0.001)
            #expect(height(layout) > height(natural) + em * 0.8, "wrapped cells are taller")
            let ink = try #require(ink(layout))
            #expect(ink.maxX <= limit + 0.5)
            #expect(ink.maxX > limit * 0.6, "the columns take the room there is")
        }
        // Narrower than its words allow, it is as narrow as they do, and says so.
        let least = try broken(cases, width: 20, display: true)
        #expect(least.rows.count == 1)
        #expect(least.width > 20)
        #expect(abs(least.widestUnbreakableWidth - least.width) <= 0.001)
        #expect(least.width < natural.width / 2)
        #expect(try abs(broken(cases, width: least.width, display: true).width - least.width) <= 0.01)
        // Beside its brace, the table narrows to leave room for it rather than move to a row of its own.
        let function = "<mi>f</mi><mo>\u{2061}</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mo>=</mo><mrow><mo>{</mo>\(cases)</mrow>"
        let unbroken = try broken(function, display: true)
        for limit in [unbroken.width - 1, unbroken.width * 0.8] {
            let layout = try broken(function, width: limit, display: true)
            #expect(layout.rows.count == 1, "\(limit)")
            #expect(layout.width <= limit + 0.001)
        }
        // When even that is too little, the row breaks before the relation and the table fills the line.
        let narrow = try broken(function, width: least.width + 45, display: true)
        #expect(narrow.rows.count == 2)
        for row in narrow.rows { #expect(row.origin.x + row.width <= least.width + 45.001) }
        // Cells of operators wrap at their operators, each column to its own width.
        let aligned = "<mtable columnalign=\"right left\"><mtr><mtd><mi>y</mi></mtd><mtd>" + mo("=") + sum(names) + "</mtd></mtr>"
            + "<mtr><mtd><mi>z</mi></mtd><mtd><mo>=</mo><mn>1</mn></mtd></mtr></mtable>"
        let wide = try broken(aligned, display: true)
        let wrapped = try broken(aligned, width: wide.width / 2, display: true)
        #expect(wrapped.rows.count == 1)
        #expect(wrapped.width <= wide.width / 2 + 0.001)
        #expect(height(wrapped) > height(wide) + em)
        // A table that fits is untouched, and so is one laid out with no width.
        #expect(try broken(cases, width: natural.width, display: true).width == natural.width)
        #expect(try broken(cases, width: natural.width + 50, display: true).descent == natural.descent)
        // A forced break in a cell stacks it, whatever the width.
        let stacked = try broken("<mtable><mtr><mtd><mi>alpha</mi><mspace linebreak=\"newline\"/><mi>beta</mi></mtd><mtd><mi>x</mi></mtd></mtr></mtable>")
        let flat = try broken("<mtable><mtr><mtd><mi>alpha</mi><mi>beta</mi></mtd><mtd><mi>x</mi></mtd></mtr></mtable>")
        #expect(height(stacked) > height(flat) + em * 0.8)
        #expect(stacked.width < flat.width - 10)
    }

    @Test("testFractionsRadicalsAndEnclosuresWrapTheirContent") @MainActor func testFractionsRadicalsAndEnclosuresWrapTheirContent() throws {
        let long = sum(names)
        for (body, name) in [
            ("<mfrac><mrow>\(long)</mrow><mn>2</mn></mfrac>", "numerator"),
            ("<mfrac><mn>1</mn><mrow>\(long)</mrow></mfrac>", "denominator"),
            ("<msqrt>\(long)</msqrt>", "radicand"),
            ("<mroot><mrow>\(long)</mrow><mn>3</mn></mroot>", "root"),
            ("<menclose notation=\"box\">\(long)</menclose>", "enclosure"),
        ] {
            let natural = try broken(body, display: true)
            for limit in [natural.width - 1, natural.width / 2] {
                let layout = try broken(body, width: limit, display: true)
                #expect(layout.rows.count == 1, Comment(rawValue: name))
                #expect(layout.width <= limit + 0.001, Comment(rawValue: name))
                #expect(height(layout) > height(natural) + em * 0.8, Comment(rawValue: name))
                let ink = try #require(ink(layout))
                #expect(ink.maxX <= layout.width + 0.5, Comment(rawValue: name))
                #expect(ink.maxY <= layout.ascent + 0.5, Comment(rawValue: name))
                #expect(ink.minY >= -layout.descent - 0.5, Comment(rawValue: name))
            }
            #expect(try broken(body, width: natural.width, display: true).descent == natural.descent, Comment(rawValue: name))
        }
        // Beside other terms the fraction narrows as far as its row needs.
        let body = "<mi>y</mi><mo>=</mo><mfrac><mrow>\(long)</mrow><mn>2</mn></mfrac><mo>+</mo><mn>1</mn>"
        let layout = try broken(body, width: 200, display: true)
        for row in layout.rows { #expect(row.origin.x + row.width <= 200.001) }
        #expect(layout.widestUnbreakableWidth <= 200.001)
        // Where the row can break instead, it does: the fraction is whole on the row after the relation.
        let fraction = "<mfrac><mrow>\(sum(Array(names.prefix(4))))</mrow><mn>2</mn></mfrac>"
        let unbroken = try broken(mi("y") + mo("=") + fraction, display: true)
        let equation = try broken(mi("y") + mo("=") + fraction, width: unbroken.width - 5, display: true)
        #expect(equation.rows.count == 2)
        #expect(try abs(equation.rows[1].ascent - broken(fraction, display: true).ascent) <= 0.01)
        // A forced break inside one stacks its lines whatever the width.
        let forced = try broken("<mfrac><mrow><mi>alpha</mi><mo linebreak=\"newline\">+</mo><mi>beta</mi></mrow><mn>2</mn></mfrac>", display: true)
        let whole = try broken("<mfrac><mrow><mi>alpha</mi><mo>+</mo><mi>beta</mi></mrow><mn>2</mn></mfrac>", display: true)
        #expect(forced.rows.count == 1)
        #expect(forced.ascent > whole.ascent + em * 0.8)
        #expect(forced.width < whole.width - 20)
    }

    @Test("testWhatIsNotARowIsOneUnit") @MainActor func testWhatIsNotARowIsOneUnit() throws {
        let inner = sum(Array(names.prefix(4)))
        let natural = try width(inner)
        // Fractions, radicals and tables retain their own internal layout as one host unit.
        for body in [
            "<mfrac><mi>a</mi><mi>b</mi></mfrac>",
            "<msqrt>\(inner)</msqrt>",
            "<mtable><mtr><mtd><mi>a</mi></mtd></mtr></mtable>",
        ] {
            #expect(try broken(body, width: 0).rows.count == 1, Comment(rawValue: body))
        }
        let phantom = try broken("<mphantom>\(inner)</mphantom>", width: 0)
        #expect(phantom.rows.count == 4)
        #expect(phantom.width < natural)
        #expect(ink(phantom) == nil, "and a phantom still draws nothing")
        // The same row bare breaks at every operator.
        #expect(try broken(mi("x") + mo("=") + "<mrow>\(inner)</mrow>" + mo("+") + mi("y"), width: 0).rows.count == 6)
    }

    // MARK: Wrapper semantics

    @Test("testDefaultPaddingMatchesAnInferredRowAcrossBreaks") @MainActor func testDefaultPaddingMatchesAnInferredRowAcrossBreaks() throws {
        let contents = sum(Array(names.prefix(4)))
        for limit in [CGFloat.infinity, 0, 110, 200] {
            let before = mi("f") + mo("=")
            let after = mo("+") + mi("j")
            let expected = try broken(before + "<mrow>\(contents)</mrow>" + after, width: limit)
            let padded = try broken(before + "<mpadded>\(contents)</mpadded>" + after, width: limit)
            assertWidths(padded, expected.rows.map(\.width))
            #expect(padded.rows.map(\.origin) == expected.rows.map(\.origin))
            #expect(ink(padded) == ink(expected))
        }
        let forced = mi("f") + mo("+", "linebreak=\"newline\"") + mi("j")
        let expected = try broken("<mrow>\(forced)</mrow>")
        assertWidths(try broken("<mpadded>\(forced)</mpadded>"), expected.rows.map(\.width))
    }

    @Test("testPhantomKeepsVisibleGeometryWithoutDrawingAnyFragments") @MainActor func testPhantomKeepsVisibleGeometryWithoutDrawingAnyFragments() throws {
        // Include overhangs, a background, duplicates and visible substitutions at forced breaks.
        let cases = [
            sum(["j", "f", "alpha", "beta"]),
            mi("f") + red("+", "linebreak=\"newline\" linebreakstyle=\"duplicate\"") + mi("j"),
            mi("f") + mo("\u{2062}", "linebreak=\"newline\" linebreakmultchar=\"×\"") + mi("j"),
            "<mpadded><mrow mathbackground=\"blue\">" + sum(["a", "b", "c"]) + "</mrow></mpadded>",
            "<mfenced>" + sum(["a", "b", "c", "d"]) + "</mfenced>",
            "<merror>" + sum(["a", "b", "c"]) + "</merror>",
        ]
        for contents in cases {
            for limit in [CGFloat.infinity, 0, 70] {
                let expected = try broken("<mrow>\(contents)</mrow>", width: limit)
                let hidden = try broken("<mphantom>\(contents)</mphantom>", width: limit)
                assertWidths(hidden, expected.rows.map(\.width), contents)
                #expect(hidden.rows.map(\.origin) == expected.rows.map(\.origin), Comment(rawValue: contents))
                #expect(hidden.rows.map(\.ascent) == expected.rows.map(\.ascent), Comment(rawValue: contents))
                #expect(hidden.rows.map(\.descent) == expected.rows.map(\.descent), Comment(rawValue: contents))
                #expect(abs(hidden.widestUnbreakableWidth - expected.widestUnbreakableWidth) <= 0.01)
                for row in hidden.rows { #expect(ink(row) == nil, Comment(rawValue: contents)) }
            }
        }
    }

    @Test("testPhantomTextRetainsOperandSpacing") @MainActor func testPhantomTextRetainsOperandSpacing() throws {
        let text = "<mtext>left right</mtext>"
        for limit in [CGFloat.infinity, 0, 50] {
            let expected = try broken(mi("a") + mo("+") + "<mrow>\(text)</mrow>", width: limit)
            let hidden = try broken(mi("a") + mo("+") + "<mphantom>\(text)</mphantom>", width: limit)
            assertWidths(hidden, expected.rows.map(\.width))
            #expect(hidden.rows.map(\.origin) == expected.rows.map(\.origin))
        }
    }

    @Test("testPhantomDoesNotHideItsVisibleNeighbors") @MainActor func testPhantomDoesNotHideItsVisibleNeighbors() throws {
        let contents = mi("a") + red("+", "linebreak=\"newline\"") + mi("b")
        let hidden = try broken(blue("=") + "<mpadded><mphantom>\(contents)</mphantom></mpadded>" + blue("+"))
        #expect(hidden.rows.count == 2)
        #expect(rows(hidden, drawing: .red) == [])
        #expect(rows(hidden, drawing: .blue) == [0, 1])
        let decorated = try broken(mi("a") + "<mphantom mathbackground=\"blue\"><mo mathcolor=\"red\">+</mo></mphantom>" + mi("b"))
        #expect(try abs(decorated.width - width(mi("a") + mo("+") + mi("b"))) <= 0.01)
        #expect(ink(decorated.rows[0], .blue) != nil)
        #expect(ink(decorated.rows[0], .red) == nil)
    }

    @Test("testNaturalErrorAndBackgroundGeometry") @MainActor func testNaturalErrorAndBackgroundGeometry() throws {
        let contents = sum(["a", "b", "c"])
        let plain = try broken("<mrow>\(contents)</mrow>")
        let background = try broken("<mrow mathbackground=\"blue\">\(contents)</mrow>")
        #expect(abs(background.width - plain.width) <= 0.01)
        #expect(abs(background.ascent - plain.ascent) <= 0.01)
        #expect(abs(background.descent - plain.descent) <= 0.01)
        let error = try broken("<merror>\(contents)</merror>")
        // The room beside the content, and the frame's line, which is as thick as STIX Two Math's overbar rule.
        let pad = em * (0.15 + 0.068)
        #expect(abs(error.width - (plain.width + 2 * pad)) <= 0.01)
        #expect(abs(error.ascent - (plain.ascent + pad)) <= 0.01)
        #expect(abs(error.descent - (plain.descent + pad)) <= 0.01)
        #expect(ink(error.rows[0], .red) != nil)
        #expect(ink(background.rows[0], .blue) != nil)
    }

    @Test("testErrorAndBackgroundFragmentOntoHostRows") @MainActor func testErrorAndBackgroundFragmentOntoHostRows() throws {
        let forcedContents = mi("f") + mo("+", "linebreak=\"newline\"") + mi("j")
        for wrapper in ["merror", "mrow mathbackground=\"blue\""] {
            let closing = wrapper == "merror" ? "merror" : "mrow"
            let forced = try broken("<\(wrapper)>\(forcedContents)</\(closing)>")
            #expect(forced.rows.count == 2)
            for row in forced.rows {
                #expect(ink(row, wrapper == "merror" ? .red : .blue) != nil)
                let bounds = try #require(ink(row))
                #expect(bounds.minX >= -0.5)
                #expect(bounds.maxX <= row.width + 0.5)
                #expect(bounds.minY >= -row.descent - 0.5)
                #expect(bounds.maxY <= row.ascent + 0.5)
            }
            // Neighbors remain on the same two host rows, outside the wrapper's drawing.
            let hosted = try broken(mi("before") + "<\(wrapper)>\(forcedContents)</\(closing)>" + mi("after"))
            #expect(hosted.rows.count == 2)
            #expect(hosted.rows[0].width > forced.rows[0].width)
            #expect(hosted.rows[1].width > forced.rows[1].width)
            if wrapper != "merror" {
                let left = try #require(ink(hosted.rows[0], .blue))
                let right = try #require(ink(hosted.rows[1], .blue))
                #expect(left.minX > 10)
                #expect(right.maxX < hosted.rows[1].width - 10)
            }
        }
        let nested = try broken("<mrow mathbackground=\"blue\"><merror><mpadded>\(forcedContents)</mpadded></merror></mrow>")
        #expect(nested.rows.count == 2)
        for row in nested.rows {
            #expect(ink(row, .red) != nil)
            #expect(ink(row, .blue) != nil)
        }
    }

    @Test("testNestedWrapperRetriesStayWithinBudgetAndReproduceReportedWidth") @MainActor func testNestedWrapperRetriesStayWithinBudgetAndReproduceReportedWidth() throws {
        let contents = sum(Array(names.prefix(4)))
        let body = "<mrow mathbackground=\"blue\"><merror><mpadded><mphantom>\(contents)</mphantom></mpadded></merror></mrow>"
        let root = try node(body)
        let style = MathStyle(fontSize: em, color: black)
        let narrow = try MathLayout(root, style: style, maximumWidth: 40)
        let exact = try MathLayout(root, style: style, maximumWidth: narrow.widestUnbreakableWidth)
        for row in exact.rows {
            #expect(row.origin.x + row.width <= narrow.widestUnbreakableWidth + 0.001)
        }
    }

    @Test("testWrapperBudgetsStillRejectExcessiveGeometry") @MainActor func testWrapperBudgetsStillRejectExcessiveGeometry() throws {
        let forced = mo("+", "linebreak=\"newline\"")
        // Absolute lengths are capped at 1000em: three gaps exceed the 50,000-point limit.
        let content = "<mstyle lineleading=\"50000pt\">" + ["a", "b", "c", "d"].map(mi).joined(separator: forced) + "</mstyle>"
        for wrapper in ["mpadded", "mphantom", "merror", "mrow mathbackground=\"blue\""] {
            let closing = wrapper.hasPrefix("mrow") ? "mrow" : wrapper
            #expect(throws: MathLayoutError.limitExceeded(.extent)) { try broken("<\(wrapper)>\(content)</\(closing)>") }
        }
        var deep = "<mi>a</mi>"
        for _ in 0..<MathLimits.depth { deep = "<mphantom><mpadded>\(deep)</mpadded></mphantom>" }
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try broken(deep, width: 40) }
    }

    @Test("testExplicitPaddingResolvesMetricsOnEachFragment") @MainActor func testExplicitPaddingResolvesMetricsOnEachFragment() throws {
        let contents = mi("a") + mo("+", "linebreak=\"newline\"") + mi("b")
        for attribute in ["width=\"+1em\"", "lspace=\"1em\"", "height=\"200%\"", "voffset=\"-0.5em\""] {
            let padded = try broken("<mpadded \(attribute)>\(contents)</mpadded>")
            #expect(padded.rows.count == 2, Comment(rawValue: attribute))
            let expectedFirst = try broken("<mpadded \(attribute)>" + mi("a") + "</mpadded>")
            let expectedSecond = try broken("<mpadded \(attribute)>" + mo("+", "form=\"infix\"") + mi("b") + "</mpadded>")
            #expect(abs(padded.rows[0].width - expectedFirst.width) <= 0.01, Comment(rawValue: attribute))
            #expect(abs(padded.rows[0].ascent - expectedFirst.ascent) <= 0.01, Comment(rawValue: attribute))
            #expect(abs(padded.rows[0].descent - expectedFirst.descent) <= 0.01, Comment(rawValue: attribute))
            #expect(padded.rows[1].width > 0)
            #expect(expectedSecond.width > 0)
        }
    }

    @Test("testPaddedTextFragmentPseudoUnitsAndOffsets") @MainActor func testPaddedTextFragmentPseudoUnitsAndOffsets() throws {
        for direction in ["ltr", "rtl"] {
            let attributes = "width=\"+1em\" lspace=\"50%\" height=\"200%\" voffset=\"0.25em\""
            let body = "<mpadded \(attributes)><mtext>alpha beta</mtext></mpadded>"
            var root = try node(body)
            root.attributes["dir"] = direction
            let result = try MathLayout(root, style: MathStyle(fontSize: em, color: black), maximumWidth: 90)
            #expect(result.rows.count == 2, Comment(rawValue: direction))
            for (index, word) in ["alpha", "beta"].enumerated() {
                let expected = try broken("<mstyle dir=\"\(direction)\"><mpadded \(attributes)><mtext>\(word)</mtext></mpadded></mstyle>")
                #expect(abs(result.rows[index].width - expected.width) <= 0.01, Comment(rawValue: direction))
                #expect(abs(result.rows[index].ascent - expected.ascent) <= 0.01, Comment(rawValue: direction))
                #expect(abs(result.rows[index].descent - expected.descent) <= 0.01, Comment(rawValue: direction))
            }
        }
    }

    @Test("testTextBackgroundFragmentsPreserveSoftWrapWords") @MainActor func testTextBackgroundFragmentsPreserveSoftWrapWords() throws {
        let plain = try broken("<mtext>alpha beta gamma</mtext>", width: 80)
        let decorated = try broken("<mtext mathbackground=\"blue\">alpha beta gamma</mtext>", width: 80)
        assertWidths(decorated, plain.rows.map(\.width))
        for row in decorated.rows { #expect(ink(row, .blue) != nil) }
    }

    @Test("testUnderOverAnnotationsFollowEachBaseFragment") @MainActor func testUnderOverAnnotationsFollowEachBaseFragment() throws {
        let contents = mi("a") + mo("+", "linebreak=\"newline\"") + mi("b")
        for body in [
            "<munder><mrow>\(contents)</mrow><mo mathcolor=\"red\">⏟</mo></munder>",
            "<mover><mrow>\(contents)</mrow><mo mathcolor=\"red\">¯</mo></mover>",
            "<munderover><mrow>\(contents)</mrow><mi mathcolor=\"red\">lower</mi><mi mathcolor=\"blue\">upper</mi></munderover>",
        ] {
            let result = try broken(body)
            #expect(result.rows.count == 2)
            for row in result.rows { #expect(ink(row, .red) != nil) }
            if body.hasPrefix("<munderover>") {
                for row in result.rows { #expect(ink(row, .blue) != nil) }
            }
        }
    }

    // MARK: Inline formulas and hosts

    @Test("testFirstRowMaximumWidth") @MainActor func testFirstRowMaximumWidth() throws {
        let body = mi("y") + mo("=") + sum(names)
        let whole = try width(body)
        // The first row fits what is left of the text line, the rest fit the full width.
        let layout = try broken(body, width: 200, first: 80)
        #expect(layout.rows.count > 2)
        #expect(layout.rows[0].width <= 80.001)
        for row in layout.rows.dropFirst() { #expect(row.width <= 200.001) }
        #expect(layout.rows.dropFirst().map(\.width).max()! > 100, "later rows use the full line")
        #expect(layout.rows.map(\.origin.x) == [CGFloat](repeating: 0, count: layout.rows.count), "inline rows do not indent")
        let even = try broken(body, width: 200)
        #expect(even.rows[0].width > 100)
        // It bounds only the first row, even when the formula would fit one full line.
        let short = try broken(body, width: whole + 10, first: 60)
        #expect(short.rows.count == 2)
        #expect(short.rows[0].width <= 60.001)
        // With room for everything it changes nothing.
        #expect(try broken(body, width: whole + 10, first: whole + 5).rows.count == 1)
        // Too little for even the first unit: that unit overflows the first row, for the host to see.
        let none = try broken(mi("alpha") + mo("+") + mi("beta"), width: 200, first: 5)
        #expect(none.rows.count == 2)
        assertWidths(none, [try width(mi("alpha")), try width(mo("+")) + medium + (try width(mi("beta")))])
        #expect(none.rows[0].width > 5)
        // The rows are fragments a host draws where it likes: each alone draws what the layout draws there.
        for row in layout.rows {
            let alone = try #require(ink(row))
            #expect(alone.width > row.width * 0.8)
        }
    }

    @Test("testAxisHeightAndWidestUnbreakableWidth") @MainActor func testAxisHeightAndWidestUnbreakableWidth() throws {
        let constants = FontConstants.named(nil)
        for size in [10, 17, 24] as [CGFloat] {
            let layout = try MathLayout(node(mi("x")), style: MathStyle(fontSize: size, color: black))
            #expect(layout.axisHeight == constants.axisHeight * size)
        }
        // A fraction's rule is on the axis the layout reports.
        let fraction = try broken("<mfrac><mi>a</mi><mi>b</mi></mfrac>", display: true)
        #expect(abs(((fraction.ascent - fraction.descent) / 2) - fraction.axisHeight) <= 3)
        // The widest unit that cannot break: here the fraction, with the operator it starts a row with.
        let body = mi("y") + mo("=") + mi("alpha") + mo("+") + "<mfrac><mrow>" + sum(Array(names.prefix(3))) + "</mrow><mn>2</mn></mfrac>"
            + mo("+") + mi("beta")
        let unit = try width(mo("+")) + medium + (try width("<mfrac><mrow>" + sum(Array(names.prefix(3))) + "</mrow><mn>2</mn></mfrac>"))
        let free = try broken(body)
        #expect(free.rows.count == 1)
        #expect(abs(free.widestUnbreakableWidth - unit) <= 0.01)
        #expect(free.widestUnbreakableWidth < free.width)
        // At exactly that width no row overflows; any narrower, one does, and the layout says so without throwing.
        let exact = try broken(body, width: unit)
        for row in exact.rows { #expect(row.origin.x + row.width <= unit + 0.001) }
        #expect(abs(exact.widestUnbreakableWidth - unit) <= 0.01)
        let over = try broken(body, width: 30)
        #expect(over.widestUnbreakableWidth > 30)
        #expect(over.rows.count == 4)
        #expect(over.rows.filter { $0.origin.x + $0.width > 30.001 }.count == 3, "every unit wider than the line overflows alone")
        #expect(abs(over.width - over.rows.map(\.width).max()!) <= 0.001)
        for row in over.rows { #expect(row.origin.x == 0, "a row that overflows starts at the edge") }
        // A formula that is one unit is as wide as itself.
        let single = try broken("<mfrac><mi>a</mi><mi>b</mi></mfrac>", width: 1)
        #expect(single.rows.count == 1)
        #expect(single.widestUnbreakableWidth == single.width)
        // Odd widths are widths: nothing, less than nothing, not a number.
        for odd in [0, -50, CGFloat.nan, -CGFloat.infinity] {
            let layout = try broken(body, width: odd, first: odd)
            #expect(layout.rows.count == (odd.isNaN ? 1 : 4), "\(odd)")
        }
    }

    @Test("testBreakingIsDeterministicAndThreadSafe") @MainActor func testBreakingIsDeterministicAndThreadSafe() throws {
        let body = mi("y") + mo("=") + sum(names) + mo("=") + "<mfenced><mrow>" + sum(names) + "</mrow></mfenced>" + mo("×") + "<mtext>some words of text</mtext>"
        let parsed = try node(body, display: true)
        let style = MathStyle(fontSize: 17, color: black)
        let reference = try MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90)
        #expect(reference.rows.count > 4)
        func geometry(_ layout: MathLayout) -> [CGFloat] {
            [layout.width, layout.ascent, layout.descent, layout.widestUnbreakableWidth]
                + layout.rows.flatMap { [$0.origin.x, $0.origin.y, $0.width, $0.ascent, $0.descent] }
        }
        let expected = geometry(reference)
        let results = UnsafeMutableBufferPointer<Bool>.allocate(capacity: 64)
        defer { results.deallocate() }
        results.initialize(repeating: false)
        let sendable = SendableResults(buffer: results)
        DispatchQueue.concurrentPerform(iterations: 64) { index in
            let style = MathStyle(fontSize: 17, color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
            guard let layout = try? MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90) else { return }
            let geometry = [layout.width, layout.ascent, layout.descent, layout.widestUnbreakableWidth]
                + layout.rows.flatMap { [$0.origin.x, $0.origin.y, $0.width, $0.ascent, $0.descent] }
            sendable.buffer[index] = geometry == expected
        }
        #expect(results.allSatisfy { $0 })
        #expect(ink(try MathLayout(parsed, style: style, maximumWidth: 180, firstRowMaximumWidth: 90)) == ink(reference))
    }

    @Test("testUntrustedInputStaysBounded") @MainActor func testUntrustedInputStaysBounded() throws {
        let style = MathStyle(fontSize: 17, color: black)
        // The limits on depth, nodes and text hold with a width as without.
        let deep = String(repeating: "<mrow>", count: 100) + "<mi>x</mi>" + String(repeating: "</mrow>", count: 100)
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try broken(deep, width: 100) }
        let many = MathMLNode(name: "math", children: Array(repeating: MathMLNode(name: "mi", text: "x"), count: 30_000))
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try MathLayout(many, style: style, maximumWidth: 100) }
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try broken("<mtext>\(String(repeating: "a ", count: 30_000))</mtext>", width: 100) }
        // A formula whose rows stack past the size limit is refused; unbroken it is too wide, and refused too.
        let tall = MathMLNode(name: "math", children: (0..<6_000).flatMap { _ in
            [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mo", attributes: ["linebreak": "newline"], text: "+")]
        } + [MathMLNode(name: "mi", text: "x")])
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try MathLayout(tall, style: style) }
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try broken("<mspace width=\"999em\"/><mspace width=\"999em\"/><mspace width=\"999em\"/>", width: 100) }
        // The largest formula allowed breaks in time near linear in its size, however wide the line:
        // the search looks a bounded way back from each row's end.
        let terms = (0..<9_900).flatMap { _ in [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mo", text: "+")] }
        let large = MathMLNode(name: "math", children: terms + [MathMLNode(name: "mi", text: "x")])
        let small = MathStyle(fontSize: 2, color: black)
        let whole = try MathLayout(large, style: small)
        #expect(whole.rows.count == 1)
        let shorter = MathMLNode(name: "math", children: Array(terms.prefix(terms.count / 4)) + [MathMLNode(name: "mi", text: "x")])
        let shorterWhole = try MathLayout(shorter, style: small)
        func exercise(_ root: MathMLNode, width: CGFloat) throws {
            for limit in [width - 1, width / 2, width / 40, 50, 0] {
                let layout = try MathLayout(root, style: small, maximumWidth: limit)
                #expect(layout.rows.count > 1)
                #expect(layout.width <= max(limit, layout.widestUnbreakableWidth) + 0.001)
                if limit == width / 2 { #expect(layout.rows.count == 3) }
            }
        }
        // Four times as many terms should require near-linear work for the same five
        // line-width shapes. Quadratic search grows sixteenfold, beyond this allowance.
        try assertCPUScaling(factor: 12, "bounded row search", baseline: {
            try exercise(shorter, width: shorterWhole.width)
        }, larger: {
            try exercise(large, width: whole.width)
        })
        // Ids and targets everywhere, with different distant targets and a forced break at
        // every operator: lookup stays bounded rather than walking thousands of earlier lines.
        let targeted = MathMLNode(name: "math", attributes: ["indentalign": "id", "indenttarget": "t0"], children: (0..<3_000).flatMap {
            [MathMLNode(name: "mi", attributes: ["id": "t\($0)"], text: "x"),
             MathMLNode(name: "mo", attributes: ["linebreak": "newline", "indenttarget": "t\($0 / 2)"], text: "+")]
        } + [MathMLNode(name: "mi", text: "x")])
        let rows = try MathLayout(targeted, style: MathStyle(fontSize: 1, color: black), maximumWidth: 40)
        #expect(rows.rows.count == 3_001)
    }
}

private struct SendableResults: @unchecked Sendable {
    let buffer: UnsafeMutableBufferPointer<Bool>
}
