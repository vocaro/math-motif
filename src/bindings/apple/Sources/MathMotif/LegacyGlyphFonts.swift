import CoreText
import Foundation

/// Bounded lookup for the installed font that text or an mglyph asks for by name. CoreText may
/// substitute a missing name, so its actual name must match, in upper or lower case
/// as in CSS.
final class LegacyGlyphFonts {
    private var bases: [String: CTFont?] = [:]

    /// `name` is one font's name as the core hands it over: bounded, without the quotes or the space
    /// around it, and never a CSS list or an escaped CSS string.
    func font(name: String, bold: Bool, italic: Bool, size: CGFloat) -> CTFont? {
        var traits: CTFontSymbolicTraits = []
        if bold { traits.insert(.traitBold) }
        if italic { traits.insert(.traitItalic) }
        let base: CTFont?
        if let cached = bases[name] { base = cached }
        else {
            let candidate = CTFontCreateWithNameAndOptions(name as CFString, 1, nil, .preventAutoActivation)
            let matches = [CTFontCopyPostScriptName(candidate), CTFontCopyFullName(candidate), CTFontCopyFamilyName(candidate)]
                .contains { ($0 as String).lowercased() == name.lowercased() }
            base = matches ? candidate : nil
            if bases.count >= 128 { bases.removeAll(keepingCapacity: true) }
            bases.updateValue(base, forKey: name)
        }
        guard let base else { return nil }
        let sized = CTFontCreateCopyWithAttributes(base, size, nil, nil)
        guard !traits.isEmpty else { return sized }
        // An unavailable inherited face may be ignored (MathML 2, 3.2.9.2). Never leave the
        // requested family or synthesize a new glyph through Unicode style substitution.
        if let styled = CTFontCreateCopyWithSymbolicTraits(sized, size, nil, traits, traits),
           CTFontCopyFamilyName(styled) == CTFontCopyFamilyName(base) { return styled }
        return sized
    }
}
