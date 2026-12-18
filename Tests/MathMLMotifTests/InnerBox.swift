import CoreGraphics
import CoreText
import Foundation
@testable import MathMLMotif
import Testing

// What a part of a formula is laid out as, read from what a `MathLayout` draws.

/// The color of a background that no test draws otherwise.
private let tracer = CGColor(srgbRed: 1 / 255, green: 2 / 255, blue: 3 / 255, alpha: 1)

/// The box of `element` inside a formula: its advance and the extents it has in a row. A root grows to cover
/// its ink, and a part does not, so this is read from the background drawn behind the part. Its `items` are
/// placed from its own baseline origin and have no boxes in them, except around a reflected run.
func partBox(_ elements: [MathMLNode], root: [String: String] = [:], style: MathStyle) throws -> MathBox {
    let part = MathMLNode(name: "mrow", attributes: ["mathbackground": "#010203"], children: elements)
    return try tracedBox(MathLayout(MathMLNode(name: "math", attributes: root, children: [part]), style: style))
}

/// The box of the one element of a formula whose `mathbackground` is `#010203`, on the formula's baseline,
/// with everything else the formula draws.
func tracedBox(_ layout: MathLayout) throws -> MathBox {
    #expect(layout.rows.count == 1, "a part is on one row")
    var items = placedItems(layout)
    let index = try #require(items.firstIndex { if case .rect(_, let color) = $0 { color == tracer } else { false } }, "the part's background")
    guard case .rect(let rect, _) = items.remove(at: index) else { return MathBox() }
    return MathBox(width: rect.width, ascent: rect.maxY, descent: -rect.minY, items: items.map { moved($0, by: CGPoint(x: -rect.minX, y: 0)) })
}

/// An operator stretched over a width, as beside a label of that width.
func stretchedBox(_ text: String, width: CGFloat, size: CGFloat = em, font: String? = nil) throws -> MathBox {
    let strut = MathMLNode(name: "mspace", attributes: ["width": "\(width)px"])
    return try tracedBox(MathLayout(math(MathMLNode(name: "munder", children: [mo(text, ["mathbackground": "#010203"]), strut])),
                                    style: MathStyle(fontSize: size, color: black, fontName: font)))
}

/// An operator stretched to a height, as beside content of those extents.
func stretchedBox(_ text: String, ascent: CGFloat, descent: CGFloat, attributes: [String: String] = [:], size: CGFloat = em, font: String? = nil) throws -> MathBox {
    let strut = MathMLNode(name: "mspace", attributes: ["height": "\(ascent)px", "depth": "\(descent)px"])
    return try tracedBox(MathLayout(math(mo(text, attributes.merging(["mathbackground": "#010203"]) { $1 }), strut),
                                    style: MathStyle(fontSize: size, color: black, fontName: font)))
}

func partBox(_ element: MathMLNode, size: CGFloat = em, display: Bool = false, font: String? = nil, images: MathImageProvider? = nil) throws -> MathBox {
    try partBox([element], style: MathStyle(fontSize: size, color: black, isDisplay: display, fontName: font, imageProvider: images))
}

/// The box of everything in a formula, before the root grows it to cover its ink, or of an element that is no `math`.
func innerBox(_ root: MathMLNode, size: CGFloat = em, display: Bool = false, font: String? = nil, images: MathImageProvider? = nil) throws -> MathBox {
    if root.name != "math" { return try partBox(root, size: size, display: display, font: font, images: images) }
    return try partBox(root.children, root: root.attributes, style: MathStyle(fontSize: size, color: black, isDisplay: display, fontName: font, imageProvider: images))
}

func innerBox(_ body: String, size: CGFloat = em, display: Bool = false, font: String? = nil, images: MathImageProvider? = nil) throws -> MathBox {
    try innerBox(mathML(body, display: display), size: size, display: display, font: font, images: images)
}

/// Everything a layout draws, in drawing order, from its baseline origin.
func placedItems(_ layout: MathLayout) -> [MathItem] { layout.rows.flatMap { placedItems($0.box, at: $0.origin) } }

/// Everything a box draws, in drawing order, with the boxes in it taken apart.
func placedItems(_ box: MathBox, at origin: CGPoint = .zero) -> [MathItem] {
    if box.isPhantom { return [] }
    return box.items.flatMap { item -> [MathItem] in
        guard case .box(let inner, let point) = item else { return [moved(item, by: origin)] }
        let place = CGPoint(x: origin.x + point.x, y: origin.y + point.y)
        if inner.items.count == 1, case .glyphs(let run) = inner.items[0], run.reflectionWidth != nil { return [.box(inner, at: place)] }
        return placedItems(inner, at: place)
    }
}

