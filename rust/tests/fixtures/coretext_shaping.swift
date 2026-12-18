// Records how CoreText shapes text, as the oracle for the Rust shaping tests.
//
// Usage, from the checkout root under Queuekeeper:
//   scripts/fetch-test-fonts.sh /tmp/fonts
//   MATHML_FONT_DIRECTORY=/tmp/fonts qk admit -- swift rust/tests/fixtures/coretext_shaping.swift > rust/tests/fixtures/coretext-shaping.json
//
// A `system:` font is the file of that name in MATHML_FONT_DIRECTORY, which must hold the fonts that
// scripts/fetch-test-fonts.sh fetches: the Noto fonts are not on macOS, and the STIX Two fonts there are the same.
//
// Each case is shaped as the Swift engine shapes a token: one CTLine of an attributed string
// with the font, and with a base writing direction unless it is natural. A script level adds
// the OpenType `ssty` feature, as `MathFont.font(size:scriptLevel:)` does. Fonts are measured at
// a size equal to their units per em, so positions are in design units. Characters the font
// lacks come from CoreText's fallback cascade; each run records its font's PostScript name.
// Only measurements are recorded, never font data.

import CoreText
import Foundation

let projectFonts = "Tests/MathMLMotifTests/ExternalFixtures/fonts/"

struct Case {
    let font: String
    let text: String
    let direction: String
    var scriptLevel = 0
}

let stix = "system:Supplemental/STIXTwoMath.otf"
let stixText = "system:Supplemental/STIXTwoText.ttf"
let cases: [Case] = [
    Case(font: stix, text: "x+y=z", direction: "natural"),
    Case(font: stix, text: "sin(x)", direction: "natural"),
    Case(font: stix, text: "AVATAR To", direction: "natural"),
    Case(font: stix, text: "∑∫∂∇√∞", direction: "natural"),
    Case(font: stix, text: "𝑥𝑦𝐀ℝ𝔉𝒜", direction: "natural"),
    Case(font: stix, text: "αβγ ΣΩ", direction: "natural"),
    Case(font: stix, text: "x̂ā", direction: "natural"),
    Case(font: stix, text: "0123456789", direction: "natural"),
    Case(font: stix, text: "x′y″", direction: "natural"),
    Case(font: stix, text: "x′y″", direction: "natural", scriptLevel: 1),
    Case(font: stix, text: "x′y″", direction: "natural", scriptLevel: 2),
    Case(font: stix, text: "𝑥+1", direction: "rtl"),
    Case(font: stix, text: "(a<b)", direction: "rtl"),
    Case(font: stix, text: "a 数 b", direction: "natural"),
    Case(font: stixText, text: "office affine fly", direction: "natural"),
    Case(font: stixText, text: "Wave, Today.", direction: "ltr"),
    Case(font: projectFonts + "MathMLBidiTest.ttf", text: "AB+(12)", direction: "natural"),
    Case(font: projectFonts + "MathMLBidiTest.ttf", text: "AB+(12)", direction: "rtl"),
    Case(font: projectFonts + "Ahem.ttf", text: "Xp É", direction: "natural"),
    Case(font: "system:NotoSansArabic-Regular.ttf", text: "سلام عليكم", direction: "natural"),
    Case(font: "system:NotoSansArabic-Regular.ttf", text: "س = ١٢٣ + ص", direction: "rtl"),
    Case(font: "system:NotoSansHebrew-Regular.ttf", text: "אבג abc 123", direction: "natural"),
    Case(font: "system:NotoSansHebrew-Regular.ttf", text: "abc אבג 123", direction: "ltr"),
    Case(font: "system:NotoSansHebrew-Regular.ttf", text: "abc אבג 123", direction: "rtl"),
]

func url(_ font: String) -> URL {
    if let name = font.split(separator: ":", maxSplits: 1).dropFirst().first, font.hasPrefix("system:") {
        if let directory = ProcessInfo.processInfo.environment["MATHML_FONT_DIRECTORY"] {
            return URL(fileURLWithPath: directory).appendingPathComponent(String(name.split(separator: "/").last!))
        }
        return URL(fileURLWithPath: "/System/Library/Fonts/" + name)
    }
    return URL(fileURLWithPath: font)
}

