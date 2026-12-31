import CoreGraphics
import Foundation

// Math Motif lays out LaTeX and presentation MathML with a Rust core and an OpenType MATH font. The core
// parses markup, shapes text and places everything. CoreText finds the fonts, those to fall back to
// included, measures glyphs for the core where its build or the font needs that, and draws them;
// CoreGraphics draws the rest. The package uses no UI framework, web view or script engine: lay out
// anywhere, draw into any CGContext.

/// A MathML element, independent of any XML parser. Token elements (`mi`, `mn`,
/// `mo`, `mtext`, `ms`) carry their character data in `text` and their element children, with
/// their attributes, in `children`; other elements carry their content in `children`.
///
/// An `mglyph` in a token marks its place in `text` with one U+FFFC OBJECT REPLACEMENT
/// CHARACTER, in document order: `<mi>a<mglyph src="s" alt="t"/>b</mi>` is the text "a\u{FFFC}b"
/// with one `mglyph` child. An embedded `malignmark` records its UTF-16 position in
/// `tokenTextOffset`. A host that builds nodes from its own DOM should do the same. Where it does not, `mglyph` children beyond
/// the markers go after the text, in order, and a marker with no `mglyph` left for it is ignored.
///
/// The content elements that hold text, `ci`, `cn`, `csymbol`, `cs` and `cbytes`, carry it in
/// `text` too, and each of their children, such as `sep`, records its position there in
/// `tokenTextOffset`.
public struct MathMLNode: Equatable, Sendable {
    /// Local name in the MathML namespace, e.g. `mfrac`.
    public var name: String
    /// Attributes by local name.
    public var attributes: [String: String]
    public var children: [MathMLNode] {
        get { list?.nodes ?? [] }
        set { list = newValue.isEmpty ? nil : ChildList(newValue) }
        _modify {
            if list == nil {
                list = ChildList([])
            } else if !isKnownUniquelyReferenced(&list) {
                list = ChildList(children)
            }
            defer { if list!.nodes.isEmpty { list = nil } }
            yield &list!.nodes
        }
    }
    public var text: String
    /// An embedded `malignmark`'s position in its parent token's raw UTF-16 text.
    /// Positions are clamped to raw text bounds and rounded down inside a surrogate pair.
    /// nil places a programmatically constructed marker after the displayed token content,
    /// including appended `mglyph` children, before an `ms` token's closing quote.
    public var tokenTextOffset: Int?
    /// nil for an element without children.
    private var list: ChildList?
    public init(name: String, attributes: [String: String] = [:], children: [MathMLNode] = [], text: String = "", tokenTextOffset: Int? = nil) {
        self.name = name; self.attributes = attributes; self.text = text; self.tokenTextOffset = tokenTextOffset
        list = children.isEmpty ? nil : ChildList(children)
    }

    /// An element's children, boxed so that a tree is freed in a loop. Swift frees an array of
    /// values level by level on the stack, and a tree that a host built from its own document may be
    /// thousands of levels deep: more than fit in the 1 MB stack of an iPhone's main thread.
    private final class ChildList: @unchecked Sendable {
        // Unchecked: `nodes` changes only where nothing else refers to the list.
        var nodes: [MathMLNode]
        init(_ nodes: [MathMLNode]) { self.nodes = nodes }

        deinit {
            var pending = nodes.compactMap(\.list)
            guard !pending.isEmpty else { return }
            nodes = []
            while var list = pending.popLast() {
                // A list that something else still refers to is not freed here.
                guard isKnownUniquelyReferenced(&list) else { continue }
                for node in list.nodes { if let below = node.list { pending.append(below) } }
                list.nodes = []
            }
        }
    }

    /// Compares in a loop, as trees are freed, and skips what both trees share.
    public static func == (lhs: MathMLNode, rhs: MathMLNode) -> Bool {
        var pending = [(lhs, rhs)]
        while let (a, b) = pending.popLast() {
            guard a.name == b.name, a.text == b.text, a.tokenTextOffset == b.tokenTextOffset, a.attributes == b.attributes else { return false }
            if a.list === b.list { continue }
            guard let left = a.list?.nodes, let right = b.list?.nodes, left.count == right.count else { return false }
            let shared = left.withUnsafeBufferPointer { l in right.withUnsafeBufferPointer { l.baseAddress == $0.baseAddress } }
            if !shared { pending.append(contentsOf: zip(left, right)) }
        }
        return true
    }
}

