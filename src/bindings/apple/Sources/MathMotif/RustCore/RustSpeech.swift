import CMathMotif
import Foundation

extension RustCore {
    static func reading(of root: MathMLNode, locale: String, vocabularies: MathVocabularyCatalog) -> MathReading {
        checkInterface()
        let tree = tree(root)
        var language: OpaquePointer?
        let text = with(locale) { mml_node_read(tree.node, $0, vocabularies.rust.catalog, &language) }
        return MathReading(text: self.text(taking: text), language: self.text(taking: language))
    }
}

/// A host's vocabularies as the core takes them. Its built-in ones are the core's own.
final class RustCatalog: Sendable {
    /// nil for the built-in ones alone.
    nonisolated(unsafe) let catalog: OpaquePointer?

    /// `entries` are complete and their tags valid, as `MathVocabularyCatalog` has found.
    init(_ entries: [(tag: String, words: any MathVocabulary.Type)]) {
        guard !entries.isEmpty else {
            catalog = nil
            return
        }
        RustCore.checkInterface()
        let arena = Arena()
        let vocabularies = entries.map { Self.vocabulary($0.tag, $0.words, arena) }
        catalog = mml_catalog_new(vocabularies, vocabularies.count)
    }

    deinit { mml_catalog_free(catalog) }

    /// Memory for strings that the core copies.
    private final class Arena {
        private var blocks: [UnsafeMutableRawPointer] = []

        func array<Element>(_ elements: [Element]) -> UnsafePointer<Element> {
            let block = UnsafeMutablePointer<Element>.allocate(capacity: max(1, elements.count))
            block.initialize(from: elements, count: elements.count)
            blocks.append(UnsafeMutableRawPointer(block))
            return UnsafePointer(block)
        }

        func string(_ string: String) -> MMLString {
            let bytes = string.utf8.map { CChar(bitPattern: $0) }
            return MMLString(data: array(bytes), length: bytes.count)
        }

        deinit { blocks.forEach { $0.deallocate() } }
    }

    /// The words of one vocabulary, for the core to call back.
    private final class Words {
        let words: any MathVocabulary.Type
        init(_ words: any MathVocabulary.Type) { self.words = words }
    }

    private static func vocabulary(_ tag: String, _ words: any MathVocabulary.Type, _ arena: Arena) -> MMLVocabulary {
        let accents = accents(words.accents)
        var before: UInt32 = 0
        for (index, accent) in accents.enumerated() {
            if case .before = accent { before |= 1 << UInt32(index) }
        }
        let names = accents.map { accent in
            switch accent { case .after(let name), .before(let name): name }
        }
        // In the order of `MMLWord`.
        let all = symbols(words.symbols) + names + spatial(words.spatial) + [words.endStack, words.line, words.blank, words.endLongDivision]
        precondition(all.count == Int(MML_WORD_COUNT.rawValue))
        let ordinals = words.ordinalRoots.map { MMLOrdinal(index: arena.string($0.key), name: arena.string($0.value)) }
        return MMLVocabulary(
            language: arena.string(tag), words: arena.array(all.map(arena.string)), accents_before: before,
            ordinals: arena.array(ordinals), ordinal_count: ordinals.count, context: Unmanaged.passRetained(Words(words)).toOpaque(),
            compose: { context, phrase, parts, count, number, flag, result in
                let words = Unmanaged<Words>.fromOpaque(context!).takeUnretainedValue().words
                let parts = UnsafeBufferPointer(start: parts, count: count).map(RustCore.string)
                RustCore.with(RustCatalog.compose(words, phrase, parts, Int(number), flag)) { mml_text_append(result, $0) }
            },
            release: { Unmanaged<Words>.fromOpaque($0!).release() })
    }

