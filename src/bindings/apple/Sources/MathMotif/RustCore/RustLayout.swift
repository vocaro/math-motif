import CMathMotif
import CoreGraphics
import CoreText
import Foundation

/// The boxes of a layout's elements as the core has them, which it finds the elements at a point among.
final class RustElementBoxes: @unchecked Sendable {
    // Unchecked: the core's boxes never change.
    private let boxes: OpaquePointer

    /// nil for a layout without elements.
    init?(_ layout: OpaquePointer) {
        guard let boxes = mml_layout_element_boxes(layout) else { return nil }
        self.boxes = boxes
    }

    deinit { mml_element_boxes_free(boxes) }

    var carets: [MMLCaret] {
        let count = mml_carets(boxes, nil, 0)
        return Array(unsafeUninitializedCapacity: count) { buffer, initialized in
            initialized = mml_carets(boxes, buffer.baseAddress, count)
        }
    }

    func nearest(_ point: CGPoint, preferRight: Bool) -> Int? {
        let index = mml_nearest_caret(boxes, MMLPoint(x: point.x, y: point.y), preferRight)
        return index == -1 ? nil : index
    }

    func selection(_ anchor: Int, _ focus: Int) -> [CGRect] {
        let count = mml_selection_rects(boxes, anchor, focus, nil, 0)
        let rects = Array<MMLRect>(unsafeUninitializedCapacity: count) { buffer, initialized in
            initialized = mml_selection_rects(boxes, anchor, focus, buffer.baseAddress, count)
        }
        return rects.map { CGRect(x: $0.x, y: $0.y, width: $0.width, height: $0.height) }
    }

    /// What is no farther than `distance` from `point`, of which there are no more than `count` boxes.
    func at(_ point: CGPoint, within distance: CGFloat, count: Int) -> [MMLFoundElement] {
        Array(unsafeUninitializedCapacity: count) { found, initialized in
            initialized = min(count, mml_element_boxes_at(boxes, MMLPoint(x: point.x, y: point.y), distance, found.baseAddress, count))
        }
    }
}

extension RustCore {
    /// A formula laid out and broken into rows. `scriptForms` draws scripts with the glyphs a math font has
    /// for them (OpenType's `ssty`).
    static func lines(_ root: MathMLNode, _ style: MathStyle, _ maximumWidth: CGFloat, _ firstRowMaximumWidth: CGFloat?,
                      scriptForms: Bool = true) throws -> MathLines {
        checkInterface()
        guard let fonts = RustFonts.named(style.fontName, variations: style.fontVariations) else {
            throw MathLayoutError.fontUnavailable
        }
        let tree = tree(root, keepsPlaces: style.links != .off)
        if let limit = tree.exceeded { throw MathLayoutError.limitExceeded(limit) }
        var images: [String: MathImage] = [:]
        if let provider = style.imageProvider {
            for source in tree.sources { images[source] = provider.resolvedImage(source) }
        }
        var request = mml_style(style.fontSize)
        request.color = color(style.color)
        request.display = style.isDisplay
        request.script_forms = scriptForms
        request.device_scale = style.mathDeviceScale.map(Double.init) ?? 0
        switch style.links {
        case .off: break
        case .elements: request.links = MML_LINKS_ELEMENTS.rawValue
        case .characters: request.links = MML_LINKS_CHARACTERS.rawValue
        }
        request.links_are_utf16 = true
        var layout: OpaquePointer?, detail: OpaquePointer?
        let status = with(images) { images in
            request.images = images.baseAddress
            request.image_count = images.count
            return with(style.locale?.identifier ?? "") { locale in
                request.locale = locale
                return mml_layout_new(tree.node, fonts.fonts, &request, maximumWidth, firstRowMaximumWidth.map(Double.init) ?? .nan, &layout, &detail)
            }
        }
        defer { mml_layout_free(layout) }
        guard let layout else { throw error(status, detail) }
        let metrics = mml_layout_metrics(layout)
        var drawing = Drawing(layout, fonts, images, style.color, request.color)
        return MathLines(rows: (0..<mml_layout_row_count(layout)).map { drawing.row($0) }, width: metrics.width, ascent: metrics.ascent,
                         descent: metrics.descent, widestUnbreakable: metrics.widest_unbreakable_width, axisHeight: metrics.axis_height,
                         boxes: RustElementBoxes(layout))
    }

