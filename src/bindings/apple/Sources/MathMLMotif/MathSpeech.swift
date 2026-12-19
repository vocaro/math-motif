import Foundation

/// A spoken reading of a formula and the language it is written in.
public struct MathReading: Equatable, Sendable {
    public var text: String
    /// Actual selected BCP 47 vocabulary tag, including a supported region/script/variant.
    /// Unsupported locales use the base language or a whole-reading English fallback ("en").
    /// Literal author text may use a different language; it is never translated.
    public var language: String
    public init(text: String, language: String) { self.text = text; self.language = language }

    /// The original built-in base languages, as BCP 47 tags. See `supportedLocales` for variants.
    public static let languages: [String] = vocabularies.map { $0.language }

    /// All built-in language and variant tags. `languages` retains the original base-language list.
    public static var supportedLocales: [String] { MathVocabularyCatalog.standard.languages }

    static let vocabularies: [any MathVocabulary.Type] = [
        EnglishVocabulary.self, FrenchVocabulary.self, GermanVocabulary.self, SpanishVocabulary.self,
        ItalianVocabulary.self,
    ]
}

extension MathMLNode {
    /// An English, spoken-style reading of the formula for assistive technologies when the
    /// markup has no `alttext`: "x squared plus 1", "start fraction a over b end fraction".
    /// Bounded like layout; content past the bounds is left out.
    public var accessibilityDescription: String {
        return RustCore.reading(of: self, locale: "en", vocabularies: .standard).text
    }

    /// Select a supported variant, then its base language, then English for the entire reading.
    /// `language` identifies the vocabulary actually used, so a host can select a matching voice.
    public func accessibilityDescription(locale: Locale) -> MathReading {
        accessibilityDescription(locale: locale, vocabularies: .standard)
    }

    /// Read with additional complete vocabularies or explicit regional overrides. Selection happens
    /// once before traversal; missing terminology never inserts another language into the reading.
    public func accessibilityDescription(locale: Locale, vocabularies: MathVocabularyCatalog) -> MathReading {
        return RustCore.reading(of: self, locale: locale.identifier, vocabularies: vocabularies)
    }
}

