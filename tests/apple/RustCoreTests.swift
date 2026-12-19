import CoreGraphics
import Foundation
@testable import MathMLMotif
import Testing

/// What the package's bridge asks of the Rust core.
struct RustCoreTests {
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