    private static func with<Result>(_ images: [String: MathImage], _ body: (UnsafeBufferPointer<MMLImage>) -> Result) -> Result {
        // Every `src` in one piece of memory, which stays put for the call.
        var names: [UInt8] = [], places: [(start: Int, count: Int, image: MathImage)] = []
        for (source, image) in images {
            places.append((names.count, source.utf8.count, image))
            names.append(contentsOf: source.utf8)
        }
        return names.withUnsafeBytes { names in
            let images = places.map { place in
                let name = names.baseAddress?.advanced(by: place.start).assumingMemoryBound(to: CChar.self)
                var image = mml_image(MMLString(data: name, length: place.count), place.image.logicalSize.width, place.image.logicalSize.height)
                switch place.image.stretchDirection {
                case .horizontal: image.stretch = MML_STRETCH_HORIZONTAL.rawValue
                case .vertical: image.stretch = MML_STRETCH_VERTICAL.rawValue
                case nil: break
                }
                if let correction = place.image.italicCorrection { image.italic_correction = correction }
                if let attachment = place.image.topAccentAttachment { image.top_accent_attachment = attachment }
                return image
            }
            return images.withUnsafeBufferPointer(body)
        }
    }

    private static func color(_ color: CGColor) -> MMLColor {
        let space = CGColorSpace(name: CGColorSpace.extendedSRGB)!
        guard let parts = color.converted(to: space, intent: .defaultIntent, options: nil)?.components, parts.count == 4 else {
            return MMLColor(red: 0, green: 0, blue: 0, alpha: color.alpha)
        }
        return MMLColor(red: parts[0], green: parts[1], blue: parts[2], alpha: parts[3])
    }

    /// Turns a layout's commands into the boxes the package draws.
    private struct Drawing {
        let layout: OpaquePointer
        let fonts: RustFonts
        let faces: [OpaquePointer?]
        let images: [String: MathImage]
        /// The host's color in its own color space, and as the core has it.
        let color: CGColor, coreColor: MMLColor
        private var colors: [SIMD4<Double>: CGColor] = [:]
        private struct SizedFont: Hashable { let face: Int; let size: Double; let matrix: SIMD4<Double> }
        private var sized: [SizedFont: CTFont] = [:]

        init(_ layout: OpaquePointer, _ fonts: RustFonts, _ images: [String: MathImage], _ color: CGColor, _ coreColor: MMLColor) {
            self.layout = layout
            self.images = images
            self.color = color
            self.coreColor = coreColor
            self.fonts = fonts
            faces = (0..<mml_layout_face_count(layout)).map { mml_layout_face(layout, $0) }
        }

        mutating func row(_ index: Int) -> MathLines.Row {
            let row = mml_layout_row(layout, index)
            var count = 0
            let commands = UnsafeBufferPointer(start: mml_layout_commands(layout, index, &count), count: count)
            let box = MathBox(width: row.width, ascent: row.ascent, descent: row.descent, items: commands.compactMap { item($0) })
            let elements = UnsafeBufferPointer(start: mml_layout_elements(layout, index, &count), count: count).map { element in
                // The core has an empty text for an attribute the element does not have.
                MathLayout.Element(id: element.id.length > 0 ? string(element.id) : nil, href: element.href.length > 0 ? string(element.href) : nil,
                                   frame: rect(element.frame), index: element.index >= 0 ? Int(element.index) : nil)
            }
            let links = UnsafeBufferPointer(start: mml_layout_links(layout, index, &count), count: count).map { link in
                MathLayout.Link(element: link.element, text: link.has_text ? link.text.start..<link.text.end : nil, frame: rect(link.frame))
            }
            return (box, CGPoint(x: row.origin.x, y: row.origin.y), elements, links)
        }

