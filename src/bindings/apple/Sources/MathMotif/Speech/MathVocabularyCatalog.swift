/// Immutable, per-call vocabulary selection. Custom entries precede the built-ins; the first
/// complete entry for a canonical tag wins. There is no mutable process-wide registration.
/// Composition providers are trusted code: keep generated output bounded by the spoken operands.
public struct MathVocabularyCatalog: Sendable {
    let rust: RustCatalog

    /// Actual voice tags of the selectable complete vocabularies, in registration order.
    public let languages: [String]

    public static let standard = MathVocabularyCatalog(vocabularies: [])

    /// Add complete language providers or explicit regional overrides. Invalid tags and incomplete
    /// terminology tables are ignored, allowing selection to fall back before the tree is read.
    /// Tags support language, optional script/region, and BCP 47 variants. Extensions are voice
    /// preferences, not independent vocabularies; they are stripped from requested locales.
    public init(vocabularies: [any MathVocabulary.Type]) {
        rust = RustCatalog(vocabularies)
        languages = RustCatalog.languages(of: rust.catalog)
    }
}
