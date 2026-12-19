import CoreGraphics
import CoreText
import Foundation
@testable import MathMLMotif

/// The MathConstants of a font's MATH table in ems, read here from the font's bytes so that the tests do not
/// take them from the engine they test. Device and variation adjustments are left out. A font without the
/// table has the values the layout falls back on.
struct FontConstants {
    var scriptPercentScaleDown: CGFloat = 70
    var scriptScriptPercentScaleDown: CGFloat = 50
    var delimitedSubFormulaMinHeight: CGFloat = 1.3
    var displayOperatorMinHeight: CGFloat = 1.3
    var mathLeading: CGFloat = 0.154
    var axisHeight: CGFloat = 0.25
    var accentBaseHeight: CGFloat = 0.45
    var flattenedAccentBaseHeight: CGFloat = 0.664
    var subscriptShiftDown: CGFloat = 0.247
    var subscriptTopMax: CGFloat = 0.344
    var subscriptBaselineDropMin: CGFloat = 0.2
    var superscriptShiftUp: CGFloat = 0.363
    var superscriptShiftUpCramped: CGFloat = 0.289
    var superscriptBottomMin: CGFloat = 0.108
    var superscriptBaselineDropMax: CGFloat = 0.25
    var subSuperscriptGapMin: CGFloat = 0.16
    var superscriptBottomMaxWithSubscript: CGFloat = 0.344
    var spaceAfterScript: CGFloat = 0.056
    var upperLimitGapMin: CGFloat = 0.2
    var upperLimitBaselineRiseMin: CGFloat = 0.111
    var lowerLimitGapMin: CGFloat = 0.167
    var lowerLimitBaselineDropMin: CGFloat = 0.6
    var stackTopShiftUp: CGFloat = 0.444
    var stackTopDisplayStyleShiftUp: CGFloat = 0.677
    var stackBottomShiftDown: CGFloat = 0.345
    var stackBottomDisplayStyleShiftDown: CGFloat = 0.686
    var stackGapMin: CGFloat = 0.12
    var stackDisplayStyleGapMin: CGFloat = 0.28
    var stretchStackTopShiftUp: CGFloat = 0.111
    var stretchStackBottomShiftDown: CGFloat = 0.6
    var stretchStackGapAboveMin: CGFloat = 0.2
    var stretchStackGapBelowMin: CGFloat = 0.167
    var fractionNumeratorShiftUp: CGFloat = 0.394
    var fractionNumeratorDisplayStyleShiftUp: CGFloat = 0.677
    var fractionDenominatorShiftDown: CGFloat = 0.345
    var fractionDenominatorDisplayStyleShiftDown: CGFloat = 0.686
    var fractionNumeratorGapMin: CGFloat = 0.04
    var fractionNumDisplayStyleGapMin: CGFloat = 0.12
    var fractionRuleThickness: CGFloat = 0.04
    var fractionDenominatorGapMin: CGFloat = 0.04
    var fractionDenomDisplayStyleGapMin: CGFloat = 0.12
    var skewedFractionHorizontalGap: CGFloat = 0.35
    var skewedFractionVerticalGap: CGFloat = 0.096
    var overbarVerticalGap: CGFloat = 0.12
    var overbarRuleThickness: CGFloat = 0.04
    var overbarExtraAscender: CGFloat = 0.04
    var underbarVerticalGap: CGFloat = 0.12
    var underbarRuleThickness: CGFloat = 0.04
    var underbarExtraDescender: CGFloat = 0.04
    var radicalVerticalGap: CGFloat = 0.05
    var radicalDisplayStyleVerticalGap: CGFloat = 0.148
    var radicalRuleThickness: CGFloat = 0.04
    var radicalExtraAscender: CGFloat = 0.04
    var radicalKernBeforeDegree: CGFloat = 0.278
    var radicalKernAfterDegree: CGFloat = -0.556
    var radicalDegreeBottomRaisePercent: CGFloat = 60