func shape(_ item: Case) -> [String: Any]? {
    guard let data = try? Data(contentsOf: url(item.font)),
          let descriptors = CTFontManagerCreateFontDescriptorsFromData(data as CFData) as? [CTFontDescriptor],
          let descriptor = descriptors.first else { return nil }
    let probe = CTFontCreateWithFontDescriptor(descriptor, 1, nil)
    let units = CGFloat(CTFontGetUnitsPerEm(probe))
    var font = CTFontCreateWithFontDescriptor(descriptor, units, nil)
    if item.scriptLevel > 0 {
        let feature: [CFString: Any] = [kCTFontOpenTypeFeatureTag: "ssty", kCTFontOpenTypeFeatureValue: item.scriptLevel]
        let features = CTFontDescriptorCreateWithAttributes([kCTFontFeatureSettingsAttribute: [feature]] as CFDictionary)
        font = CTFontCreateCopyWithAttributes(font, units, nil, features)
    }
    var attributes: [CFString: Any] = [kCTFontAttributeName: font]
    if item.direction != "natural" {
        var direction: CTWritingDirection = item.direction == "rtl" ? .rightToLeft : .leftToRight
        let paragraph = withUnsafePointer(to: &direction) { pointer in
            var setting = CTParagraphStyleSetting(spec: .baseWritingDirection,
                                                  valueSize: MemoryLayout<CTWritingDirection>.size, value: pointer)
            return CTParagraphStyleCreate(&setting, 1)
        }
        attributes[kCTParagraphStyleAttributeName] = paragraph
    }
    let string = CFAttributedStringCreate(nil, item.text as CFString, attributes as CFDictionary)!
    let line = CTLineCreateWithAttributedString(string)
    var runs: [[String: Any]] = []
    let lineRuns = CTLineGetGlyphRuns(line) as! [CTRun]
    for run in lineRuns {
        let count = CTRunGetGlyphCount(run)
        guard count > 0 else { continue }
        var glyphs = [CGGlyph](repeating: 0, count: count)
        var positions = [CGPoint](repeating: .zero, count: count)
        var indices = [CFIndex](repeating: 0, count: count)
        CTRunGetGlyphs(run, CFRange(), &glyphs)
        CTRunGetPositions(run, CFRange(), &positions)
        CTRunGetStringIndices(run, CFRange(), &indices)
        let runAttributes = CTRunGetAttributes(run) as NSDictionary
        let runFont = runAttributes[kCTFontAttributeName] as! CTFont
        let range = CTRunGetStringRange(run)
        runs.append(["font": CTFontCopyPostScriptName(runFont) as String,
                     "rightToLeft": CTRunGetStatus(run).contains(.rightToLeft),
                     "range": [range.location, range.length],
                     "glyphs": glyphs.map { Int($0) },
                     "positions": positions.map { [$0.x, $0.y] },
                     "indices": indices,
                     "width": CTRunGetTypographicBounds(run, CFRange(), nil, nil, nil)])
    }
    // A variable font's descriptor from data is one of its named instances, not its default.
    var variation: [String: Double] = [:]
    for (key, value) in (CTFontCopyVariation(font) as? [NSNumber: NSNumber]) ?? [:] {
        let tag = key.uint32Value
        let name = String(bytes: [24, 16, 8, 0].map { UInt8((tag >> $0) & 0xFF) }, encoding: .ascii) ?? "????"
        variation[name] = value.doubleValue
    }
    return ["font": item.font, "text": item.text, "variation": variation, "direction": item.direction, "scriptLevel": item.scriptLevel,
            "unitsPerEm": units, "postScriptName": CTFontCopyPostScriptName(font) as String,
            "width": CTLineGetTypographicBounds(line, nil, nil, nil), "runs": runs]
}

let output = try JSONSerialization.data(withJSONObject: [
    "generator": "rust/tests/fixtures/coretext_shaping.swift",
    "os": ProcessInfo.processInfo.operatingSystemVersionString,
    "cases": cases.compactMap(shape),
], options: [.prettyPrinted, .sortedKeys])
FileHandle.standardOutput.write(output)
FileHandle.standardOutput.write(Data("\n".utf8))
