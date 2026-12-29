import CMathMotif
import Foundation

extension RustCore {
    static func reading(of root: MathMLNode, locale: String, vocabularies: MathVocabularyCatalog, blanks: [String: String] = [:]) -> MathReading {
        checkInterface()
        let tree = tree(root)
        var language: OpaquePointer?, exceeded = MMLString()
        let arena = Arena()
        let words = blanks.map { MMLBlank(id: arena.string($0.key), words: arena.string($0.value)) }
        let text = withExtendedLifetime(arena) {
            with(locale) { mml_node_read_with_blanks(tree.node, $0, vocabularies.rust.catalog, words, words.count, &language, &exceeded) }
        }
        return MathReading(text: self.text(taking: text), language: self.text(taking: language),
                           exceededLimit: tree.exceeded ?? MathLimit(rawValue: string(exceeded)))
    }
}

/// Memory for strings that the core copies or only reads during a call.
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

/// A host's vocabularies as the core takes them. Its built-in ones are the core's own.
final class RustCatalog: Sendable {
    /// nil for the built-in ones alone.
    nonisolated(unsafe) let catalog: OpaquePointer?

    /// The core leaves out the vocabularies that are incomplete or whose tag is malformed.
    init(_ vocabularies: [any MathVocabulary.Type]) {
        guard !vocabularies.isEmpty else {
            catalog = nil
            return
        }
        RustCore.checkInterface()
        let arena = Arena()
        let entries = vocabularies.map { Self.vocabulary($0, arena) }
        catalog = withExtendedLifetime(arena) { mml_catalog_new(entries, entries.count) }
    }

    deinit { mml_catalog_free(catalog) }

    /// The tags that a catalog selects. nil is the built-in vocabularies alone.
    static func languages(of catalog: OpaquePointer?) -> [String] {
        RustCore.checkInterface()
        return (0..<mml_catalog_language_count(catalog)).map { RustCore.string(mml_catalog_language(catalog, $0)) }
    }

    /// The words of one vocabulary, for the core to call back.
    private final class Words {
        let words: any MathVocabulary.Type
        init(_ words: any MathVocabulary.Type) { self.words = words }
    }

    /// Every word of a vocabulary in the order of `MMLWord`, which `RustVocabulary` takes them back in, and
    /// a bit for each accent that is said before its base, from bit 0 for the first.
    static func words(of words: any MathVocabulary.Type) -> (all: [String], accentsBefore: UInt32) {
        let accents = accents(words.accents)
        let further = furtherAccents.map { words.accents[keyPath: $0] }
        var before: UInt32 = 0
        for (index, accent) in (accents + further).enumerated() {
            if case .before = accent { before |= 1 << UInt32(index) }
        }
        func name(_ accent: MathAccent) -> String {
            switch accent { case .after(let name), .before(let name): name }
        }
        let names = accents.map(name), furtherNames = further.map(name)
        let all = symbols(words.symbols) + names + spatial(words.spatial) + [words.endStack, words.line, words.blank, words.endLongDivision]
            + furtherSymbols.map { words.symbols[keyPath: $0] } + furtherNames
        precondition(all.count == Int(MML_WORD_COUNT.rawValue))
        return (all, before)
    }

    private static func vocabulary(_ words: any MathVocabulary.Type, _ arena: Arena) -> MMLVocabulary {
        let (all, before) = Self.words(of: words)
        let ordinals = words.ordinalRoots.map { MMLOrdinal(index: arena.string($0.key), name: arena.string($0.value)) }
        return MMLVocabulary(
            language: arena.string(words.language), words: arena.array(all.map(arena.string)), accents_before: before,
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
        case MML_PHRASE_EQUATION_LINE: words.equationLine(number)
        case MML_PHRASE_LABEL: words.label(parts[0])
        case MML_PHRASE_BINOMIAL: words.binomial(parts[0], parts[1], simple: flag)
        case MML_PHRASE_ABOVE: words.above(parts[0], parts[1], simple: flag)
        case MML_PHRASE_STRUCK: words.struck(parts[0], simple: flag)
        case MML_PHRASE_BOXED: words.boxed(parts[0], simple: flag)
        case MML_PHRASE_CASES: words.cases(parts[0], count: number, last: flag)
        case MML_PHRASE_CASE_LINE: words.caseLine(number)
        case MML_PHRASE_CONDITIONS: words.conditions(parts[0])
        case MML_PHRASE_QUANTITY: words.quantity(parts[0])
        case MML_PHRASE_WITH_ABOVE: words.withAbove(parts[0], parts[1])
        case MML_PHRASE_WITH_BELOW: words.withBelow(parts[0], parts[1])
        default: words.phrase(parts)
        }
    }