        private mutating func item(_ command: MMLCommand) -> MathItem? {
            let origin = CGPoint(x: command.origin.x, y: command.origin.y)
            let color = color(command.color)
            switch command.kind {
            case MML_COMMAND_KIND_GLYPHS:
                let run = command.content.glyphs
                guard let font = font(run) else { return nil }
                // A reflected run is placed by a box, since its positions are mirrored about its own edge.
                let shift = run.is_reflected ? .zero : origin
                let positions = UnsafeBufferPointer(start: run.positions, count: run.count).map { CGPoint(x: $0.x + shift.x, y: $0.y + shift.y) }
                let isInk = run.ink.width != 0 || run.ink.height != 0
                let glyphs = MathItem.glyphs(GlyphRun(
                    font: font, glyphs: Array(UnsafeBufferPointer(start: run.glyphs, count: run.count)), positions: positions, color: color,
                    ink: isInk ? rect(run.ink).offsetBy(dx: shift.x, dy: shift.y) : .null,
                    reflectionWidth: run.is_reflected ? run.reflection_width : nil))
                return run.is_reflected ? placed(glyphs, origin) : glyphs
            case MML_COMMAND_KIND_RECT:
                return .rect(rect(command.content.rect).offsetBy(dx: origin.x, dy: origin.y), color)
            case MML_COMMAND_KIND_PATH:
                let path = command.content.path, shape = shape(path, at: origin)
                guard path.dash_count > 0 else { return .path(shape, lineWidth: path.line_width, color: color, fill: path.is_filled) }
                return .dashes(shape, lineWidth: path.line_width, color: color,
                               lengths: UnsafeBufferPointer(start: path.dashes, count: path.dash_count).map { CGFloat($0) })
            case MML_COMMAND_KIND_IMAGE:
                let place = command.content.image
                guard let image = images[string(place.source)] else { return nil }
                return .image(image.image, rect(place.rect).offsetBy(dx: origin.x, dy: origin.y), color)
            default:
                return nil
            }
        }

        private func placed(_ item: MathItem, _ origin: CGPoint) -> MathItem {
            origin == .zero ? item : .box(MathBox(items: [item]), at: origin)
        }

        private func rect(_ rect: MMLRect) -> CGRect { CGRect(x: rect.x, y: rect.y, width: rect.width, height: rect.height) }

        private func shape(_ path: MMLPath, at origin: CGPoint) -> CGPath {
            let shape = CGMutablePath()
            for element in UnsafeBufferPointer(start: path.elements, count: path.count) {
                func point(_ point: MMLPoint) -> CGPoint { CGPoint(x: point.x + origin.x, y: point.y + origin.y) }
                let points = element.points
                switch element.verb {
                case MML_PATH_VERB_MOVE.rawValue: shape.move(to: point(points.0))
                case MML_PATH_VERB_LINE.rawValue: shape.addLine(to: point(points.0))
                case MML_PATH_VERB_QUAD.rawValue: shape.addQuadCurve(to: point(points.1), control: point(points.0))
                case MML_PATH_VERB_CURVE.rawValue: shape.addCurve(to: point(points.2), control1: point(points.0), control2: point(points.1))
                default: shape.closeSubpath()
                }
            }
            return shape
        }

        /// The host's own color where it is the one, so that one outside sRGB is drawn as it is.
        private mutating func color(_ color: MMLColor) -> CGColor {
            let parts = SIMD4(color.red, color.green, color.blue, color.alpha)
            if parts == SIMD4(coreColor.red, coreColor.green, coreColor.blue, coreColor.alpha) { return self.color }
            if let known = colors[parts] { return known }
            let result = CGColor(srgbRed: color.red, green: color.green, blue: color.blue, alpha: color.alpha)
            colors[parts] = result
            return result
        }

        private mutating func font(_ run: MMLGlyphs) -> CTFont? {
            let transform = run.transform
            let key = SizedFont(face: run.face, size: run.size, matrix: SIMD4(transform.a, transform.b, transform.c, transform.d))
            if let known = sized[key] { return known }
            guard let face = faces[run.face] else { return nil }
            var matrix = CGAffineTransform(a: transform.a, b: transform.b, c: transform.c, d: transform.d, tx: transform.tx, ty: transform.ty)
            guard let font = matrix.isIdentity ? fonts.font(face, size: run.size)
                : fonts.font(face).map({ CTFontCreateCopyWithAttributes($0, run.size, &matrix, nil) }) else { return nil }
            sized[key] = font
            return font
        }
    }
}
