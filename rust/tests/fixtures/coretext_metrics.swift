// Records CoreText's metrics for fonts, as the oracle for the Rust face tests.
//
// Usage, from the checkout root under Queuekeeper:
//   qk admit -- swift rust/tests/fixtures/coretext_metrics.swift > rust/tests/fixtures/coretext-metrics.json
//
// Every value is in design units: each font is measured at a size equal to its units per em.
// Fonts are the WPT and project test fonts in Tests/MathMLMotifTests/ExternalFixtures/fonts,
// plus the system's STIX Two Math when it is installed. Only measurements are recorded, never
// font data. A variable font is also measured at the maximum of each axis.

import CoreText
import Foundation

let fontDirectory = URL(fileURLWithPath: "Tests/MathMLMotifTests/ExternalFixtures/fonts")
let system = URL(fileURLWithPath: "/System/Library/Fonts/Supplemental/STIXTwoMath.otf")
let sample = Array("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+=−×÷()[]{}|/∑∏∫∮√∞∂∇αβγπΣΩ→←↑↓⟨⟩‖𝑥𝑦𝐀ℝ")

func measure(_ font: CTFont, file: String, variation: [String: Double]) -> [String: Any] {
    let units = CGFloat(CTFontGetUnitsPerEm(font))
    var characters: [[String: Any]] = []
    var glyphs: Set<CGGlyph> = []
    for character in sample {
        let utf16 = Array(String(character).utf16)
        var found = [CGGlyph](repeating: 0, count: utf16.count)
        guard CTFontGetGlyphsForCharacters(font, utf16, &found, utf16.count), found[0] != 0 else { continue }
        characters.append(["scalar": Int(character.unicodeScalars.first!.value), "glyph": Int(found[0])])
        glyphs.insert(found[0])
    }
    let count = CTFontGetGlyphCount(font)
    for glyph in 0..<min(count, 64) { glyphs.insert(CGGlyph(glyph)) }
    var metrics: [[String: Any]] = []
    for glyph in glyphs.sorted() {
        var g = glyph
        var advance = CGSize.zero
        CTFontGetAdvancesForGlyphs(font, .horizontal, &g, &advance, 1)
        let bounds = CTFontGetBoundingRectsForGlyphs(font, .horizontal, &g, nil, 1)
        metrics.append(["glyph": Int(glyph), "advance": advance.width,
                        "ink": bounds.isNull ? [0, 0, 0, 0] : [bounds.minX, bounds.minY, bounds.width, bounds.height]])
    }
    return ["file": file, "postScriptName": CTFontCopyPostScriptName(font) as String,
            "variation": variation, "unitsPerEm": units, "ascent": CTFontGetAscent(font),
            "descent": CTFontGetDescent(font), "xHeight": CTFontGetXHeight(font),
            "characters": characters, "glyphs": metrics]
}

var files = (try FileManager.default.contentsOfDirectory(at: fontDirectory, includingPropertiesForKeys: nil))
    .filter { ["otf", "ttf"].contains($0.pathExtension) }
    .sorted { $0.lastPathComponent < $1.lastPathComponent }
if FileManager.default.fileExists(atPath: system.path) { files.append(system) }

var results: [[String: Any]] = []
for url in files {
    guard let data = try? Data(contentsOf: url),
          let descriptor = CTFontManagerCreateFontDescriptorFromData(data as CFData) else { continue }
    let base = CTFontCreateWithFontDescriptor(descriptor, 1, nil)
    let units = CGFloat(CTFontGetUnitsPerEm(base))
    let file = url.deletingLastPathComponent() == system.deletingLastPathComponent()
        ? "system:" + url.lastPathComponent : url.lastPathComponent
    results.append(measure(CTFontCreateWithFontDescriptor(descriptor, units, nil), file: file, variation: [:]))
    let axes = CTFontCopyVariationAxes(base) as? [[CFString: Any]] ?? []
    guard !axes.isEmpty else { continue }
    var requested: [NSNumber: NSNumber] = [:]
    var variation: [String: Double] = [:]
    for axis in axes {
        guard let identifier = axis[kCTFontVariationAxisIdentifierKey] as? NSNumber,
              let maximum = axis[kCTFontVariationAxisMaximumValueKey] as? NSNumber else { continue }
        requested[identifier] = maximum
        let tag = identifier.uint32Value
        let name = String(bytes: [24, 16, 8, 0].map { UInt8((tag >> $0) & 0xFF) }, encoding: .ascii) ?? "????"
        variation[name] = maximum.doubleValue
    }
    let varied = CTFontDescriptorCreateCopyWithAttributes(descriptor,
        [kCTFontVariationAttribute: requested] as CFDictionary)
    results.append(measure(CTFontCreateWithFontDescriptor(varied, units, nil), file: file, variation: variation))
}

let output = try JSONSerialization.data(withJSONObject: [
    "generator": "rust/tests/fixtures/coretext_metrics.swift",
    "os": ProcessInfo.processInfo.operatingSystemVersionString,
    "fonts": results,
], options: [.prettyPrinted, .sortedKeys])
FileHandle.standardOutput.write(output)
FileHandle.standardOutput.write(Data("\n".utf8))