/// Shows `children` where a printed or dumped node would otherwise show how they are stored.
extension MathMLNode: CustomReflectable {
    public var customMirror: Mirror {
        Mirror(self, children: ["name": name, "attributes": attributes, "children": children, "text": text,
                                "tokenTextOffset": tokenTextOffset as Any], displayStyle: .struct)
    }
}

/// A renderer-specific image operator stretch axis; it does not itself enable stretching.
public enum MathImageStretchDirection: String, Sendable {
    case horizontal, vertical
}

/// An `mglyph` image and its intrinsic size in points, independent of its pixel dimensions.
/// `width` and `height` in the markup override this size; a single dimension preserves its
/// aspect ratio. Percentages and unitless multiples refer to this size.
public struct MathImage: Sendable {
    public let image: CGImage
    public let logicalSize: CGSize
    /// Renderer extension for an image-only `mo`. The `mo`'s `imagestretchdirection`
    /// attribute takes precedence, followed by operator text, then this source hint.
    /// Direction alone never enables stretching: `stretchy="true"` remains required.
    public let stretchDirection: MathImageStretchDirection?
    /// Physical right-side script clearance in intrinsic logical points, added to the
    /// image advance. Finite values in 0...logicalSize.width are accepted; others ignored.
    public let italicCorrection: CGFloat?
    /// Accent attachment x from the physical left image edge in intrinsic logical points.
    /// Finite values in 0...logicalSize.width are accepted; others ignored. It is not mirrored
    /// by RTL placement. Source metrics apply only to a token containing exactly one image.
    public let topAccentAttachment: CGFloat?

    /// Pixels per point. For example, a 40-by-20 image at scale 2 occupies 20-by-10 points.
    /// A nonpositive or nonfinite scale, or a resulting size that is nonpositive or nonfinite,
    /// falls back to one pixel per point.
    public init(_ image: CGImage, scale: CGFloat = 1,
                stretchDirection: MathImageStretchDirection? = nil,
                italicCorrection: CGFloat? = nil, topAccentAttachment: CGFloat? = nil) {
        let pixels = CGSize(width: image.width, height: image.height)
        self.init(image, logicalSize: scale.isFinite && scale > 0
                  ? CGSize(width: pixels.width / scale, height: pixels.height / scale) : pixels,
                  stretchDirection: stretchDirection, italicCorrection: italicCorrection,
                  topAccentAttachment: topAccentAttachment)
    }

    /// An explicit intrinsic size in points, which may have a different aspect ratio from the
    /// pixels. If either dimension is nonpositive or nonfinite, both fall back to pixel dimensions.
    public init(_ image: CGImage, logicalSize: CGSize,
                stretchDirection: MathImageStretchDirection? = nil,
                italicCorrection: CGFloat? = nil, topAccentAttachment: CGFloat? = nil) {
        self.image = image
        let size = logicalSize.width.isFinite && logicalSize.width > 0
            && logicalSize.height.isFinite && logicalSize.height > 0
            ? logicalSize : CGSize(width: image.width, height: image.height)
        self.logicalSize = size
        self.stretchDirection = stretchDirection
        func bounded(_ metric: CGFloat?) -> CGFloat? {
            guard let metric, metric.isFinite, metric >= 0, metric <= size.width else { return nil }
            return metric
        }
        self.italicCorrection = bounded(italicCorrection)
        self.topAccentAttachment = bounded(topAccentAttachment)
    }
}

/// Resolves an `mglyph`'s `src` to its image.
///
/// Layout calls it on the thread that lays out, at most once for each distinct `src` in a
/// formula, and passes `src` as written: resolving it against the document's base URL is left
/// to the host, and so is refusing what the document may not read, since `src` is as untrusted
/// as the markup. Returning nil draws the `mglyph`'s `alt` text instead.
///
/// The original initializer uses one pixel per point. `resolving(_:)` also accepts intrinsic
/// sizing metadata in a `MathImage`. The markup's `width` and `height` take precedence over
/// that size, and one dimension preserves its aspect ratio. All images obey the extent bound.
///
/// A closure has no value to compare, so two providers are equal only when one is a copy of the
/// other: keep one and reuse it, so that equal styles stay equal.
public struct MathImageProvider: Sendable, Equatable {
    /// Boxed, so that copies share an identity.
    private final class Storage: Sendable {
        let image: @Sendable (String) -> MathImage?
        init(_ image: @escaping @Sendable (String) -> MathImage?) { self.image = image }
    }
    private let storage: Storage

