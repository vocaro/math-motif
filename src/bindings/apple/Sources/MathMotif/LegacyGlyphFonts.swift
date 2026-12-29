import CoreText
import Foundation

/// The installed font that text or an `mglyph` asks for by name, by the rule of `MMLFallback.face_named` in the C
/// header. CoreText finds the fonts, and the choice among a family's faces is that of the core's `font/named.rs`:
/// CoreText's own, for a style that a family lacks, may be another weight or an instance that it makes up.
enum LegacyGlyphFonts {
    /// What tells a face of a family from the others.
    struct FaceStyle: Equatable {
        /// From 1 to 1000, as CSS numbers weights.
        let weight: Double
        /// In percent of the normal width.
        let width: Double
        let isItalic: Bool

        var isBold: Bool { weight >= 600 }
    }

    /// The font at 1 point. `name` is one font's name as the core hands it over: bounded, without the quotes or
    /// the space around it, and never a CSS list or an escaped CSS string.
    static func font(name: String, bold: Bool, italic: Bool) -> CTFont? {
        // CoreText answers with another font for a name that it does not know.
        var found = CTFontCreateWithNameAndOptions(name as CFString, 1, nil, .preventAutoActivation)
        // iOS knows a full name in the font's own upper and lower case alone.
        if !isNamed(found, name), let named = face(fullName: name) { found = named }
        let isOne = isSame(CTFontCopyPostScriptName(found) as String, name) || isSame(CTFontCopyFullName(found) as String, name) || has(found, name, [4, 6])
        guard isOne || isSame(CTFontCopyFamilyName(found) as String, name) || has(found, name, [1, 16]) else { return nil }
        if isOne && !bold && !italic { return found }
        let family = faces(of: CTFontCopyFamilyName(found))
        let styles = family.map(style)
        let plain = isOne ? nil : plainest(styles).map { family[$0] }
        let named = plain ?? CTFontCopyFontDescriptor(found)
        let chosen = styled(styles, named: style(named), bold: bold, italic: italic).map { family[$0] } ?? plain
        return chosen.map { CTFontCreateWithFontDescriptor($0, 1, nil) } ?? found
    }

    /// Whether two names are the same in upper or lower case, as CSS compares them.
    private static func isSame(_ name: String, _ other: String) -> Bool { name.lowercased() == other.lowercased() }

    /// The font with this full name, which starts with its family's: "Helvetica Neue" of "helvetica neue bold".
    private static func face(fullName name: String) -> CTFont? {
        var words = name.split(separator: " ", maxSplits: 8)
        while words.count > 1 {
            words.removeLast()
            let family = words.joined(separator: " ")
            let found = CTFontCopyFamilyName(CTFontCreateWithNameAndOptions(family as CFString, 1, nil, .preventAutoActivation))
            guard isSame(found as String, family) else { continue }
            let fonts = faces(of: found).lazy.map { CTFontCreateWithFontDescriptor($0, 1, nil) }
            if let font = fonts.first(where: { isSame(CTFontCopyFullName($0) as String, name) }) { return font }
        }
        return nil
    }

    /// Whether `name` is the font's own PostScript, full or family name, as CoreText gives them.
    private static func isNamed(_ font: CTFont, _ name: String) -> Bool {
        [CTFontCopyPostScriptName(font), CTFontCopyFullName(font), CTFontCopyFamilyName(font)].contains { isSame($0 as String, name) }
    }

    private static func faces(of family: CFString) -> [CTFontDescriptor] {
        let wanted = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: family] as CFDictionary)
        return CTFontDescriptorCreateMatchingFontDescriptors(wanted, [kCTFontFamilyNameAttribute as String] as NSSet) as? [CTFontDescriptor] ?? []
    }

    private static func style(_ face: CTFontDescriptor) -> FaceStyle {
        let traits = CTFontDescriptorCopyAttribute(face, kCTFontTraitsAttribute) as? [CFString: Any] ?? [:]
        func number(_ trait: CFString) -> NSNumber { traits[trait] as? NSNumber ?? 0 }
        return FaceStyle(weight: weight(number(kCTFontWeightTrait).doubleValue), width: 100 + 100 * number(kCTFontWidthTrait).doubleValue,
                         isItalic: CTFontSymbolicTraits(rawValue: number(kCTFontSymbolicTrait).uint32Value).contains(.traitItalic))
    }

    /// CoreText's weight, from -1 to 1, as CSS numbers it: by those that AppKit and UIKit name.
    static func weight(_ trait: Double) -> Double {
        let named = [(-0.8, 100.0), (-0.6, 200), (-0.4, 300), (0, 400), (0.23, 500), (0.3, 600), (0.4, 700), (0.56, 800), (0.62, 900)]
        for (lower, upper) in zip(named, named.dropFirst()) where trait <= upper.0 {
            // To a whole number, so that a weight CoreText rounds is the one it stands for.
            return max(100, (lower.1 + (trait - lower.0) / (upper.0 - lower.0) * 100).rounded())
        }
        return 900
    }

    /// Whether the font has `name` in any language, as a name of one of these kinds: the numbers that OpenType's
    /// `name` table has for them.
    private static func has(_ font: CTFont, _ name: String, _ kinds: Set<Int>) -> Bool {
        guard let table = CTFontCopyTable(font, CTFontTableTag(kCTFontTableName), []) as Data? else { return false }
        let bytes = [UInt8](table)
        func number(_ place: Int) -> Int { place + 2 <= bytes.count ? Int(bytes[place]) << 8 | Int(bytes[place + 1]) : 0 }
        return (0..<number(2)).contains { index in
            let record = 6 + 12 * index, start = number(4) + number(record + 10), length = number(record + 8)
            // Unicode's and Windows' names are UTF-16. CoreText answers with the Macintosh's, which are English.
            guard [0, 3].contains(number(record)), kinds.contains(number(record + 6)), start + length <= bytes.count else { return false }
            return isSame(String(decoding: stride(from: start, to: start + length - 1, by: 2).map { UInt16(number($0)) }, as: UTF16.self), name)
        }
    }

    /// Of the faces that have a family's name, the one that the name alone stands for: of normal width, upright
    /// and of regular weight, or the nearest to that, in this order. The first of equals.
    static func plainest(_ faces: [FaceStyle]) -> Int? {
        func order(_ face: FaceStyle) -> (Double, Int, Double) { (abs(face.width - 100), face.isItalic ? 1 : 0, abs(face.weight - 400)) }
        return faces.indices.min { order(faces[$0]) < order(faces[$1]) }
    }

    /// The face of `family` that has the styles asked for and is otherwise as `named` is: as wide, and bold or
    /// italic if `named` is. nil when `named` is to be used: it has the styles, or no face has them all.
    static func styled(_ family: [FaceStyle], named: FaceStyle, bold: Bool, italic: Bool) -> Int? {
        guard bold && !named.isBold || italic && !named.isItalic else { return nil }
        let weight = bold && !named.isBold ? 700 : named.weight
        // Of two as near, the lighter.
        func order(_ face: FaceStyle) -> (Double, Double) { (abs(face.weight - weight), face.weight) }
        return family.indices
            .filter { family[$0].width == named.width && family[$0].isItalic == (italic || named.isItalic) && (family[$0].isBold || !(bold || named.isBold)) }
            .min { order(family[$0]) < order(family[$1]) }
    }
}