    /// The symbols and the accents that a vocabulary may leave without a name, in the order of `MMLWord`.
    static let furtherSymbols: [WritableKeyPath<MathSymbols, String> & Sendable] = [
        \.parallel, \.perpendicular, \.bottom, \.top, \.congruent, \.asymptoticallyEqual, \.muchLess, \.muchGreater,
        \.mapsTo, \.leftRightArrow, \.upArrow, \.downArrow, \.emptySet, \.setMinus, \.superset, \.supersetOrEqual,
        \.properSubset, \.circledPlus, \.circledTimes, \.composed, \.bigUnion, \.bigIntersection, \.directSum,
        \.coproduct, \.doubleIntegral, \.tripleIntegral, \.hBar, \.scriptL, \.realPart, \.imaginaryPart, \.aleph,
        \.angle, \.leftFloor, \.rightFloor, \.leftCeiling, \.rightCeiling, \.proves, \.models, \.therefore, \.because,
        \.dagger, \.precedes, \.succeeds, \.verticalEllipsis, \.diagonalEllipsis,
        \.exclamationMark]
    static let furtherAccents: [WritableKeyPath<MathAccents, MathAccent> & Sendable] = [
        \.acute, \.grave, \.ring, \.leftArrow, \.leftRightArrow]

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

/// The words of a built-in vocabulary, which the core has, and its phrases, which the core composes.
struct RustVocabulary: Sendable {
    let language: String
    let symbols: MathSymbols
    let accents: MathAccents
    let spatial: MathSpatialWords
    let ordinalRoots: [String: String]
    let endStack, line, blank, endLongDivision: String

    /// Each by its tag.
    static let builtIn = Dictionary(uniqueKeysWithValues: RustCatalog.languages(of: nil).map { ($0, RustVocabulary($0)) })

    private init(_ language: String) {
        var words = [MMLString](repeating: MMLString(), count: Int(MML_WORD_COUNT.rawValue)), before: UInt32 = 0
        let isKnown = RustCore.with(language) { mml_builtin_words($0, &words, &before) }
        precondition(isKnown, "the core has no words for \(language), which it lists")
        var ordinalRoots: [String: String] = [:]
        RustCore.with(language) { language in
            for index in 0... {
                let ordinal = mml_builtin_ordinal(language, index)
                if ordinal.index.length == 0 { break }
                ordinalRoots[RustCore.string(ordinal.index)] = RustCore.string(ordinal.name)
            }
        }
        self.init(language, words: words.map(RustCore.string), accentsBefore: before, ordinalRoots: ordinalRoots)
    }

    /// `words` are in the order of `MMLWord`. Bit 0 of `accentsBefore` is for the first accent, bit 1 for the next.
    init(_ language: String, words: [String], accentsBefore: UInt32, ordinalRoots: [String: String]) {
        precondition(words.count == Int(MML_WORD_COUNT.rawValue))
        self.language = language
        self.ordinalRoots = ordinalRoots
        // Arguments are evaluated in order, and the initializers have theirs in the order of `MMLWord`.
        var rest = words[...], bits = accentsBefore
        func word() -> String { rest.removeFirst() }
        func accent() -> MathAccent {
            defer { bits >>= 1 }
            return bits & 1 == 1 ? .before(word()) : .after(word())
        }
        func table<Key: CaseIterable & Hashable>(_: Key.Type) -> [Key: String] {
            Dictionary(uniqueKeysWithValues: Key.allCases.map { ($0, word()) })
        }
        var symbols = MathSymbols(
            plus: word(), minus: word(), plusOrMinus: word(), minusOrPlus: word(), times: word(), dividedBy: word(), slash: word(),
            equals: word(), notEqual: word(), less: word(), greater: word(), lessOrEqual: word(), greaterOrEqual: word(),
            approximately: word(), equivalent: word(), similar: word(), proportional: word(), rightArrow: word(), leftArrow: word(),
            implies: word(), ifAndOnlyIf: word(), element: word(), notElement: word(), subset: word(), subsetOrEqual: word(),
            union: word(), intersection: word(), sum: word(), product: word(), integral: word(), contourIntegral: word(),
            partial: word(), nabla: word(), squareRoot: word(), prime: word(), doublePrime: word(), factorial: word(), percent: word(),
            degrees: word(), infinity: word(), openParen: word(), closeParen: word(), openBracket: word(), closeBracket: word(),
            openBrace: word(), closeBrace: word(), verticalBar: word(), doubleVerticalBar: word(), openAngle: word(), closeAngle: word(),
            ellipsis: word(), forAll: word(), exists: word(), not: word(), and: word(), or: word())
        var accents = MathAccents(
            hat: accent(), tilde: accent(), bar: accent(), underbar: accent(), dot: accent(), doubleDot: accent(), vector: accent(),
            check: accent(), breve: accent(), overbrace: accent(), underbrace: accent())
        spatial = MathSpatialWords(
            digits: (0..<10).map { _ in word() }, point: word(), comma: word(), space: word(), colon: word(), semicolon: word(),
            column: word(), alignment: word(), fullWidth: word(), carriesOrBorrows: word(),
            alignments: table(MathStackAlignment.self), locations: table(CarryLocation.self),
            strikes: Dictionary(uniqueKeysWithValues: ["updiagonalstrike", "downdiagonalstrike", "verticalstrike", "horizontalstrike"].map { ($0, word()) }),
            frames: table(LongDivision.self))
        endStack = word()
        line = word()
        blank = word()
        endLongDivision = word()
        for path in RustCatalog.furtherSymbols { symbols[keyPath: path] = word() }
        for path in RustCatalog.furtherAccents { accents[keyPath: path] = accent() }
        (self.symbols, self.accents) = (symbols, accents)
    }

    func compose(_ phrase: MMLPhrase, _ parts: [String], number: Int, flag: Bool) -> String {
        let arena = Arena()
        return withExtendedLifetime(arena) {
            RustCore.text(taking: mml_builtin_compose(arena.string(language), phrase.rawValue, arena.array(parts.map(arena.string)), parts.count, Int64(number), flag))
        }
    }
}