    /// Supplies images at one pixel per point, preserving the original provider behavior.
    public init(_ image: @escaping @Sendable (_ source: String) -> CGImage?) {
        storage = Storage { image($0).map { MathImage($0) } }
    }

    private init(storage: Storage) { self.storage = storage }

    /// Supplies images with scale or logical-size metadata. This factory keeps existing
    /// initializer trailing closures, including `{ _ in nil }`, unambiguous.
    public static func resolving(_ image: @escaping @Sendable (_ source: String) -> MathImage?) -> MathImageProvider {
        MathImageProvider(storage: Storage(image))
    }

    func image(_ source: String) -> CGImage? { resolvedImage(source)?.image }
    func resolvedImage(_ source: String) -> MathImage? { storage.image(source) }

    public static func == (lhs: MathImageProvider, rhs: MathImageProvider) -> Bool { lhs.storage === rhs.storage }
}

/// What a layout tells of the elements that its drawing is of. A drawing is the same with each.
public enum MathLinks: Equatable, Hashable, Sendable {
    /// Where the elements with an `id` or an `href` are: `MathLayout.Row.elements`. It has no links.
    case off
    /// Where every element is, and a link for each thing drawn to the element that it is drawn for.
    case elements
    /// Where every element is, and a link for each glyph, or for the glyphs that draw one character, to the
    /// part of an element's text that it draws. Takes more memory than `elements`.
    case characters
}

public struct MathStyle: Equatable, Sendable {
    /// The surrounding text's font size, in points.
    public var fontSize: CGFloat
    public var color: CGColor
    /// `display="block"` (or `displaystyle="true"` at the root).
    public var isDisplay: Bool
    /// PostScript name of an OpenType MATH font. nil, or a font that is not installed, uses the
    /// first that is installed of STIX Two Math, which Apple platforms come with, Latin Modern Math
    /// and Cambria Math, and without those a serif.
    public var fontName: String?
    /// OpenType variation-axis tags (for example 0x77676874 for wght), in user coordinates.
    /// CoreText selects/clamps the font instance; MATH deltas use that instance's actual coordinates.
    public var fontVariations: [UInt32: CGFloat]
    /// Opt-in MATH Device corrections at this fixed number of output pixels per point.
    /// nil ignores Device records. Valid scales are 1/64...64; invalid values act as nil.
    /// PPEM is the nearest integer to the inherited font size times this scale. Layout geometry
    /// is fixed during construction and remains the same when drawn into another context.
    public var mathDeviceScale: CGFloat?
    /// Images for `mglyph` elements with `src`; nil uses their `alt` text. Legacy font/index
    /// glyphs resolve independently of this provider.
    public var imageProvider: MathImageProvider?
    /// What the layout tells of the elements that its drawing is of. See `doc/user-guide.md#links-to-the-source`.
    public var links: MathLinks
    /// The language of the words that Content MathML is drawn with, such as "if". The nearest
    /// `xml:lang` or `lang` in the markup counts before it. nil, and a language without words, is English.
    /// See `doc/user-guide.md#the-language-of-content-mathml`.
    public var locale: Locale?
    public init(fontSize: CGFloat, color: CGColor, isDisplay: Bool = false, fontName: String? = nil,
                imageProvider: MathImageProvider? = nil, fontVariations: [UInt32: CGFloat] = [:],
                mathDeviceScale: CGFloat? = nil, links: MathLinks = .off, locale: Locale? = nil) {
        self.fontSize = fontSize; self.color = color; self.isDisplay = isDisplay; self.fontName = fontName
        self.imageProvider = imageProvider
        self.fontVariations = fontVariations; self.mathDeviceScale = mathDeviceScale
        self.links = links; self.locale = locale
    }
}

