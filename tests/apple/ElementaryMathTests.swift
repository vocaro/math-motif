import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

/// Elementary math (MathML 3, 3.6): `mstack`, `mlongdiv` and their rows, carries and lines.
/// Geometry is read from the box tree: where each glyph, rule and stroke is drawn, in points
/// from the stack's baseline origin, y up.
@Suite(.timeLimit(.minutes(10))) struct ElementaryMathTests: MathTestCase {
    struct Glyph {
        /// The font's name for it: "one", "comma", "plus".
        var name: String
        var size: CGFloat
        var origin: CGPoint
        var advance: CGFloat
        var ink: CGRect
        var color: CGColor
        var right: CGFloat { origin.x + advance }
        var middle: CGFloat { origin.x + advance / 2 }
    }

    /// A line or a curve of a stroked path.
    struct Segment {
        var from: CGPoint, to: CGPoint
        var isCurve: Bool
        var color: CGColor
    }

    struct Drawing {
        var box = MathBox()
        /// Top row first, then left to right.
        var glyphs: [Glyph] = []
        var images: [CGRect] = []
        var rules: [(rect: CGRect, color: CGColor)] = []
        var segments: [Segment] = []

        func all(_ name: String) -> [Glyph] { glyphs.filter { $0.name == name } }

        func glyph(_ name: String, _ index: Int = 0, sourceLocation: SourceLocation = #_sourceLocation) throws -> Glyph {
            let found = all(name)
            return try #require(found.indices.contains(index) ? found[index] : nil, "no \(name) #\(index)", sourceLocation: sourceLocation)
        }

        /// The glyphs on one baseline, left to right; row 0 is the top one.
        func row(_ index: Int) -> [Glyph] {
            let baselines = Set(glyphs.map { ($0.origin.y * 100).rounded() }).sorted(by: >)
            guard baselines.indices.contains(index) else { return [] }
            return glyphs.filter { ($0.origin.y * 100).rounded() == baselines[index] }
        }

        var horizontals: [CGRect] { rules.map(\.rect).filter { $0.width > $0.height } }
        var verticals: [CGRect] { rules.map(\.rect).filter { $0.height > $0.width } }
    }

    let em: CGFloat = 20
    var constants: FontConstants { FontConstants.named(nil) }

    func stackBox(_ element: MathMLNode, images: MathImageProvider? = nil) throws -> MathBox {
        try partBox(element, images: images)
    }

    func stackBox(_ body: String) throws -> MathBox { try stackBox(node(body).children[0]) }

    func drawing(_ element: MathMLNode, images: MathImageProvider? = nil) throws -> Drawing {
        var drawing = Drawing(box: try stackBox(element, images: images))
        collect(drawing.box, at: .zero, into: &drawing)
        drawing.glyphs.sort { ($0.origin.y, -$0.origin.x) > ($1.origin.y, -$1.origin.x) }
        return drawing
    }

    func drawing(_ body: String, images: MathImageProvider? = nil) throws -> Drawing {
        try drawing(node(body).children[0], images: images)
    }

    /// A glyph's name without the mark of a script form, which the Rust core draws scripts with.
    private func plainName(_ name: String) -> String { name.replacing(/\.ssty\d*$/, with: "") }

    private func collect(_ box: MathBox, at origin: CGPoint, into drawing: inout Drawing) {
        func moved(_ point: CGPoint) -> CGPoint { CGPoint(x: point.x + origin.x, y: point.y + origin.y) }
        for item in box.items {
            if case .glyphs(let run) = item {
                var advances = [CGSize](repeating: .zero, count: run.glyphs.count)
                var rects = [CGRect](repeating: .zero, count: run.glyphs.count)
                CTFontGetAdvancesForGlyphs(run.font, .horizontal, run.glyphs, &advances, run.glyphs.count)
                CTFontGetBoundingRectsForGlyphs(run.font, .horizontal, run.glyphs, &rects, run.glyphs.count)
                for (index, glyph) in run.glyphs.enumerated() {
                    let at = moved(run.positions[index])
                    drawing.glyphs.append(Glyph(name: plainName(CTFontCopyNameForGlyph(run.font, glyph) as String? ?? ""),
                                                size: CTFontGetSize(run.font), origin: at, advance: advances[index].width,
                                                ink: rects[index].offsetBy(dx: at.x, dy: at.y), color: run.color))
                }
            } else if case .image(_, let rect, _) = item {
                drawing.images.append(rect.offsetBy(dx: origin.x, dy: origin.y))
            } else if case .rect(let rect, let color) = item {
                drawing.rules.append((rect.offsetBy(dx: origin.x, dy: origin.y), color))
            } else if case .path(let path, _, let color, _) = item {
                var current = CGPoint.zero
                path.applyWithBlock { element in
                    let points = element.pointee.points
                    switch element.pointee.type {
                    case .moveToPoint: current = moved(points[0])
                    case .addLineToPoint:
                        drawing.segments.append(Segment(from: current, to: moved(points[0]), isCurve: false, color: color))
                        current = moved(points[0])
                    case .addQuadCurveToPoint:
                        drawing.segments.append(Segment(from: current, to: moved(points[1]), isCurve: true, color: color))
                        current = moved(points[1])
                    default: break
                    }
                }
            } else if case .box(let inner, let point) = item {
                collect(inner, at: moved(point), into: &drawing)
            }
        }
    }

    func equal(_ first: CGFloat, _ second: CGFloat, _ message: String = "", sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(abs(first - second) <= 0.01, Comment(rawValue: message), sourceLocation: sourceLocation)
    }

    /// The box covers everything it draws, and so does the formula around it once drawn.
    func assertCoversInk(_ body: String, sourceLocation: SourceLocation = #_sourceLocation) throws {
        let box = try stackBox(body)
        let bounds = try #require(box.inkBounds, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(bounds.minX >= -0.01, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(bounds.maxX <= box.width + 0.01, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(bounds.maxY <= box.ascent + 0.01, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(bounds.minY >= -box.descent - 0.01, Comment(rawValue: body), sourceLocation: sourceLocation)
        let result = try layout(body)
        let drawn = try #require(ink(result), Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(drawn.minX >= -0.5, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(drawn.maxX <= result.width + 0.5, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(drawn.maxY <= result.ascent + 0.5, Comment(rawValue: body), sourceLocation: sourceLocation)
        #expect(drawn.minY >= -result.descent - 0.5, Comment(rawValue: body), sourceLocation: sourceLocation)
    }

    /// What a box draws, in the order it draws it.
    func order(_ box: MathBox) -> [String] {
        box.items.flatMap { item -> [String] in
            switch item {
            case .rect: return ["rect"]
            case .glyphs: return ["glyphs"]
            case .box(let inner, _): return order(inner)
            default: return ["path"]
            }
        }
    }
}
