import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// `mo` (MathML 3, 3.2.5): the operator dictionary, form, spacing, stretching and large
/// operators.
@Suite(.timeLimit(.minutes(10))) struct OperatorTests {
    /// The operator spacing a row adds, in eighteenths of an em: the row's width less the
    /// widths its children have alone.
    private func spacing(_ children: [MathMLNode], wrap: (([MathMLNode]) -> MathMLNode)? = nil, unit: CGFloat = em) throws -> CGFloat {
        let wrap = wrap ?? { MathMLNode(name: "math", children: $0) }
        let whole = try innerBox(wrap(children)).width
        // A child's own width is its width alone. An operator alone has no space from the dictionary
        // but keeps what its `lspace` and `rspace` say, so it is measured with those at nothing.
        func unspaced(_ node: MathMLNode) -> MathMLNode {
            guard node.name == "mo" else { return node }
            var node = node
            node.attributes["lspace"] = "0"; node.attributes["rspace"] = "0"
            return node
        }
        let parts = try children.reduce(CGFloat(0)) { $0 + (try innerBox(wrap([unspaced($1)])).width) }
        return (whole - parts) * 18 / unit
    }

    private func assertSpacing(_ children: [MathMLNode], _ expected: CGFloat, _ message: String = "",
                               sourceLocation: SourceLocation = #_sourceLocation) throws {
        let label = message.isEmpty ? children.map { $0.text.isEmpty ? $0.name : $0.text }.joined(separator: " ") : message
        let spacing = try spacing(children)
        #expect(abs(spacing - expected) <= 0.05, Comment(rawValue: label), sourceLocation: sourceLocation)
    }

    private let a = mi("a"), b = mi("b"), x = mi("x")

    // MARK: The dictionary

    @Test("testSpacingFollowsEachOperatorsClass") @MainActor func testSpacingFollowsEachOperatorsClass() throws {
        // Eighteenths of an em each side, between two identifiers: thick for relations and
        // arrows, medium for binary operators, thin after punctuation and around large
        // operators and products, none for fences, ordinary symbols and invisible operators. MathML
        // Core's dictionary gives some of them otherwise than TeX.
        let classes: [(String, CGFloat)] = [
            ("=<>≤≥≠≈≡∼≅∝∈∉⊂⊆⊃⊥∥:|→←↔⇒⇔↦↑↓", 10),
            ("+−±∓÷⊕∪∩∧∨∖", 8),
            (",;∂", 3),
            ("∑∏∐⋃⋂∫∮×·⋅∗∘∙⊗*.%", 6),
            ("/!…⋯′°([{⌈⌊⟨)]}⌉⌋⟩‖¬∇∀∃\u{2062}\u{2063}\u{2064}", 0),
        ]
        for (operators, expected) in classes {
            for scalar in operators.unicodeScalars {
                try assertSpacing([a, mo(String(scalar)), b], expected, "a \(scalar) b (U+\(String(scalar.value, radix: 16)))")
            }
        }
        try assertSpacing([a, mo("-"), b], 8, "a hyphen-minus is the minus sign")
        // An operator the dictionary does not know gets thick spaces, as in MathML Core.
        for unknown in ["⌘", "foo", ":=", "mod"] { try assertSpacing([a, mo(unknown), b], 10, unknown) }
        try assertSpacing([a, mo("&&"), b], 8, "&&")
        // A named function is a prefix operator: a thin space after it.
        for name in ["lim", "max", "min", "sup", "inf", "det", "gcd", "Pr", "lim sup"] { try assertSpacing([mo(name), x], 3, name) }
    }

    // MARK: Form

    @Test("testFormComesFromThePositionInTheRow") @MainActor func testFormComesFromThePositionInTheRow() throws {
        try assertSpacing([mo("+"), a], 0, "a leading + is a sign")
        try assertSpacing([mo("−"), a], 0)
        try assertSpacing([mo("±"), a], 0)
        try assertSpacing([a, mo("!")], 0, "a trailing ! is postfix")
        try assertSpacing([mo("¬"), a], 0)
        try assertSpacing([mo("|"), a, mo("|")], 0, "bars as fences")
        // Space-like children do not count: the minus is still first, the ! still last.
        let space = MathMLNode(name: "mspace", attributes: ["width": "0"]), text = MathMLNode(name: "mtext")
        try assertSpacing([space, mo("−"), a], 0, "space-like before a sign")
        try assertSpacing([a, mo("!"), text], 0, "space-like after a postfix operator")
    }

    @Test("testAnExplicitFormOverridesThePosition") @MainActor func testAnExplicitFormOverridesThePosition() throws {
        try assertSpacing([a, mo("−", ["form": "prefix"]), b], 0, "an infix-position minus marked prefix")
        try assertSpacing([a, mo("+", ["form": " PREFIX "]), b], 0, "the attribute is trimmed and case-insensitive")
        try assertSpacing([a, mo("−", ["form": "bogus"]), b], 8, "an invalid form is ignored")
    }

    @Test("testAnExplicitInfixFormKeepsItsSpacingAtTheStartOfARow") @MainActor func testAnExplicitInfixFormKeepsItsSpacingAtTheStartOfARow() throws {
        // MathML 3, 3.2.5.7: the form attribute, not the position, selects the dictionary entry.
        try assertSpacing([mo("+", ["form": "infix"]), a], 8, "+a with form=infix")
        try assertSpacing([a, mo("="), mo("−", ["form": "infix"]), b], 18, "a = −b with the minus marked infix")
        // It is still an operator to what follows it.
        try assertSpacing([a, mo("+", ["form": "infix"]), mo("−"), b], 8, "a sign after an operator marked infix")
    }

    // MARK: TeX's rule 5: binary operators that are unary

    @Test("testBinaryOperatorsAreUnaryWhereTeXSaysSo") @MainActor func testBinaryOperatorsAreUnaryWhereTeXSaysSo() throws {
        let three = mn("3")
        let cases: [([MathMLNode], CGFloat, String)] = [
            ([x, mo("="), mo("−"), three], 10, "x = −3"),
            ([mo("("), mo("−"), three, mo("+"), x, mo(")")], 8, "(−3 + x)"),
            ([a, mo(","), mo("−"), b], 3, "a, −b"),
            ([a, mo("+"), mo("−"), b], 8, "a + −b"),
            ([a, mo("×"), mo("−"), b], 6, "a × −b"),
            ([x, mo("→"), mo("−"), mi("∞")], 10, "x → −∞"),
            ([a, mo("−")], 0, "a trailing minus"),
            ([mo("×"), a], 0, "a leading ×"),
            ([mo("∑"), mo("−"), x], 6, "∑ −x"),
            // And where it stays binary.
            ([a, mo("−"), b], 8, "a − b"),
            ([mn("2"), mo("−"), three], 8, "2 − 3"),
            ([mo("("), a, mo(")"), mo("−"), b], 8, "(a) − b"),
            ([mi("n"), mo("!"), mo("−"), mn("1")], 8, "n! − 1"),
            ([a, mo("…"), mo("+"), b], 8, "a … + b"),
            ([a, mo("%"), mo("−"), b], 14, "a% − b"),
        ]
        for (children, expected, label) in cases { try assertSpacing(children, expected, label) }
    }

    // MARK: lspace and rspace

    @Test("testExplicitSpacingReplacesTheDictionarys") @MainActor func testExplicitSpacingReplacesTheDictionarys() throws {
        try assertSpacing([a, mo("+", ["lspace": "0", "rspace": "0"]), b], 0)
        try assertSpacing([a, mo("+", ["lspace": "1em", "rspace": "0.5em"]), b], 27)
        try assertSpacing([a, mo("+", ["lspace": "thickmathspace", "rspace": "negativethinmathspace"]), b], 2)
        try assertSpacing([a, mo("+", ["lspace": "0"]), b], 4, "the other side keeps the dictionary's")
        try assertSpacing([a, mo("+", ["rspace": "9px"]), b], 4 + 9 * 18 / em)
        try assertSpacing([a, mo("(", ["lspace": "6px", "rspace": "6px"]), b], 12 * 18 / em, "a fence given spacing")
        try assertSpacing([a, mo("+", ["lspace": "bogus"]), b], 8, "an invalid length is ignored")
        // An operator with its own spacing is no longer a candidate for a unary sign.
        try assertSpacing([a, mo("="), mo("−", ["lspace": "1em"]), b], 10 + 18 + 4)
    }

    /// An operator with nothing beside it, in `math`, a table cell, a radicand or a fraction's
    /// part, has no row around it to space it. It is not padded by the dictionary there, as TeX
    /// sets a lone atom (`MathMotifTests.testOperatorBetweenTextOperandsKeepsItsSpacing`),
    /// but a space its author wrote on it is the author's to have.
    @Test("testAnOperatorAloneKeepsTheSpaceItsAuthorGaveIt") @MainActor func testAnOperatorAloneKeepsTheSpaceItsAuthorGaveIt() throws {
        let bare = try innerBox("<mo>=</mo>").width
        func width(_ attributes: String, in wrap: (String) -> String = { $0 }) throws -> CGFloat { try innerBox(wrap("<mo \(attributes)>=</mo>")).width }
        #expect(try abs(width("lspace='1em' rspace='1em'") - (bare + 2 * em)) <= 0.01)
        #expect(try abs(width("lspace='1em'") - (bare + em)) <= 0.01, "one side: the other has none of the dictionary's")
        #expect(try abs(width("rspace='0.5em'") - (bare + em / 2)) <= 0.01)
        #expect(try abs(width("lspace='0' rspace='0'") - bare) <= 0.01)
        #expect(try abs(width("lspace='bogus' rspace=''") - bare) <= 0.01, "an invalid length is no space of the author's")
        #expect(try abs(width("lspace='-0.25em'") - (bare - em / 4)) <= 0.01)
        // Wherever a row lays it out, by how much each adds over the same with no space.
        let wraps: [(String, CGFloat, (String) -> String)] = [
            ("mrow", em, { "<mrow>\($0)</mrow>" }), ("mtd", em, { "<mtable><mtr><mtd>\($0)</mtd></mtr></mtable>" }), ("msqrt", em, { "<msqrt>\($0)</msqrt>" }),
            ("menclose", em, { "<menclose notation='box'>\($0)</menclose>" }), ("mstyle", em, { "<mstyle mathcolor='red'>\($0)</mstyle>" }),
            ("a numerator", constant(\.scriptPercentScaleDown, size: 1) / 100 * em, { "<mfrac>\($0)<mi>b</mi></mfrac>" }),
        ]
        for (name, unit, wrap) in wraps {
            #expect(try abs((width("lspace='1em' rspace='1em'", in: wrap) - (try width("lspace='0' rspace='0'", in: wrap))) - (2 * unit)) <= 0.01, Comment(rawValue: name))
            #expect(try abs(width("", in: wrap) - width("lspace='0' rspace='0'", in: wrap)) <= 0.01, "\(name): none of the dictionary's")
        }
        // Once: a row around it hands the space up, and the row that has neighbors applies it.
        let between = try innerBox("<mi>a</mi><mo lspace='1em' rspace='1em'>=</mo><mi>b</mi>").width
        #expect(try abs(innerBox("<mi>a</mi><mrow><mo lspace='1em' rspace='1em'>=</mo></mrow><mi>b</mi>").width - between) <= 0.01)
        #expect(try abs(innerBox("<mrow><mrow><mo lspace='1em' rspace='1em'>=</mo></mrow></mrow>").width - (bare + 2 * em)) <= 0.01)
        // An embellished operator alone, likewise.
        #expect(try abs(innerBox("<msub><mo lspace='1em'>=</mo><mn>2</mn></msub>").width - (innerBox("<msub><mo lspace='0'>=</mo><mn>2</mn></msub>").width + em)) <= 0.01)
    }

    @Test("testSpacingIsDroppedInScriptsExceptForLargeOperators") @MainActor func testSpacingIsDroppedInScriptsExceptForLargeOperators() throws {
        func script(_ children: [MathMLNode]) -> MathMLNode {
            math(MathMLNode(name: "mstyle", attributes: ["scriptlevel": "1"], children: children))
        }
        let scriptEm = 0.7 * em
        for op in ["+", "=", ",", "foo"] {
            #expect(try abs(spacing([a, mo(op), b], wrap: script, unit: scriptEm) - 0) <= 0.05, "script-level \(op)")
        }
        #expect(try abs(spacing([a, mo("∑"), b], wrap: script, unit: scriptEm) - 6) <= 0.05, "a large operator keeps its space")
        #expect(try abs(spacing([a, mo("+", ["lspace": "1em"]), b], wrap: script, unit: scriptEm) - 18) <= 0.05, "explicit spacing is kept, in the script's own em")
        // In a superscript proper.
        let exponent = try innerBox("<msup><mi>x</mi><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></msup>").width
        let unspaced = try innerBox("<msup><mi>x</mi><mrow><mi>a</mi><mo lspace=\"0\" rspace=\"0\">+</mo><mi>b</mi></mrow></msup>").width
        #expect(abs(exponent - unspaced) <= 0.01)
    }

    // MARK: Invisible operators and substitutions

    @Test("testInvisibleOperatorsTakeNoRoom") @MainActor func testInvisibleOperatorsTakeNoRoom() throws {
        for invisible in ["\u{2061}", "\u{2062}", "\u{2063}", "\u{2064}", ""] {
            let box = try innerBox(math(mo(invisible)))
            #expect(box.width == 0, "U+\(invisible.unicodeScalars.first.map { String($0.value, radix: 16) } ?? "empty")")
            #expect(box.inkBounds == nil)
        }
        try assertSpacing([x, mo("\u{2062}"), mi("y")], 0, "invisible times")
        try assertSpacing([mn("1"), mo("\u{2064}"), MathMLNode(name: "mfrac", children: [mn("1"), mn("2")])], 0, "invisible plus")
        try assertSpacing([a, mo("\u{2063}"), b], 0, "invisible separator")
    }

    @Test("testFunctionApplicationPutsAThinSpaceBeforeABareArgument") @MainActor func testFunctionApplicationPutsAThinSpaceBeforeABareArgument() throws {
        let sin = mi("sin"), apply = mo("\u{2061}")
        try assertSpacing([sin, apply, x], 3, "sin x")
        try assertSpacing([sin, apply, mo("("), x, mo(")")], 0, "sin(x)")
        try assertSpacing([sin, apply, MathMLNode(name: "mfenced", children: [x])], 0, "sin(x) as mfenced")
        try assertSpacing([sin, apply, MathMLNode(name: "mrow", children: [mo("("), x, mo(")")])], 0, "sin(x) in an mrow")
        try assertSpacing([sin, apply, MathMLNode(name: "mrow", children: [x])], 3)
        func script(_ children: [MathMLNode]) -> MathMLNode {
            math(MathMLNode(name: "mstyle", attributes: ["scriptlevel": "1"], children: children))
        }
        let inScript = try spacing([sin, apply, x], wrap: script)
        #expect(try abs(inScript - spacing([sin, mo("\u{2061}", ["rspace": "thinmathspace"]), x], wrap: script)) <= 0.05, "sin x in a script")
        #expect(inScript > 1 && inScript < 3, "a thin space of the script's size, not \(inScript)")
        #expect(try abs(spacing([sin, apply, mo("("), x, mo(")")], wrap: script)) <= 0.05, "sin(x) in a script")
        try assertSpacing([sin, mo("\u{2061}", ["rspace": "0"]), x], 0, "an rspace of its own")
    }

    @Test("testHyphenAndApostropheDrawAsMinusAndPrime") @MainActor func testHyphenAndApostropheDrawAsMinusAndPrime() throws {
        for (typed, drawn) in [("-", "−"), ("'", "′")] {
            let first = try innerBox(math(mo(typed))), second = try innerBox(math(mo(drawn)))
            #expect(abs(first.width - second.width) <= 0.001, Comment(rawValue: typed))
            #expect(first.inkBounds == second.inkBounds, Comment(rawValue: typed))
        }
        // Only an operator that is exactly a hyphen: a number keeps its hyphen.
        #expect(try innerBox(math(mn("-"))).inkBounds != innerBox(math(mo("-"))).inkBounds)
        #expect(try innerBox(math(mo("--"))).width != innerBox(math(mo("−−"))).width)
    }

    // MARK: Vertical stretching

    /// Black fences around red content: the fences' ink and the content's.
    private func fenced(_ open: String, _ close: String, content: String, attributes: String = "", display: Bool = true)
        throws -> (fences: CGRect, content: CGRect) {
        let found = try inks("<mo \(attributes)>\(open)</mo><mrow mathcolor=\"red\">\(content)</mrow><mo \(attributes)>\(close)</mo>",
                             display: display)
        return (try #require(found[.black]), try #require(found[.red]))
    }

    private let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>"

    @Test("testFencesCoverTheirContentCenteredOnTheAxis") @MainActor func testFencesCoverTheirContentCenteredOnTheAxis() throws {
        let axis = constant(\.axisHeight)
        for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("|", "|"), ("‖", "‖"), ("⌈", "⌉"), ("⌊", "⌋"), ("⟨", "⟩")] {
            let (fences, content) = try fenced(open, close, content: tall)
            // The symmetric extent to cover, and TeX's allowance: 90.1% of it, or 5pt (em/2) short.
            let extent = 2 * max(content.maxY - axis, axis - content.minY)
            #expect(fences.height >= min(extent * 0.901, extent - em / 2) - 1, "\(open) \(close) height")
            #expect(fences.height <= extent * 1.25 + 2, "\(open) \(close) is not oversized")
            #expect(abs(fences.midY - axis) <= 1, "\(open) \(close) center")
            #expect(fences.minX < content.minX, "\(open) is left of the content")
            #expect(fences.maxX > content.maxX, "\(close) is right of the content")
        }
    }

    @Test("testBothFencesOfAPairAreTheSameSize") @MainActor func testBothFencesOfAPairAreTheSameSize() throws {
        // Even when the tall part is nearer one of them.
        for body in ["<mo mathcolor=\"red\">(</mo>\(tall)<mi>x</mi><mo mathcolor=\"blue\">)</mo>",
                     "<mo mathcolor=\"red\">[</mo><mi>x</mi>\(tall)<mo mathcolor=\"blue\">]</mo>"] {
            let found = try inks(body, display: true)
            let open = try #require(found[.red]), close = try #require(found[.blue])
            #expect(abs(open.height - close.height) <= 0.5, Comment(rawValue: body))
            #expect(abs(open.midY - close.midY) <= 0.5, Comment(rawValue: body))
        }
    }

    @Test("testSmallContentKeepsOrdinaryFences") @MainActor func testSmallContentKeepsOrdinaryFences() throws {
        // TeX's delimiter shortfall: f(x) and (x + y) keep the font's plain parentheses.
        let natural = try #require(try innerBox(math(mo("("))).inkBounds)
        for content in ["<mi>x</mi>", "<mi>x</mi><mo>+</mo><mi>y</mi>", "<mi>f</mi>", "<mi>a</mi><mi>b</mi><mo>−</mo><mn>1</mn>"] {
            let (fences, _) = try fenced("(", ")", content: content)
            #expect(abs(fences.height - natural.height) <= 0.5, Comment(rawValue: content))
        }
    }

    @Test("testStretchyFalseKeepsTheNaturalSize") @MainActor func testStretchyFalseKeepsTheNaturalSize() throws {
        let natural = try #require(try innerBox(math(mo("("))).inkBounds)
        let (fences, content) = try fenced("(", ")", content: tall, attributes: "stretchy=\"false\"")
        #expect(abs(fences.height - natural.height) <= 0.5)
        #expect(content.height > 2 * fences.height)
    }

    @Test("testAsymmetricStretchCoversOnlyTheContent") @MainActor func testAsymmetricStretchCoversOnlyTheContent() throws {
        // Content that only rises: a symmetric fence grows as far below the axis as above it.
        let rising = "<mspace width=\"1em\" height=\"3em\" mathbackground=\"red\"/>"
        let (symmetric, _) = try fenced("(", ")", content: rising)
        let (asymmetric, content) = try fenced("(", ")", content: rising, attributes: "symmetric=\"false\"")
        #expect(symmetric.minY < -1.5 * em, "symmetric: mirrored below the axis")
        #expect(asymmetric.minY > -0.5 * em, "asymmetric: stops near the baseline")
        #expect(asymmetric.maxY >= content.maxY - em / 2 - 0.5)
        #expect(asymmetric.height < symmetric.height * 0.75)
    }

    @Test("testMinsizeAndMaxsizeBoundTheStretch") @MainActor func testMinsizeAndMaxsizeBoundTheStretch() throws {
        let natural = try #require(try innerBox(math(mo("("))).inkBounds).height
        let free = try fenced("(", ")", content: tall).fences.height
        // maxsize
        #expect(try abs(fenced("(", ")", content: tall, attributes: "maxsize=\"1\"").fences.height - natural) <= 0.5, "maxsize=1 is the natural size")
        let capped = try fenced("(", ")", content: tall, attributes: "maxsize=\"2em\"").fences.height
        #expect(capped < free - 2)
        #expect(capped <= 2.6 * em, "the nearest size variant to 2em")
        #expect(try abs(fenced("(", ")", content: tall, attributes: "maxsize=\"infinity\"").fences.height - free) <= 0.5)
        // minsize
        let small = "<mi>x</mi>"
        #expect(try fenced("(", ")", content: small, attributes: "minsize=\"3em\"").fences.height >= 3 * em - 1)
        #expect(try fenced("(", ")", content: small, attributes: "minsize=\"2\"").fences.height >= 2 * natural - 1, "a bare number is a multiple of the natural size")
        #expect(try fenced("(", ")", content: small, attributes: "minsize=\"300%\"").fences.height >= 3 * natural - 1)
        // minsize wins over a maxsize less than it: MathML Core 3.2.4.3 takes such a maxsize to be the minsize.
        #expect(try fenced("(", ")", content: tall, attributes: "minsize=\"8em\" maxsize=\"2em\"").fences.height >= 8 * em - 1)
        #expect(try fenced("(", ")", content: small, attributes: "minsize=\"8em\" maxsize=\"2em\"").fences.height >= 8 * em - 1)
        // A negative minsize is zero: it bounds nothing, and is no minsize for a maxsize to be less than.
        #expect(try abs(fenced("(", ")", content: tall, attributes: "minsize=\"-10em\"").fences.height - free) <= 0.5)
        #expect(try abs(fenced("(", ")", content: tall, attributes: "minsize=\"-10em\" maxsize=\"2em\"").fences.height - capped) <= 0.5)
        #expect(try abs(fenced("(", ")", content: tall, attributes: "minsize=\"-10em\" maxsize=\"-20em\"").fences.height - natural) <= 0.5)
    }

    @Test("testOperatorsWithNothingToCoverKeepTheirSize") @MainActor func testOperatorsWithNothingToCoverKeepTheirSize() throws {
        let natural = try #require(try innerBox(math(mo("("))).inkBounds)
        #expect(try abs(innerBox(math(mo("("), mo(")"))).height - natural.height) <= 0.01, "a row of only stretchy operators")
        #expect(try abs(innerBox("<mrow><mo>(</mo></mrow>", display: true).height - natural.height) <= 0.01)
        #expect(try abs(innerBox("<mo>(</mo><mspace width=\"1em\"/><mo>)</mo>").height - natural.height) <= 0.01)
    }

    @Test("testVerticalArrowsStretchAndHorizontalOnesDoNot") @MainActor func testVerticalArrowsStretchAndHorizontalOnesDoNot() throws {
        let column = "<mrow mathcolor=\"red\"><mspace width=\"1em\" height=\"3em\" depth=\"2em\" mathbackground=\"red\"/><mi>x</mi></mrow>"
        for arrow in ["↑", "↓", "↕", "⇑", "⇓"] {
            let ink = try #require(try inks("<mo>\(arrow)</mo>\(column)")[.black])
            #expect(ink.height >= 5 * em * 0.9 - em / 2, Comment(rawValue: arrow))
            #expect(ink.maxY >= 3 * em - em / 2 - 1, "\(arrow) covers the ascent, not a symmetric extent")
            #expect(ink.minY <= -2 * em + em / 2 + 1, Comment(rawValue: arrow))
        }
        for arrow in ["→", "⇒", "↔"] {
            let natural = try #require(try innerBox(math(mo(arrow))).inkBounds)
            let ink = try #require(try inks("<mi>a</mi><mo>\(arrow)</mo>\(column)")[.black])
            #expect(ink.height < natural.height + em, Comment(rawValue: arrow))
        }
        // Stretchiness can be given and taken away.
        let slash = try #require(try inks("<mo stretchy=\"true\">/</mo>\(column)")[.black])
        #expect(slash.height > 3 * em)
        let plain = try #require(try inks("<mo>/</mo>\(column)")[.black])
        #expect(plain.height < 1.5 * em)
        let integral = try #require(try inks("<mo>∫</mo>\(column)")[.black])
        #expect(integral.height < 2 * em, "an integral is a large operator, not a stretchy one")
    }

    /// MathML 3, 3.2.5.8.2 and MathML Core 3.3.1.2: a stretchy operator covers the other
    /// children of its row, and a strut made of `mspace` is one of them.
    @Test("testAStretchyOperatorCoversASpaceLikeStrut") @MainActor func testAStretchyOperatorCoversASpaceLikeStrut() throws {
        let strut = "<mspace width=\"1em\" height=\"3em\" depth=\"2em\"/>"
        for (op, body) in [("(", "<mo>(</mo>\(strut)"), (")", "\(strut)<mo>)</mo>"), ("|", "<mrow><mo>|</mo>\(strut)</mrow>"),
                           ("↑", "<mo>↑</mo>\(strut)"), ("[", "<mtext>&#xA0;</mtext><mo>[</mo>\(strut)")] {
            let ink = try #require(try inks(body)[.black], Comment(rawValue: op))
            #expect(ink.height >= 4 * em, "\(op) beside a 3em + 2em strut")
        }
        // The same strut already works once the row has a second operator or an identifier.
        #expect(try #require(try inks("<mo>(</mo>\(strut)<mo>)</mo>")[.black]).height >= 4 * em)
        // A strut wrapped in what is itself space-like, and an operator with a script of its own.
        for body in ["<mo>|</mo><mpadded>\(strut)</mpadded>", "<mphantom>\(strut)</mphantom><mo>|</mo>", "<mstyle><mo>|</mo>\(strut)</mstyle>",
                     "<msub><mo>|</mo><mn mathcolor=\"red\">0</mn></msub>\(strut)", "<mrow><mrow><mo>|</mo></mrow>\(strut)</mrow>"] {
            #expect(try #require(try inks(body)[.black], Comment(rawValue: body)).height >= 4 * em, Comment(rawValue: body))
        }
    }

    /// A row whose one child in flow is an operator is an operator to the row around it, which
    /// has it cover what stands beside it there. Its operator covers that and its own neighbors.
    @Test("testTheOperatorOfARowCoversWhatIsBesideItAndBesideTheRow") @MainActor func testTheOperatorOfARowCoversWhatIsBesideItAndBesideTheRow() throws {
        let strut = "<mspace width=\"1em\" height=\"3em\" depth=\"2em\"/>", short = "<mspace width=\"1em\" height=\"1em\"/>"
        let alone = try #require(try inks("<mo>|</mo>\(strut)")[.black])
        for body in ["<mrow><mo>|</mo>\(short)</mrow>\(strut)", "<mrow><mo>|</mo>\(strut)</mrow>\(short)", "<mrow><mo>|</mo>\(strut)</mrow>\(strut)",
                     "<mrow><mo>|</mo>\(short)</mrow><mfrac mathcolor=\"red\"><mi>a</mi><mi>b</mi></mfrac>\(strut)"] {
            let ink = try #require(try inks(body)[.black], Comment(rawValue: body))
            #expect(abs(ink.height - alone.height) <= 0.5, Comment(rawValue: body))
            #expect(abs(ink.midY - alone.midY) <= 0.5, Comment(rawValue: body))
        }
        // And no more than those: beside nothing taller, the short strut is all there is to cover.
        let low = try #require(try inks("<mo>|</mo>\(short)")[.black])
        #expect(low.height < alone.height / 2)
        #expect(try abs(#require(try inks("<mrow><mo>|</mo>\(short)</mrow><mi mathcolor=\"red\">x</mi>")[.black]).height - low.height) <= 0.5)
    }

    /// MathML Core 3.3.1.2 and 3.2.4.3, checked by WPT operators/mo-minsize-maxsize-001: stretchy
    /// operators with nothing to cover stretch to a size of zero, which a `minsize` raises, half
    /// each side of the axis. MathML 3 (3.2.5.8.4) would leave them at their natural size, and
    /// with it TeX's `\big(`, which converters write as an `mo` whose two sizes are both 1.2em.
    @Test("testMinsizeSizesAnOperatorWithNothingToCover") @MainActor func testMinsizeSizesAnOperatorWithNothingToCover() throws {
        let axis = constant(\.axisHeight)
        let natural = try #require(try innerBox(math(mo("("))).inkBounds)
        func ink(_ body: String) throws -> CGRect { try #require(try inks(body)[.red], Comment(rawValue: body)) }
        let sized = "<mo mathcolor=\"red\" minsize=\"3em\">(</mo>"
        let beside = try ink("\(sized)<mi>x</mi>")
        #expect(beside.height >= 3 * em - 1)
        for body in [sized, "<mrow>\(sized)</mrow>", "<mrow><mstyle>\(sized)</mstyle></mrow>", "\(sized)<mo mathcolor=\"red\" minsize=\"3em\">)</mo>",
                     "\(sized)<mspace width=\"1em\"/>", "<mtext>&#xA0;</mtext>\(sized)", "<msqrt>\(sized)</msqrt>", "<menclose notation=\"box\">\(sized)</menclose>",
                     "<mtable><mtr><mtd>\(sized)</mtd></mtr></mtable>", "<msup>\(sized)<mn>2</mn></msup>"] {
            let found = try ink(body)
            #expect(abs(found.height - beside.height) <= 0.5, "\(body): as tall as beside an identifier")
            #expect(abs(found.midY - axis) <= 1, "\(body): half above the axis and half below")
        }
        // An operator that is not symmetric has nothing but the axis to be centered on either.
        let lopsided = "<mo mathcolor=\"red\" minsize=\"3em\" symmetric=\"false\">|</mo>"
        for body in [lopsided, "<mo mathcolor=\"red\" minsize=\"3em\">↑</mo>", "\(lopsided)<mspace width=\"1em\"/>", "\(lopsided)<mspace width=\"1em\"/>\(lopsided)"] {
            let found = try ink(body)
            #expect(found.height >= 3 * em - 1, Comment(rawValue: body))
            #expect(abs(found.midY - axis) <= 1, Comment(rawValue: body))
        }
        // A bare number or a percentage is still of the natural size, and maxsize still bounds.
        #expect(try ink("<mo mathcolor=\"red\" minsize=\"2\">(</mo>").height >= 2 * natural.height - 1)
        #expect(try ink("<mo mathcolor=\"red\" minsize=\"300%\">(</mo>").height >= 3 * natural.height - 1)
        #expect(try abs(ink("<mo mathcolor=\"red\" maxsize=\"3em\">(</mo>").height - natural.height) <= 0.5, "a maxsize alone asks for nothing")
        // TeX's \big( and \Bigg(: the same alone as in a row with something in it.
        for size in ["1.2em", "3em"] {
            let big = "<mo mathcolor=\"red\" minsize=\"\(size)\" maxsize=\"\(size)\">(</mo>"
            let alone = try ink(big), inRow = try ink("<mi>f</mi>\(big)<mi>x</mi>")
            #expect(alone.height > natural.height + 2, Comment(rawValue: size))
            #expect(abs(alone.height - inRow.height) <= 0.5, Comment(rawValue: size))
            #expect(abs(alone.midY - inRow.midY) <= 0.5, Comment(rawValue: size))
        }
        // Only a row gives an operator a size to stretch to: a denominator has none, and no minsize.
        #expect(try abs(ink("<mfrac><mi>x</mi>\(sized)</mfrac>").height - ink("<mfrac><mi>x</mi><mo mathcolor=\"red\">(</mo></mfrac>").height) <= 0.5)
    }

    @Test("testAnEmbellishedFenceStretchesWithItsScript") @MainActor func testAnEmbellishedFenceStretchesWithItsScript() throws {
        // (…)² written with the closing parenthesis as the base of the power.
        let found = try inks("<mo mathcolor=\"lime\">(</mo>\(tall)<msup><mo mathcolor=\"red\">)</mo><mn mathcolor=\"blue\">2</mn></msup>",
                             display: true)
        let open = try #require(found[.green]), close = try #require(found[.red]), power = try #require(found[.blue])
        #expect(close.height > 2.5 * em)
        #expect(abs(close.height - open.height) <= 1)
        #expect(abs(close.midY - open.midY) <= 1)
        #expect(power.minY > close.midY, "the exponent sits at the top of the stretched fence")
        #expect(power.minX >= close.maxX - 2)
    }

    @Test("testStretchedFencesGrowWithTheirContent") @MainActor func testStretchedFencesGrowWithTheirContent() throws {
        var last: CGFloat = 0
        for rows in [1, 2, 4, 8, 16] {
            let cells = (1...rows).map { "<mtr><mtd><mn>\($0)</mn></mtd></mtr>" }.joined()
            let (fences, content) = try fenced("[", "]", content: "<mtable>\(cells)</mtable>", display: false)
            #expect(fences.height > last, "\(rows) rows")
            #expect(fences.height >= content.height - em / 2 - 1, "\(rows) rows")
            #expect(fences.height <= content.height + 2 * em, "\(rows) rows")
            last = fences.height
        }
    }

    // MARK: Large operators

    @Test("testLargeOperatorsGrowAndCenterOnTheAxisInDisplayStyle") @MainActor func testLargeOperatorsGrowAndCenterOnTheAxisInDisplayStyle() throws {
        let axis = constant(\.axisHeight), minimum = constant(\.displayOperatorMinHeight)
        for op in ["∑", "∏", "∐", "⋃", "⋂", "∫", "∬", "∮", "⨁", "⨂"] {
            let text = try #require(Rendering(try typeset("<mo>\(op)</mo>")).bounds())
            let display = try #require(Rendering(try typeset("<mo>\(op)</mo>", display: true)).bounds())
            #expect(display.height > text.height * 1.25, Comment(rawValue: op))
            if "∫∬∮".contains(op) { #expect(display.height >= minimum - 1, "\(op) reaches DisplayOperatorMinHeight") }
            #expect(abs(display.midY - axis) <= 1, "\(op) in display style")
            let natural = try #require(Rendering(try typeset("<mo largeop=\"false\">\(op)</mo>")).bounds())
            #expect(abs(text.minY - natural.minY) <= 0.25, "\(op) keeps its natural inline baseline")
            #expect(abs(text.maxY - natural.maxY) <= 0.25, Comment(rawValue: op))
        }
    }

    @Test("testLargeopAndDisplayStyleAttributes") @MainActor func testLargeopAndDisplayStyleAttributes() throws {
        let text = try typeset("<mo>∑</mo>"), display = try typeset("<mo>∑</mo>", display: true)
        #expect(abs(height(try typeset("<mo largeop=\"false\">∑</mo>", display: true)) - height(text)) <= 0.5)
        #expect(abs(height(try typeset("<mstyle displaystyle=\"true\"><mo>∑</mo></mstyle>")) - height(display)) <= 0.01)
        #expect(abs(height(try typeset("<mstyle displaystyle=\"false\"><mo>∑</mo></mstyle>", display: true)) - height(text)) <= 0.01)
        #expect(abs(height(try MathLayout(mathML("<mo>∑</mo>", attributes: "displaystyle=\"true\""), style: MathStyle(fontSize: em, color: black))) - height(display)) <= 0.01, "displaystyle on the math element")
        // An ordinary operator made large grows when the font has a larger form of it.
        #expect(height(try typeset("<mo largeop=\"true\">⊕</mo>", display: true)) >= height(try typeset("<mo>⊕</mo>", display: true)))
    }

    /// Whether an element is an operator to the row it is in, of which `=` inside it is the core.
    private func isOperator(_ node: MathMLNode) throws -> Bool { try spacing([a, node, b]) > 5 }

    /// Whether an element counts for nothing in a row: a minus after it is still a sign.
    private func isSpaceLike(_ node: MathMLNode) throws -> Bool { try spacing([node, mo("−"), a]) < 4 }

    @Test("testEmbellishedCoreAndSpaceLike") @MainActor func testEmbellishedCoreAndSpaceLike() throws {
        let equals = mo("="), space = MathMLNode(name: "mspace"), text = MathMLNode(name: "mtext", text: "t")
        func element(_ name: String, _ children: MathMLNode...) -> MathMLNode { MathMLNode(name: name, children: children) }
        #expect(try isOperator(equals))
        for (name, count) in [("msub", 2), ("msup", 2), ("msubsup", 3), ("munder", 2), ("mover", 2), ("munderover", 3), ("mmultiscripts", 3),
                              ("semantics", 3), ("maction", 3)] {
            func parts(_ nodes: MathMLNode...) -> MathMLNode { MathMLNode(name: name, children: Array(nodes.prefix(count))) }
            #expect(try isOperator(parts(equals, a, b)), Comment(rawValue: name))
            #expect(try !isOperator(parts(a, equals, equals)), "\(name): only the first child counts")
        }
        for name in ["mrow", "mstyle", "mphantom", "mpadded"] {
            #expect(try isOperator(element(name, space, equals, text)), "\(name) with space-like siblings")
            #expect(try !isOperator(element(name, equals, a)), Comment(rawValue: name))
            #expect(try !isOperator(element(name)), Comment(rawValue: name))
            #expect(try isSpaceLike(element(name, space, text)), Comment(rawValue: name))
            #expect(try !isSpaceLike(element(name, space, a)), Comment(rawValue: name))
        }
        // An operator at script size has no space, so a fraction is in display style, where its parts are not smaller.
        func fraction(_ above: MathMLNode, _ below: MathMLNode) -> MathMLNode {
            MathMLNode(name: "mstyle", attributes: ["displaystyle": "true"], children: [element("mfrac", above, below)])
        }
        #expect(try isOperator(fraction(equals, a)))
        #expect(try !isOperator(fraction(a, equals)), "mfrac: only the first child counts")
        #expect(try isOperator(element("msup", element("mrow", element("munder", equals, a)), b)), "nested")
        for name in ["msqrt", "mtable", "menclose", "mfenced"] { #expect(try !isOperator(element(name, equals)), Comment(rawValue: name)) }
        #expect(try !isOperator(element("mroot", equals, a)))
        #expect(try isSpaceLike(space)); #expect(try isSpaceLike(text))
        #expect(try isSpaceLike(element("maction", space, a)), "an maction is as space-like as its first child")
        for node in [a, equals, element("mfrac", space, space), element("msqrt", space)] { #expect(try !isSpaceLike(node) || node == equals, Comment(rawValue: node.name)) }
    }

    /// An `maction` stands for the child `selection` names and a `semantics` for its first child
    /// that is not an annotation: the child that is drawn. What looks ahead of layout takes the
    /// same child, or an operator that is drawn would not be spaced or stretched as one.
    @Test("testAnActionAndSemanticsAreWhatTheChildThatIsDrawnIs") @MainActor func testAnActionAndSemanticsAreWhatTheChildThatIsDrawnIs() throws {
        let equals = mo("="), space = MathMLNode(name: "mspace"), note = MathMLNode(name: "annotation", text: "=")
        func action(_ selection: String?, _ children: MathMLNode...) -> MathMLNode {
            MathMLNode(name: "maction", attributes: selection.map { ["selection": $0] } ?? [:], children: children)
        }
        func semantics(_ children: MathMLNode...) -> MathMLNode { MathMLNode(name: "semantics", children: children) }
        #expect(try isOperator(action("2", a, equals)))
        #expect(try !isOperator(action("2", equals, a)))
        #expect(try isOperator(action("9", equals, a)), "a selection that names no child is the first")
        #expect(try isOperator(semantics(note, equals, a)))
        #expect(try !isOperator(semantics(note)))
        #expect(try isOperator(action("2", a, semantics(note, MathMLNode(name: "msup", children: [equals, b])))), "nested")
        #expect(try isSpaceLike(action("2", a, space))); #expect(try !isSpaceLike(action("2", space, a)))
        #expect(try isSpaceLike(semantics(note, space, a)))
        // One list of children under two actions that show different ones: neither answer is the list's.
        let shared = [space, a]
        for _ in 1...2 {
            #expect(try isSpaceLike(MathMLNode(name: "maction", children: shared)))
            #expect(try !isSpaceLike(MathMLNode(name: "maction", attributes: ["selection": "2"], children: shared)))
        }
        // Laid out, the operator that is drawn is spaced and stretched as it is when written plainly.
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>c</mi></mfrac>"
        let plain = try innerBox("<mo>(</mo>\(tall)<mo>)</mo>", display: true)
        for wrapped in ["<maction selection='2'><mi>a</mi><mo>(</mo></maction>", "<semantics><annotation>(</annotation><mo>(</mo></semantics>"] {
            let box = try innerBox("\(wrapped)\(tall)<mo>)</mo>", display: true)
            #expect(abs(box.width - plain.width) <= 0.01, Comment(rawValue: wrapped)); #expect(abs(box.ascent - plain.ascent) <= 0.01, Comment(rawValue: wrapped))
            #expect(abs(box.descent - plain.descent) <= 0.01, Comment(rawValue: wrapped))
        }
        try assertSpacing([a, action("2", b, mo("=")), b], 10, "an operator an maction shows keeps its spacing")
    }
}