/// The engine's bounds on untrusted input. doc/user-guide.md#bounds-and-limitations has the number of
/// each.
public enum MathLimit: String, Sendable {
    /// Levels of elements, one in another.
    case depth
    /// Elements of the formula.
    case nodes
    /// Nodes of an XML document, its comments and text included.
    case markupNodes = "markup-nodes"
    /// Attributes of one element of an XML document.
    case elementAttributes = "element-attributes"
    /// Attributes of all the elements of an XML document.
    case attributes
    /// Namespace declarations that the names of an XML document are looked up in.
    case namespaceWork = "namespace-work"
    /// Elements laid out again to fit nested tables and stretched operators.
    case repeatedNodes = "repeated-nodes"
    /// Text of the formula's tokens.
    case textLength = "text-length"
    /// Grid positions and cell comparisons of the formula's tables.
    case tableWork = "table-work"
    /// Text and parts of rows tried in breaking text into lines.
    case textWork = "text-work"
    /// The formula's width, ascent or descent.
    case extent
    /// Bytes of markup, or of the text and attributes of a tree that an app builds.
    case markupBytes = "markup-bytes"
}

/// Why a formula was not parsed or laid out. The first three cases are about the markup. The others are
/// not: the same markup may be laid out once the installation, the package or its build is another, so
/// an app reports them as its own faults and not as the author's.
public enum MathLayoutError: Error, Equatable, Sendable {
    /// An element the engine does not lay out; callers show `alttext` instead.
    case unsupported(String)
    /// Deeper, larger or longer than one of the engine's bounds on untrusted input, and which.
    case limitExceeded(MathLimit)
    /// Markup that is not MathML the engine can read: an element with the wrong number of
    /// children, or XML that does not parse.
    case invalidMarkup(String)
    /// The font to lay out with cannot be used: the engine cannot read it.
    case fontUnavailable
    /// A defect in the package. Nothing was laid out, and the package can still be used.
    case internalError
    /// The package was built without the parser for this input, which the text names: "MathML" or
    /// "LaTeX".
    case parserUnavailable(String)
}

/// A laid-out formula. Immutable and thread-safe: lay out off the main thread, draw anywhere.
/// doc/user-guide.md#contracts has the package's units, y direction, lifetimes and errors.
///
/// It is one row unless the markup forces a line break or a host width or `math maxwidth` requires one. Its box
/// covers everything it draws, and each row's box everything that row draws, as laid out. A
/// bitmap context moves each glyph onto its pixel grid and on macOS thickens it, so a host that
/// clips to a box leaves the margin around it that doc/user-guide.md#contracts gives.
public final class MathLayout: @unchecked Sendable {
    // Unchecked: the box trees are never mutated after init, and the CoreText fonts and
    // CoreGraphics paths and images they hold are immutable and thread-safe.

    /// Width, and height above (`ascent`) and below (`descent`) the baseline, in points. The
    /// baseline is the first row's: `descent` reaches down through the last row.
    public let width: CGFloat
    public let ascent: CGFloat
    public let descent: CGFloat
    /// The lines of the formula, top to bottom. One, unless the markup forces a break or
    /// a host width or `math maxwidth` requires one.
    public let rows: [Row]
    /// How far the math axis is above the baseline, at the style's font size (the MATH table's
    /// AxisHeight).
    public let axisHeight: CGFloat
    /// The width of the widest unit that cannot break: the narrowest `maximumWidth` at which no row
    /// overflows. When it is more than the `maximumWidth` given, a row is wider than that, and a
    /// host scales the formula. Tables, fractions, radicals and enclosures count as they were laid
    /// out: wrapped as far as the width given asked, and where a row overflows all the same, as far
    /// as they go, so that a formula laid out again at this width fits it. A smaller authored
    /// `maxwidth` must also be removed or enlarged for that retry; this report does not override it.
    public let widestUnbreakableWidth: CGFloat

