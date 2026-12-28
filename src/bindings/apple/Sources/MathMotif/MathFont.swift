import CMathMotif
import CoreGraphics
import CoreText
import Foundation

/// A math font as CoreText has it. The Rust core reads its MATH table.
///
/// Apple platforms ship STIX Two Math (SIL Open Font License 1.1): macOS in
/// `/System/Library/Fonts/Supplemental`, iOS among its Unicode-support fonts, which is also the
/// font WebKit's MathML uses there. It is not bundled. A font without a MATH table still lays
/// out, with the core's built-in constants and drawn stretchy operators.
struct MathFont {
    /// PostScript names tried in order when the caller names no font.
    static let defaultNames = ["STIXTwoMath-Regular", "STIXTwoMath", "LatinModernMath-Regular", "CambriaMath"]
    /// The last resort when no math font is installed: a serif text font.
    static let fallbackName = "TimesNewRomanPSMT"

    /// A setting of a variable font.
    struct Variation: Hashable {
        let tag: UInt32
        let value: CGFloat

        /// The settings that have an effect, the same for the same settings: in the order of their tags, with
        /// one zero, and without those that are not finite.
        static func effective(_ settings: [UInt32: CGFloat]) -> [Variation] {
            // To add zero makes a negative one positive.
            settings.isEmpty ? [] : Array(settings.filter { $0.value.isFinite }.map { Variation(tag: $0.key, value: $0.value + 0) }
                .sorted { $0.tag < $1.tag }.prefix(Int(MML_LIMIT_VARIATIONS)))
        }
    }

    /// The font at 1 point. CTFont is immutable and thread-safe.
    let base: CTFont

    /// The named font when it is installed (an exact PostScript-name match), else the platform's
    /// math font, else a serif fallback.
    static func named(_ name: String?, variations: [Variation] = []) -> MathFont {
        let candidates = (name.map { [$0] } ?? []) + defaultNames + [fallbackName]
        var chosen: CTFont?
        for candidate in candidates {
            let font = CTFontCreateWithName(candidate as CFString, 1, nil)
            if CTFontCopyPostScriptName(font) as String == candidate { chosen = font; break }
        }
        var base = chosen ?? CTFontCreateWithName(fallbackName as CFString, 1, nil)
        if !variations.isEmpty {
            let requested = Dictionary(uniqueKeysWithValues: variations.map { (NSNumber(value: $0.tag), NSNumber(value: Double($0.value))) })
            let descriptor = CTFontDescriptorCreateWithAttributes([kCTFontVariationAttribute: requested] as CFDictionary)
            base = CTFontCreateCopyWithAttributes(base, 1, nil, descriptor)
        }
        return MathFont(base: base)
    }
}
