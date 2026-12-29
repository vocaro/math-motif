#if os(macOS)
import CoreGraphics
import CoreText
import CryptoKit
import Foundation
import MathMotif
import Testing

/// The recorded outcomes of W3C's MathML test suite. The suite's files are fetched, not bundled,
/// so measuring the formulas needs a fetched copy; see "W3C MathML test suite" in the developer
/// guide. `MATHML_W3C_SUITE` names the copy, `MATHML_REQUIRE_W3C_SUITE=1` fails without one, and
/// `MATHML_W3C_SUITE_RECORD` writes what each formula measures to a file. The tests for Content MathML
/// have pins and a copy of their own, and variables with `W3C_CONTENT_SUITE` in the name.
@Suite(.timeLimit(.minutes(10))) struct W3CSuiteTests {
    /// Which of the suite's tests: those for Presentation MathML and its topics, or for Content MathML.
    enum Part: String, CaseIterable {
        case presentation, content
        var name: String { self == .content ? "w3c-content" : "w3c-suite" }
        var variable: String { self == .content ? "W3C_CONTENT_SUITE" : "W3C_SUITE" }
        var cache: String { self == .content ? "w3c-mathml-content-suite" : "w3c-mathml-suite" }
        var pins: URL {
            URL(fileURLWithPath: #filePath)
                .appendingPathComponent("../../../tools/externalvalidation/\(name)-pins.json").standardized
        }
    }
    struct Observed: Codable, Equatable {
        var width: Double?
        var ascent: Double?
        var descent: Double?
        /// A digest of the drawn bitmap, which holds on the recorded OS version only: system fonts change.
        var picture: String?
        var error: String?
    }
    private struct Outcome: Decodable {
        let outcome: String
        let judged: String
        let note: String?
        let issue: String?
        let observed: Observed?
    }
    private struct Outcomes: Decodable {
        let os: String
        let cases: [String: Outcome]
    }
    private struct Pins: Decodable {
        let tests: [String]
        let files: [String: String]
    }
    private struct Manifest: Decodable {
        struct Case: Decodable {
            let id: String
            let markup: String
            let maximumWidth: CGFloat?
            /// The path of one of `fonts`; the system's STIX Two Math without it.
            let font: String?
        }
        struct Font: Decodable { let path: String; let postScriptName: String; let sha256: String }
        struct Image: Decodable { let width: CGFloat; let height: CGFloat }
        let cases: [Case]
        let images: [String: Image]?
        let fonts: [Font]?
        let pinsSHA256: String
    }

    private func outcomes(_ part: Part) throws -> Outcomes {
        let file = try #require(Bundle.module.url(forResource: "\(part.name)-outcomes", withExtension: "json",
                                                  subdirectory: "fixtures/w3c-suite"))
        return try JSONDecoder().decode(Outcomes.self, from: Data(contentsOf: file))
    }

    private static func identifier(_ test: String) -> String {
        test.replacingOccurrences(of: "/", with: "__")
            .replacingOccurrences(of: "[^A-Za-z0-9_-]", with: "-", options: .regularExpression)
    }

    @Test(arguments: Part.allCases) @MainActor func everyPinnedTestHasAnOutcome(_ part: Part) throws {
        let outcomes = try outcomes(part)
        let pins = try JSONDecoder().decode(Pins.self, from: Data(contentsOf: part.pins))
        #expect(Set(outcomes.cases.keys) == Set(pins.tests))
        for (name, entry) in outcomes.cases {
            #expect(["correct", "gap", "out-of-scope"].contains(entry.outcome), "\(name)")
            #expect(["looked", "automatic", "not judged"].contains(entry.judged), "\(name)")
            #expect(entry.outcome != "correct" || entry.judged != "not judged", "\(name) is correct but not judged")
            #expect(entry.outcome == "correct" || entry.note?.isEmpty == false, "\(name) has no reason")
            #expect(entry.outcome != "gap" || entry.issue?.isEmpty == false, "\(name) has no issue")
            #expect((entry.observed == nil) == (pins.files[name + ".mml"] == nil), "\(name)")
        }
    }

    @Test(arguments: Part.allCases) @MainActor func formulasMeasureAsRecorded(_ part: Part) throws {
        let environment = ProcessInfo.processInfo.environment
        let cache = environment["MATHML_\(part.variable)"].map { URL(fileURLWithPath: $0, isDirectory: true) }
            ?? FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent("Library/Caches/MathMotif/\(part.cache)", isDirectory: true)
        let file = cache.appendingPathComponent("cases.json")
        guard FileManager.default.fileExists(atPath: file.path) else {
            // Not a skip: the gate accepts none, and it downloads nothing.
            #expect(environment["MATHML_REQUIRE_\(part.variable)"] != "1", "no fetched \(part.rawValue) suite at \(cache.path)")
            print("W3C MathML test suite (\(part.rawValue)) not fetched at \(cache.path): no formula was measured")
            return
        }
        let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: file))
        try #require(!manifest.cases.isEmpty, "no cases in \(file.path)")
        let pins = SHA256.hash(data: try Data(contentsOf: part.pins)).map { String(format: "%02x", $0) }.joined()
        try #require(manifest.pinsSHA256 == pins, "the fetched suite is from other pins; fetch it again")

        let images = try provider(manifest.images ?? [:])
        var measured: [String: Observed] = [:]
        for sample in manifest.cases where sample.font == nil {
            measured[sample.id] = autoreleasepool { measure(sample, images: images) }
        }
        // A pinned font is registered only after the others are measured, since the system could fall back to it.
        for font in manifest.fonts ?? [] {
            let samples = manifest.cases.filter { $0.font == font.path }
            try with(font, in: cache) { name in
                for sample in samples {
                    measured[sample.id] = autoreleasepool { measure(sample, font: name, images: images) }
                }
            }
        }
        let system = ProcessInfo.processInfo.operatingSystemVersionString
        if let path = environment["MATHML_\(part.variable)_RECORD"] {
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            struct Record: Encodable { let os: String; let cases: [String: Observed] }
            try encoder.encode(Record(os: system, cases: measured)).write(to: URL(fileURLWithPath: path))
            return
        }
        let recorded = try outcomes(part)
        var changed: [String] = []
        for (name, entry) in recorded.cases {
            guard let expected = entry.observed else { continue }
            let actual = measured[Self.identifier(name)]
            if !matches(actual, expected, samePlatform: system == recorded.os) { changed.append(name) }
        }
        #expect(changed.isEmpty, "\(changed.count) formulas changed; review them: \(changed.sorted().prefix(20))")
    }

    private func matches(_ actual: Observed?, _ expected: Observed, samePlatform: Bool) -> Bool {
        guard let actual, actual.error == expected.error else { return false }
        let pairs = [(actual.width, expected.width), (actual.ascent, expected.ascent), (actual.descent, expected.descent)]
        return pairs.allSatisfy { abs(($0.0 ?? 0) - ($0.1 ?? 0)) <= 0.5 }
            && (!samePlatform || actual.picture == expected.picture)
    }

    /// Runs `body` with the PostScript name of a fetched font, which only this process sees, and only until it ends.
    @MainActor private func with(_ font: Manifest.Font, in cache: URL, _ body: (String) throws -> Void) throws {
        let url = cache.appendingPathComponent(font.path)
        let hash = SHA256.hash(data: try Data(contentsOf: url)).map { String(format: "%02x", $0) }.joined()
        try #require(hash == font.sha256, "\(font.path) is not the pinned font")
        try #require(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil), "\(font.path) cannot be registered")
        defer { CTFontManagerUnregisterFontsForURL(url as CFURL, .process, nil) }
        let name = CTFontCopyPostScriptName(CTFontCreateWithName(font.postScriptName as CFString, 20, nil)) as String
        try #require(name == font.postScriptName)
        try body(name)
    }

    private func provider(_ sizes: [String: Manifest.Image]) throws -> MathImageProvider {
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let context = try #require(CGContext(data: nil, width: 4, height: 4, bitsPerComponent: 8, bytesPerRow: 16,
                                             space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(colorSpace: space, components: [0.5, 0.5, 0.5, 1])!)
        context.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        let gray = try #require(context.makeImage())
        let resolved = sizes.mapValues { MathImage(gray, logicalSize: CGSize(width: $0.width, height: $0.height)) }
        return .resolving { resolved[$0] }
    }

    @MainActor private func measure(_ sample: Manifest.Case, font: String = "STIXTwoMath-Regular",
                                    images: MathImageProvider) -> Observed {
        let style = MathStyle(fontSize: 20, color: CGColor(gray: 0, alpha: 1), fontName: font,
                              imageProvider: images)
        let layout: MathLayout
        do {
            let node = try MathMLNode.parse(xml: Data(sample.markup.utf8))
            if let width = sample.maximumWidth { layout = try MathLayout(node, style: style, maximumWidth: width) }
            else { layout = try MathLayout(node, style: style) }
        } catch {
            return Observed(error: String(describing: error))
        }
        func rounded(_ value: CGFloat) -> Double { (Double(value) * 100).rounded() / 100 }
        var observed = Observed(width: rounded(layout.width), ascent: rounded(layout.ascent),
                                descent: rounded(layout.descent))
        let margin: CGFloat = 8
        let wide = Int((layout.width + 2 * margin).rounded(.up))
        let high = Int((layout.ascent + layout.descent + 2 * margin).rounded(.up))
        guard wide > 0, high > 0, wide <= 8_192, high <= 32_768, wide * high <= 16_000_000,
              let context = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4,
                                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            observed.picture = "too large to draw"
            return observed
        }
        layout.draw(in: context, baselineOrigin: CGPoint(x: margin, y: margin + layout.descent))
        let bitmap = Data(bytesNoCopy: context.data!, count: wide * high * 4, deallocator: .none)
        observed.picture = SHA256.hash(data: bitmap).prefix(8).map { String(format: "%02x", $0) }.joined()
        return observed
    }
}
#endif