    /// The MathValueRecords in table order, after the four leading integer fields.
    private static var records: [WritableKeyPath<FontConstants, CGFloat>] { [
        \.mathLeading, \.axisHeight, \.accentBaseHeight, \.flattenedAccentBaseHeight,
        \.subscriptShiftDown, \.subscriptTopMax, \.subscriptBaselineDropMin, \.superscriptShiftUp,
        \.superscriptShiftUpCramped, \.superscriptBottomMin, \.superscriptBaselineDropMax,
        \.subSuperscriptGapMin, \.superscriptBottomMaxWithSubscript, \.spaceAfterScript,
        \.upperLimitGapMin, \.upperLimitBaselineRiseMin, \.lowerLimitGapMin, \.lowerLimitBaselineDropMin,
        \.stackTopShiftUp, \.stackTopDisplayStyleShiftUp, \.stackBottomShiftDown,
        \.stackBottomDisplayStyleShiftDown, \.stackGapMin, \.stackDisplayStyleGapMin,
        \.stretchStackTopShiftUp, \.stretchStackBottomShiftDown, \.stretchStackGapAboveMin,
        \.stretchStackGapBelowMin, \.fractionNumeratorShiftUp, \.fractionNumeratorDisplayStyleShiftUp,
        \.fractionDenominatorShiftDown, \.fractionDenominatorDisplayStyleShiftDown,
        \.fractionNumeratorGapMin, \.fractionNumDisplayStyleGapMin, \.fractionRuleThickness,
        \.fractionDenominatorGapMin, \.fractionDenomDisplayStyleGapMin, \.skewedFractionHorizontalGap,
        \.skewedFractionVerticalGap, \.overbarVerticalGap, \.overbarRuleThickness, \.overbarExtraAscender,
        \.underbarVerticalGap, \.underbarRuleThickness, \.underbarExtraDescender, \.radicalVerticalGap,
        \.radicalDisplayStyleVerticalGap, \.radicalRuleThickness, \.radicalExtraAscender,
        \.radicalKernBeforeDegree, \.radicalKernAfterDegree,
    ] }

    /// The constants of the font that `MathStyle.fontName` selects.
    static func named(_ name: String?) -> FontConstants { FontConstants(MathFont.named(name).base) }

    init(_ font: CTFont) {
        guard let table = CTFontCopyTable(font, CTFontTableTag(kCTFontTableMATH), []).map({ [UInt8]($0 as Data) }) else { return }
        let units = CGFloat(CTFontGetUnitsPerEm(font))
        func unsigned(_ offset: Int) -> Int { Int(table[offset]) << 8 | Int(table[offset + 1]) }
        func signed(_ offset: Int) -> CGFloat { CGFloat(Int16(truncatingIfNeeded: unsigned(offset))) }
        let start = unsigned(4)
        scriptPercentScaleDown = signed(start); scriptScriptPercentScaleDown = signed(start + 2)
        delimitedSubFormulaMinHeight = CGFloat(unsigned(start + 4)) / units
        displayOperatorMinHeight = CGFloat(unsigned(start + 6)) / units
        for (index, field) in Self.records.enumerated() { self[keyPath: field] = signed(start + 8 + 4 * index) / units }
        radicalDegreeBottomRaisePercent = signed(start + 8 + 4 * Self.records.count)
    }
}

/// The color a formula draws for a `mathcolor` of this name.
func namedColor(_ name: String) -> CGColor {
    let parts: (CGFloat, CGFloat, CGFloat) = switch name {
    case "red": (1, 0, 0)
    case "green": (0, 128.0 / 255, 0)
    case "lime": (0, 1, 0)
    case "blue": (0, 0, 1)
    case "yellow": (1, 1, 0)
    default: preconditionFailure("no color named \(name)")
    }
    return CGColor(srgbRed: parts.0, green: parts.1, blue: parts.2, alpha: 1)
}
