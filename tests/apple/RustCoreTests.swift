import CMathMotif
import CoreGraphics
import CoreText
import Darwin
import Foundation
@testable import MathMotif
import Testing

/// A vocabulary whose words are the numbers of their places in `MMLWord`.
private enum NumberedVocabulary: MathRegionalVocabulary {
    typealias Base = EnglishVocabulary
    static let language = "qaa"
    static let numbers = (0..<Int(MML_WORD_COUNT.rawValue)).map(String.init)
    static let accentsBefore: UInt32 = 0b1010_1101_0011_0001
    static let words = RustVocabulary(language, words: numbers, accentsBefore: accentsBefore, ordinalRoots: [:])
    static var symbols: MathSymbols { words.symbols }
    static var accents: MathAccents { words.accents }
    static var spatial: MathSpatialWords { words.spatial }
    static var endStack: String { words.endStack }
    static var line: String { words.line }
    static var blank: String { words.blank }
    static var endLongDivision: String { words.endLongDivision }
}

/// What the package's bridge asks of the Rust core.
@Suite(.timeLimit(.minutes(10))) struct RustCoreTests {
    /// `scripts/tests/test_header_mirrors.py` holds the order that they go to the core in to the header.
    @Test @MainActor func aVocabularysWordsComeFromTheCoreInTheOrderTheyGoToIt() {
        let (all, before) = RustCatalog.words(of: NumberedVocabulary.self)
        #expect(all == NumberedVocabulary.numbers)
        #expect(before == NumberedVocabulary.accentsBefore)
    }

    @Test @MainActor func theLinkedCoreHasTheInterfaceOfThesePackageSources() {
        #expect(mml_abi_version() == RustCore.interfaceVersion)
        #expect(RustCore.mismatch(mml_abi_version()) == nil)
        RustCore.checkInterface()
    }

    @Test @MainActor func aCoreWithAnotherInterfaceIsRefusedByBothNumbers() throws {
        let library = RustCore.interfaceVersion + 41
        let message = try #require(RustCore.mismatch(library))
        #expect(message.contains("version \(library) of its C interface") && message.contains("needs version \(RustCore.interfaceVersion)."))
    }

    @Test @MainActor func theFeaturesAreThoseOfTheLinkedCore() {
        for feature in [MML_FEATURE_MATHML, MML_FEATURE_LATEX, MML_FEATURE_ENCODINGS, MML_FEATURE_SYSTEM_FONTS, MML_FEATURE_OUTLINE_INK] {
            #expect(RustCore.has(feature) == (mml_features() & feature.rawValue != 0))
        }
    }

    /// A named-font lookup runs inside layout, so its stack address tells where the core is working.
    @Test(arguments: [512, 128]) @MainActor func layoutStack(kilobytes: Int) throws {
        let face = try #require(RustFace(CTFontCreateWithName("TimesNewRomanPSMT" as CFString, 1, nil)))
        let root = try mathML("<mglyph fontfamily='StackProbe' index='1' alt='x'/>")
        final class Observation: @unchecked Sendable {
            var bounds: Range<UInt> = 0..<0
            var addresses: [UInt] = []
        }
        let observation = Observation()
        let error = LineBreakingFuzzTests.onThread(stack: kilobytes << 10) {
            let thread = pthread_self()
            let end = UInt(bitPattern: pthread_get_stackaddr_np(thread))
            observation.bounds = (end - UInt(pthread_get_stacksize_np(thread)))..<end
            var fallback = MMLFallback(
                context: Unmanaged.passUnretained(observation).toOpaque(), face_for: nil,
                face_named: { context, _, _, _ in
                    var marker: UInt8 = 0
                    let address = withUnsafePointer(to: &marker) { UInt(bitPattern: $0) }
                    Unmanaged<Observation>.fromOpaque(context!).takeUnretainedValue().addresses.append(address)
                    return nil
                }, release: nil)
            var primary: OpaquePointer? = face.face
            let fonts = try #require(mml_fonts_new(&primary, 1, &fallback))
            defer { mml_fonts_free(fonts) }
            let tree = RustCore.tree(root)
            var style = mml_style(20), layout: OpaquePointer?, detail: OpaquePointer?
            let status = mml_layout_new(tree.node, fonts, &style, .infinity, .nan, &layout, &detail)
            defer { mml_layout_free(layout); mml_text_free(detail) }
            try #require(status == MML_STATUS_OK)
        }
        if let error { throw error }
        try #require(!observation.addresses.isEmpty)
        let onOwnStack = observation.addresses.map { observation.bounds.contains($0) }
        print("Layout stack: requested \(kilobytes) KB, actual \(observation.bounds.count) bytes, callbacks on own stack: \(onOwnStack)")
        #expect(onOwnStack.allSatisfy { $0 == (kilobytes == 512) })
    }

    /// STIX Two Math's glyphs for scripts are wider than its others, at the same size.
    @Test("testScriptsHaveTheFontsScriptForms") @MainActor func testScriptsHaveTheFontsScriptForms() throws {
        let style = MathStyle(fontSize: 20, color: black)
        func widths(_ body: String) throws -> (api: CGFloat, with: CGFloat, without: CGFloat) {
            let root = try mathML(body)
            return (try MathLayout(root, style: style).width,
                    try RustCore.lines(root, style, .infinity, nil, scriptForms: true).width,
                    try RustCore.lines(root, style, .infinity, nil, scriptForms: false).width)
        }
        let script = try widths("<msub><mi>k</mi><mi>m</mi></msub>"), base = try widths("<mi>k</mi><mi>m</mi>")
        #expect(script.api == script.with && script.with > script.without + 0.1)
        #expect(base.api == base.with && base.with == base.without)
    }
}