    /// One line of a formula.
    public struct Row: @unchecked Sendable {
        /// The left end of this row's baseline relative to the layout's baseline origin, y up.
        public let origin: CGPoint
        /// The row's own box: `width` wide, `ascent` above and `descent` below its baseline.
        public let width: CGFloat
        public let ascent: CGFloat
        public let descent: CGFloat
        /// Where the row draws the marked elements, those with an `id` or an `href`, in document
        /// order: what a host needs to follow a click on a link (MathML 3, 6.4.4), or to put an
        /// assistive technology's cursor round a part of the formula.
        ///
        /// An element has a place on each line it is on: on each row it breaks over, and on each
        /// line of a part that wraps, as a numerator or a table cell may. An operator that is
        /// repeated where a line breaks (`linebreakstyle="duplicate"`) has both of its places. An
        /// element that the row does not draw has none: one on another row, in an `mphantom`, not
        /// the selected child of its `maction`, or a space without a background.
        ///
        /// With `MathStyle.links`, every element has its places, with an `id` or without, and one that has a
        /// box and draws nothing, such as an `mspace` or an `mphantom`, has that box.
        public let elements: [Element]
        /// What each thing that the row draws is drawn for, in the order in which it is drawn: empty
        /// unless `MathStyle.links` asks for it.
        public let links: [Link]
        let box: MathBox

        /// Draws this row alone: what a host does to put an inline formula's rows on consecutive
        /// text lines. The row's baseline starts at `baselineOrigin`, in a context whose y axis
        /// points up.
        public func draw(in context: CGContext, baselineOrigin: CGPoint) {
            // The text matrix is no part of the graphics state that is saved, so the host's is
            // put back by hand.
            let textMatrix = context.textMatrix
            context.saveGState()
            defer { context.restoreGState(); context.textMatrix = textMatrix }
            context.textMatrix = .identity
            box.draw(in: context, at: baselineOrigin)
        }
    }

    /// Where a row draws an element with an `id` or an `href`, or with `MathStyle.links` any element.
    public struct Element: Equatable, Sendable {
        /// The element's `id`; nil when it has none, or an empty one.
        public let id: String?
        /// The element's `href`, as the markup has it (`xlink:href` is read as `href`); nil when
        /// it has none, or an empty one.
        public let href: String?
        /// The element's box from the left end of its row's baseline, y up, as `Row.origin` is
        /// from the layout's: the box it was laid out in, made larger to cover what it draws.
        public let frame: CGRect
        /// The element's place in document order, where the root is 0 and every element of the tree
        /// counts; nil without `MathStyle.links`. `MathSource.range(ofElement:)` has its markup.
        public let index: Int?
    }

    /// What a glyph, a rule or another thing that a row draws is drawn for.
    public struct Link: Equatable, Sendable {
        /// The element that draws it, by its place in document order, as `Element.index` is: the
        /// `mfrac` for a fraction bar, the `msqrt` for a radical sign.
        public let element: Int
        /// The part of the element's `text` that it draws, in UTF-16 units. nil for what draws no
        /// text, such as a rule, a radical sign and the quotation marks of an `ms`, and with
        /// `MathLinks.elements`.
        public let text: Range<Int>?
        /// Its box from the left end of its row's baseline, y up: for a glyph, its ink.
        public let frame: CGRect
    }

    /// An element at a point of a layout, or near it: see `elements(at:within:baselineOrigin:)`.
    public struct FoundElement: Equatable, Sendable {
        /// Which of the layout's `rows` has the box that was found.
        public let row: Int
        /// The element, with that box: its `frame` is from the left end of that row's baseline.
        public let element: Element
        /// How far the point is from the box: 0 in it and on its edges.
        public let distance: CGFloat
    }

    /// An insertion line from the first baseline, y up. The offset counts UTF-16 units in the element.
    public struct Caret: Equatable, Sendable {
        public let element: Int
        public let offset: Int
        public let row: Int
        public let line: CGRect
    }

    /// In reading order with character links, otherwise empty. Keep the index to extend a selection.
    public var carets: [Caret] {
        boxes?.carets.map {
            Caret(element: $0.element, offset: $0.offset, row: $0.row,
                  line: CGRect(x: $0.line.x, y: $0.line.y, width: 0, height: $0.line.height))
        } ?? []
    }

    /// The index of the nearest insertion line. At a tie, prefer the left or right side.
    public func nearestCaret(at point: CGPoint, preferRight: Bool = false, baselineOrigin: CGPoint = .zero) -> Int? {
        boxes?.nearest(CGPoint(x: point.x - baselineOrigin.x, y: point.y - baselineOrigin.y), preferRight: preferRight)
    }

