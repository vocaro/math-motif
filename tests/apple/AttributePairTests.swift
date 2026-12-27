import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

// The rows of tests/fixtures/formulas/mathml3-attributes.json, drawn and compared pixel by pixel. The
// core's attribute_pairs.rs compares what is to be drawn; this catches what the renderer makes
// look alike, or unlike. It also has the rules for a row, its gaps and missing glyphs.

private struct AttributeTable: Decodable, Sendable {
    struct Row: Decodable, Sendable {
        let element: String
        let attribute: String?
        let markup: String
        let set, same, differs, gap: String?
        let width: CGFloat?
    }
    let images: [String: [Int]]
    let rows: [Row]
}

/// A canvas wide and tall enough for every row, with the baseline at one place in it, so that two
/// formulas of different extents are still compared where they draw.
private func drawing(_ markup: String, width: CGFloat?, images: MathImageProvider) throws -> Data {
    let document = markup.hasPrefix("<math") ? markup : "<math>\(markup)</math>"
    let style = MathStyle(fontSize: em, color: black, imageProvider: images)
    let layout = try MathLayout(MathMLNode.parse(xml: Data(document.utf8)), style: style, maximumWidth: width ?? .infinity)
    let size = (width: 480, height: 360), scale: CGFloat = 2, origin = CGPoint(x: 40, y: 200)
    #expect(layout.width + origin.x <= CGFloat(size.width) && layout.ascent + origin.y <= CGFloat(size.height)
            && layout.descent <= origin.y, "\(markup) is larger than the canvas")
    let context = try #require(CGContext(data: nil, width: size.width * Int(scale), height: size.height * Int(scale),
                                         bitsPerComponent: 8, bytesPerRow: size.width * Int(scale) * 4,
                                         space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                         bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    context.scaleBy(x: scale, y: scale)
    layout.draw(in: context, baselineOrigin: origin)
    return Data(bytes: try #require(context.data), count: context.bytesPerRow * context.height)
}

/// A gray block of `width` by `height` pixels.
private func block(width: Int, height: Int) -> CGImage? {
    let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    context?.setFillColor(CGColor(srgbRed: 0.5, green: 0.5, blue: 0.5, alpha: 1))
    context?.fill(CGRect(x: 0, y: 0, width: width, height: height))
    return context?.makeImage()
}

@Test(.timeLimit(.minutes(10))) @MainActor func attributePairsDrawTheirPixelsAsTheTableSays() throws {
    let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appendingPathComponent("../fixtures/formulas/mathml3-attributes.json").standardized
    let table = try JSONDecoder().decode(AttributeTable.self, from: Data(contentsOf: file))
    let blocks = table.images.compactMapValues { block(width: $0[0], height: $0[1]) }
    let images = MathImageProvider { blocks[$0] }
    for row in table.rows {
        let with = row.markup.replacingOccurrences(of: "@", with: row.set ?? "")
        let other = (row.same ?? row.differs ?? row.markup).replacingOccurrences(of: "@", with: "")
        let met: Bool
        do {
            let alike = try drawing(with, width: row.width, images: images) == drawing(other, width: row.width, images: images)
            met = alike == (row.same != nil)
        } catch {
            // Markup the engine refuses is only expected of a gap.
            if row.gap == nil { Issue.record("\(error): \(with) or \(other)") }
            met = false
        }
        #expect(met == (row.gap == nil),
                "\(row.element) \(row.attribute ?? ""): \(with) and \(other)\(row.gap.map { ", gap \($0)" } ?? "")")
    }
}