    private static func compose(_ words: any MathVocabulary.Type, _ phrase: MMLPhrase, _ parts: [String], _ number: Int, _ flag: Bool) -> String {
        switch phrase {
        case MML_PHRASE_JOIN: words.phrase(parts)
        case MML_PHRASE_ACCENT: words.accent(flag ? .before(parts[0]) : .after(parts[0]), on: parts[1])
        case MML_PHRASE_COLUMN: words.column(number)
        case MML_PHRASE_ALIGNMENT: words.alignment(MathStackAlignment.allCases[number])
        case MML_PHRASE_ORDINAL_ROOT: words.ordinalRoot(parts[0], ordinal: parts[1])
        case MML_PHRASE_FRACTION: words.fraction(parts[0], parts[1], simple: flag)
        case MML_PHRASE_SQUARED: words.squared(parts[0])
        case MML_PHRASE_CUBED: words.cubed(parts[0])
        case MML_PHRASE_PRIMED: words.primed(parts[0], count: number)
        case MML_PHRASE_POWER: words.power(parts[0], parts[1], simple: flag)
        case MML_PHRASE_SUBSCRIPTED: words.subscripted(parts[0], parts[1])
        case MML_PHRASE_SQUARE_ROOT: words.squareRoot(parts[0], closed: flag)
        case MML_PHRASE_CUBE_ROOT: words.cubeRoot(parts[0])
        case MML_PHRASE_ROOT: words.root(parts[0], index: parts[1])
        case MML_PHRASE_UNDER: words.under(parts[0], parts[1])
        case MML_PHRASE_OVER: words.over(parts[0], parts[1])
        case MML_PHRASE_LIMITS: words.limits(parts[0], from: parts[1], to: parts[2])
        // In the order of `MMLScriptPosition`.
        case MML_PHRASE_SCRIPT: words.script(parts[0], position: MathScriptPosition.allCases[number], simple: flag)
        case MML_PHRASE_TABLE: words.table(rows: number)
        case MML_PHRASE_ROW: words.row(number)
        case MML_PHRASE_STACK: words.stack(rows: number)
        case MML_PHRASE_CARRIES: words.carries(parts[0])
        case MML_PHRASE_CROSSED_OUT: words.crossedOut(parts[0])
        case MML_PHRASE_LONG_DIVISION: words.longDivision(rows: number)
        case MML_PHRASE_DIVISOR: words.divisor(parts[0])
        case MML_PHRASE_DIVIDEND: words.dividend(parts[0])
        case MML_PHRASE_RESULT: words.result(parts[0])
        default: words.phrase(parts)
        }
    }

    private static func symbols(_ words: MathSymbols) -> [String] {
        [words.plus, words.minus, words.plusOrMinus, words.minusOrPlus, words.times, words.dividedBy, words.slash, words.equals,
         words.notEqual, words.less, words.greater, words.lessOrEqual, words.greaterOrEqual, words.approximately, words.equivalent,
         words.similar, words.proportional, words.rightArrow, words.leftArrow, words.implies, words.ifAndOnlyIf, words.element,
         words.notElement, words.subset, words.subsetOrEqual, words.union, words.intersection, words.sum, words.product, words.integral,
         words.contourIntegral, words.partial, words.nabla, words.squareRoot, words.prime, words.doublePrime, words.factorial,
         words.percent, words.degrees, words.infinity, words.openParen, words.closeParen, words.openBracket, words.closeBracket,
         words.openBrace, words.closeBrace, words.verticalBar, words.doubleVerticalBar, words.openAngle, words.closeAngle,
         words.ellipsis, words.forAll, words.exists, words.not, words.and, words.or]
    }

    private static func accents(_ words: MathAccents) -> [MathAccent] {
        [words.hat, words.tilde, words.bar, words.underbar, words.dot, words.doubleDot, words.vector, words.check, words.breve,
         words.overbrace, words.underbrace]
    }

    private static func spatial(_ words: MathSpatialWords) -> [String] {
        words.digits + [words.point, words.comma, words.space, words.colon, words.semicolon,
                        words.column, words.alignment, words.fullWidth, words.carriesOrBorrows]
            + MathStackAlignment.allCases.map { words.alignments[$0] ?? "" }
            + CarryLocation.allCases.map { words.locations[$0] ?? "" }
            + ["updiagonalstrike", "downdiagonalstrike", "verticalstrike", "horizontalstrike"].map { words.strikes[$0] ?? "" }
            + LongDivision.allCases.map { words.frames[$0] ?? "" }
    }
}
