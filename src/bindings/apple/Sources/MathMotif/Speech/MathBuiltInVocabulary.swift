import CMathMotif

/// A complete built-in vocabulary, selected by its `language`, which is one of
/// `MathReading.supportedLocales`. Its words and its phrases are the core's, so it reads as the core does
/// for that tag. A type with any other tag reads as English, as a locale without a vocabulary of its own does.
///
/// The package has a type for each built-in vocabulary, to be the `Base` of a `MathRegionalVocabulary`.
public protocol MathBuiltInVocabulary: MathVocabulary {}

/// English, and the reading of every locale without a vocabulary of its own.
public enum EnglishVocabulary: MathBuiltInVocabulary {
    public static let language = "en"
}

/// English with the British names of round, square and curly brackets.
public enum EnglishUnitedKingdomVocabulary: MathBuiltInVocabulary {
    public static let language = "en-GB"
}

/// French formula readings.
public enum FrenchVocabulary: MathBuiltInVocabulary {
    public static let language = "fr"
}

/// German formula readings.
public enum GermanVocabulary: MathBuiltInVocabulary {
    public static let language = "de"
}

/// Spanish formula readings.
public enum SpanishVocabulary: MathBuiltInVocabulary {
    public static let language = "es"
}

/// Italian formula readings.
public enum ItalianVocabulary: MathBuiltInVocabulary {
    public static let language = "it"
}

public extension MathBuiltInVocabulary {
    static var symbols: MathSymbols { core.symbols }
    static var accents: MathAccents { core.accents }
    static var spatial: MathSpatialWords { core.spatial }
    static var ordinalRoots: [String: String] { core.ordinalRoots }
    static func phrase(_ parts: [String]) -> String { compose(MML_PHRASE_JOIN, parts) }
    static func accent(_ accent: MathAccent, on base: String) -> String {
        switch accent {
        case .after(let name): compose(MML_PHRASE_ACCENT, [name, base])
        case .before(let name): compose(MML_PHRASE_ACCENT, [name, base], flag: true)
        }
    }
    static func column(_ number: Int) -> String { compose(MML_PHRASE_COLUMN, number: number) }
    static func alignment(_ alignment: MathStackAlignment) -> String {
        compose(MML_PHRASE_ALIGNMENT, [spatial.alignments[alignment] ?? ""], number: MathStackAlignment.allCases.firstIndex(of: alignment)!)
    }
    static func ordinalRoot(_ radicand: String, ordinal: String) -> String { compose(MML_PHRASE_ORDINAL_ROOT, [radicand, ordinal]) }
    static func fraction(_ numerator: String, _ denominator: String, simple: Bool) -> String {
        compose(MML_PHRASE_FRACTION, [numerator, denominator], flag: simple)
    }
    static func squared(_ base: String) -> String { compose(MML_PHRASE_SQUARED, [base]) }
    static func cubed(_ base: String) -> String { compose(MML_PHRASE_CUBED, [base]) }
    static func primed(_ base: String, count: Int) -> String { compose(MML_PHRASE_PRIMED, [base], number: count) }
    static func power(_ base: String, _ exponent: String, simple: Bool) -> String { compose(MML_PHRASE_POWER, [base, exponent], flag: simple) }
    static func subscripted(_ base: String, _ script: String) -> String { compose(MML_PHRASE_SUBSCRIPTED, [base, script]) }
    static func squareRoot(_ radicand: String, closed: Bool) -> String { compose(MML_PHRASE_SQUARE_ROOT, [radicand], flag: closed) }
    static func cubeRoot(_ radicand: String) -> String { compose(MML_PHRASE_CUBE_ROOT, [radicand]) }
    static func root(_ radicand: String, index: String) -> String { compose(MML_PHRASE_ROOT, [radicand, index]) }
    static func under(_ base: String, _ script: String) -> String { compose(MML_PHRASE_UNDER, [base, script]) }
    static func over(_ base: String, _ script: String) -> String { compose(MML_PHRASE_OVER, [base, script]) }
    static func limits(_ base: String, from lower: String, to upper: String) -> String { compose(MML_PHRASE_LIMITS, [base, lower, upper]) }
    static func script(_ script: String, position: MathScriptPosition, simple: Bool) -> String {
        // In the order of `MMLScriptPosition`.
        compose(MML_PHRASE_SCRIPT, [script], number: MathScriptPosition.allCases.firstIndex(of: position)!, flag: simple)
    }
    static func table(rows: Int) -> String { compose(MML_PHRASE_TABLE, number: rows) }
    static func row(_ number: Int) -> String { compose(MML_PHRASE_ROW, number: number) }
    static func stack(rows: Int) -> String { compose(MML_PHRASE_STACK, number: rows) }
    static var endStack: String { core.endStack }
    static var line: String { core.line }
    static func carries(_ carries: String) -> String { compose(MML_PHRASE_CARRIES, [carries]) }
    static var blank: String { core.blank }
    static func crossedOut(_ carry: String) -> String { compose(MML_PHRASE_CROSSED_OUT, [carry]) }
    static func longDivision(rows: Int) -> String { compose(MML_PHRASE_LONG_DIVISION, number: rows) }
    static func divisor(_ divisor: String) -> String { compose(MML_PHRASE_DIVISOR, [divisor]) }
    static func dividend(_ dividend: String) -> String { compose(MML_PHRASE_DIVIDEND, [dividend]) }
    static func result(_ result: String) -> String { compose(MML_PHRASE_RESULT, [result]) }
    static var endLongDivision: String { core.endLongDivision }
    static func equationLine(_ number: Int) -> String { compose(MML_PHRASE_EQUATION_LINE, number: number) }
    static func label(_ label: String) -> String { compose(MML_PHRASE_LABEL, [label]) }
    static func binomial(_ upper: String, _ lower: String, simple: Bool) -> String { compose(MML_PHRASE_BINOMIAL, [upper, lower], flag: simple) }
    static func above(_ upper: String, _ lower: String, simple: Bool) -> String { compose(MML_PHRASE_ABOVE, [upper, lower], flag: simple) }
    static func struck(_ content: String, simple: Bool) -> String { compose(MML_PHRASE_STRUCK, [content], flag: simple) }
    static func boxed(_ content: String, simple: Bool) -> String { compose(MML_PHRASE_BOXED, [content], flag: simple) }
    static func cases(_ cases: String, count: Int, last: Bool) -> String { compose(MML_PHRASE_CASES, [cases], number: count, flag: last) }
    static func caseLine(_ number: Int) -> String { compose(MML_PHRASE_CASE_LINE, number: number) }
    static func conditions(_ conditions: String) -> String { compose(MML_PHRASE_CONDITIONS, [conditions]) }
    static func quantity(_ base: String) -> String { compose(MML_PHRASE_QUANTITY, [base]) }
    static func withAbove(_ base: String, _ script: String) -> String { compose(MML_PHRASE_WITH_ABOVE, [base, script]) }
    static func withBelow(_ base: String, _ script: String) -> String { compose(MML_PHRASE_WITH_BELOW, [base, script]) }
}

extension MathBuiltInVocabulary {
    /// The core always has English: it is the reading of every locale without a vocabulary of its own.
    private static var english: RustVocabulary { RustVocabulary.builtIn["en"]! }

    private static var core: RustVocabulary {
        RustVocabulary.builtIn[language] ?? english
    }

    private static func compose(_ phrase: MMLPhrase, _ parts: [String] = [], number: Int = 0, flag: Bool = false) -> String {
        core.compose(phrase, parts, number: number, flag: flag)
    }
}