private func moved(_ item: MathItem, by offset: CGPoint) -> MathItem {
    if offset == .zero { return item }
    switch item {
    case .glyphs(var run):
        if run.reflectionWidth != nil { return .box(MathBox(items: [item]), at: offset) }
        run.positions = run.positions.map { CGPoint(x: $0.x + offset.x, y: $0.y + offset.y) }
        run.ink = run.ink.offsetBy(dx: offset.x, dy: offset.y)
        return .glyphs(run)
    case .rect(let rect, let color): return .rect(rect.offsetBy(dx: offset.x, dy: offset.y), color)
    case .path(let path, let width, let color, let fill): return .path(moved(path, by: offset), lineWidth: width, color: color, fill: fill)
    case .dashes(let path, let width, let color, let lengths): return .dashes(moved(path, by: offset), lineWidth: width, color: color, lengths: lengths)
    case .image(let image, let rect, let color): return .image(image, rect.offsetBy(dx: offset.x, dy: offset.y), color)
    case .box(let box, let point): return .box(box, at: CGPoint(x: point.x + offset.x, y: point.y + offset.y))
    }
}

private func moved(_ path: CGPath, by offset: CGPoint) -> CGPath {
    var transform = CGAffineTransform(translationX: offset.x, y: offset.y)
    return path.copy(using: &transform) ?? path
}

/// A part's box, and where an outer alignment group finds its mark, from the part's left edge. The group
/// has a second row with a mark of its own, which the part's comes to stand under.
func markedBox(_ element: MathMLNode, rtl: Bool = false, display: Bool = false, images: MathImageProvider? = nil) throws -> (box: MathBox, mark: CGFloat) {
    func row(_ content: MathMLNode...) -> MathMLNode {
        let cell = MathMLNode(name: "mtd", children: [MathMLNode(name: "maligngroup")] + content)
        return MathMLNode(name: "mtr", children: [cell])
    }
    let space = MathMLNode(name: "mspace", attributes: ["width": "500px", "height": "1px", "mathbackground": "#070809"])
    let part = MathMLNode(name: "mrow", attributes: ["mathbackground": "#010203"], children: [element])
    let table = MathMLNode(name: "mtable", attributes: ["dir": rtl ? "rtl" : "ltr", "displaystyle": display ? "true" : "false"], children: [
        row(part), row(space, MathMLNode(name: "malignmark"), MathMLNode(name: "mspace", attributes: ["width": "45px", "height": "1px"])),
    ])
    let layout = try MathLayout(math(table), style: MathStyle(fontSize: em, color: black, imageProvider: images))
    var box = try tracedBox(layout), mark: CGFloat?
    box.items.removeAll { item in
        guard case .rect(let rect, let color) = item, color.components?[0] == 7 / 255 else { return false }
        mark = (rtl ? rect.minX : rect.maxX)
        return true
    }
    return (box, try #require(mark))
}

/// Every glyph a box draws, by its font's name.
func drawnGlyphs(_ box: MathBox) -> [String] {
    placedItems(box).flatMap { item -> [String] in
        guard case .glyphs(let run) = item else { return [] }
        return run.glyphs.map { "\(CTFontCopyPostScriptName(run.font)) \($0)" }
    }
}

/// Where a script of an element starts, past the element's advance: its italic correction.
func italicCorrection(_ element: MathMLNode, size: CGFloat = em, display: Bool = false, font: String? = nil, images: MathImageProvider? = nil) throws -> CGFloat {
    let script = MathMLNode(name: "mspace", attributes: ["width": "3px", "height": "1px", "mathbackground": "#040506"])
    let scripts = try partBox(MathMLNode(name: "msubsup", children: [element, script, script]), size: size, display: display, font: font, images: images)
    let places = scripts.items.compactMap { if case .rect(let rect, let color) = $0, color.components?[0] == 4 / 255 { rect } else { nil } }
    try #require(places.count == 2)
    return abs(places[0].minX - places[1].minX)
}

/// How far from an element's left edge an accent is centered over it: its top accent attachment.
func accentAttachment(_ element: MathMLNode, size: CGFloat = em, display: Bool = false, font: String? = nil, images: MathImageProvider? = nil) throws -> CGFloat {
    let accent = MathMLNode(name: "mspace", attributes: ["width": "2px", "height": "1px", "mathbackground": "#040506"])
    var base = element
    base.attributes["mathbackground"] = "#010203"
    let over = MathMLNode(name: "mover", attributes: ["accent": "true"], children: [base, accent])
    let box = try tracedBox(MathLayout(math(over), style: MathStyle(fontSize: size, color: black, isDisplay: display, fontName: font, imageProvider: images)))
    let places = box.items.compactMap { if case .rect(let rect, let color) = $0, color.components?[0] == 4 / 255 { rect.midX } else { nil } }
    return try #require(places.first)
}

/// Whether an operator grows to the width of a label over it.
func growsSideways(_ element: MathMLNode, font: String? = nil, images: MathImageProvider? = nil) throws -> Bool {
    var base = element
    base.attributes["mathbackground"] = "#010203"
    let label = MathMLNode(name: "mspace", attributes: ["width": "300px"])
    let over = MathMLNode(name: "mover", children: [base, label])
    let box = try tracedBox(MathLayout(math(over), style: MathStyle(fontSize: em, color: black, fontName: font, imageProvider: images)))
    return box.width > 290
}