    /// Highlights between caret indices, relative to the first baseline, y up.
    public func selectionRects(from anchor: Int, to focus: Int) -> [CGRect] {
        boxes?.selection(anchor, focus) ?? []
    }

    private let boxes: RustElementBoxes?

    /// Lays out `root`, usually a `math` element (whose `display="block"` also selects display
    /// style). Throws `unsupported` for elements outside presentation MathML's common subset.
    ///
    /// Rows are no wider than `maximumWidth`, and the first no wider than `firstRowMaximumWidth`:
    /// the space left on the text line where an inline formula starts. Lines break where the
    /// markup forces them (`linebreak="newline"`, whatever the width) and otherwise at operators,
    /// at relations sooner than sums and at sums sooner than products (MathML 3, 3.1.7). Only a
    /// unit that cannot break makes a row wider: see `widestUnbreakableWidth`.
    /// A top-level `math`'s valid `maxwidth` can further narrow either host width, never enlarge
    /// it. Percentages and unitless multiples use the finite host `maximumWidth` as reference;
    /// absolute and font-relative lengths also work with an unbounded host. See `doc/user-guide.md#line-breaking`.
    public init(_ root: MathMLNode, style: MathStyle, maximumWidth: CGFloat = .infinity,
                firstRowMaximumWidth: CGFloat? = nil) throws {
        let lines = try RustCore.lines(root, style, maximumWidth, firstRowMaximumWidth)
        rows = lines.rows.map {
            Row(origin: $0.origin, width: $0.box.width, ascent: $0.box.ascent, descent: $0.box.descent, elements: $0.elements,
                links: $0.links, box: $0.box)
        }
        width = lines.width; ascent = lines.ascent; descent = lines.descent
        axisHeight = lines.axisHeight; widestUnbreakableWidth = lines.widestUnbreakable
        boxes = lines.boxes
    }

    /// Lets go of the fonts that the package keeps for the next layout: the 16 math fonts that were used last, and
    /// the fonts they fell back to. A layout keeps its own for as long as it lasts. The next layout finds and reads
    /// its font again, so call this after an app has registered or unregistered a font, or to free the memory. Any
    /// thread may call this, also while others lay out.
    public static func emptyFontCache() { RustFonts.emptyCache() }

    /// The elements whose boxes are no farther than `distance` from `point`, in a drawing whose first row's
    /// baseline starts at `baselineOrigin`, y up: the origin that `draw(in:baselineOrigin:)` takes. A finger
    /// needs a `distance`, as a script is smaller than it.
    ///
    /// The closest is first. Of those that are as close, the one that comes later in the document is first,
    /// so that an element is before those that hold it. For the link to follow, take the first with an
    /// `href`. An element with several boxes, as one that breaks over rows has, is there once, with its
    /// closest.
    ///
    /// These are the elements of `rows`: those with an `id` or an `href`, or with `MathStyle.links` every
    /// one. Nothing is found for a point that is not finite, and for a `distance` that is negative or not a
    /// number. An infinite `distance` finds them all. See `doc/user-guide.md#elements-at-a-point`.
    public func elements(at point: CGPoint, within distance: CGFloat = 0, baselineOrigin: CGPoint = .zero) -> [FoundElement] {
        guard let boxes else { return [] }
        let place = CGPoint(x: point.x - baselineOrigin.x, y: point.y - baselineOrigin.y)
        return boxes.at(place, within: distance, count: rows.reduce(0) { $0 + $1.elements.count }).map {
            FoundElement(row: $0.row, element: rows[$0.row].elements[$0.place], distance: $0.distance)
        }
    }

    /// Draws every row at its origin from `baselineOrigin`, the left end of the first row's
    /// baseline unless that row is indented, in a context whose y axis points up.
    public func draw(in context: CGContext, baselineOrigin: CGPoint) {
        for row in rows {
            row.draw(in: context, baselineOrigin: CGPoint(x: baselineOrigin.x + row.origin.x,
                                                          y: baselineOrigin.y + row.origin.y))
        }
    }
}
