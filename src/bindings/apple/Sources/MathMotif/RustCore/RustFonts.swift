import CMathMotif
import CoreText
import Foundation

/// One font as both sides have it: CoreText's, which finds and draws it, and the core's, which shapes
/// and measures with the same bytes.
final class RustFace: @unchecked Sendable {
    // Unchecked: both are immutable and thread-safe.

    /// At 1 point.
    let font: CTFont
    let face: OpaquePointer

    /// nil when the core cannot read the font.
    init?(_ font: CTFont) {
        self.font = CTFontCreateCopyWithAttributes(font, 1, nil, nil)
        guard let face = Self.fromFile(self.font) ?? Self.fromTables(self.font) else { return nil }
        self.face = face
    }

    deinit { mml_face_release(face) }

    private static func variations(_ font: CTFont) -> [MMLVariation] {
        (CTFontCopyVariation(font) as? [NSNumber: NSNumber] ?? [:]).map { MMLVariation(tag: $0.key.uint32Value, value: $0.value.doubleValue) }
            .sorted { $0.tag < $1.tag }
    }

    /// The face of the font's own file, mapped rather than read.
    private static func fromFile(_ font: CTFont) -> OpaquePointer? {
        guard let url = CTFontCopyAttribute(font, kCTFontURLAttribute) as? URL,
              let data = try? NSData(contentsOf: url, options: .alwaysMapped) else { return nil }
        let name = CTFontCopyPostScriptName(font) as String
        let bytes = data.bytes.assumingMemoryBound(to: UInt8.self)
        var index = RustCore.with(name) { mml_font_index_named(bytes, data.length, $0) }
        // An instance of a variable font has a name of its own, which no face of the file has.
        if index < 0 { index = self.index(of: font, in: data) }
        guard index >= 0 else { return nil }
        return face(data, index: UInt32(index), font)
    }

    /// Which face of a font file or collection has the tables that tell `font` from its others, or -1.
    private static func index(of font: CTFont, in data: NSData) -> Int64 {
        let bytes = UnsafeRawBufferPointer(start: data.bytes, count: data.length)
        func number(_ place: Int) -> Int { place + 4 <= bytes.count ? Int(UInt32(bigEndian: bytes.loadUnaligned(fromByteOffset: place, as: UInt32.self))) : 0 }
        guard number(0) == 0x74746366 /* ttcf */ else { return 0 }
        let telling = [0x6E616D65 /* name */, 0x636D6170 /* cmap */, 0x68656164 /* head */, 0x47535542 /* GSUB */]
            .map { (tag: $0, data: CTFontCopyTable(font, CTFontTableTag($0), []) as Data?) }
        let found = (0..<min(number(8), 1_024)).first { index in
            let start = number(12 + 4 * index)
            var tables: [Int: (offset: Int, length: Int)] = [:]
            for entry in 0..<number(start + 4) >> 16 { tables[number(start + 12 + 16 * entry)] = (number(start + 20 + 16 * entry), number(start + 24 + 16 * entry)) }
            return !tables.isEmpty && telling.allSatisfy { tag, data in
                guard let data, let table = tables[tag] else { return data == nil && tables[tag] == nil }
                return table.length == data.count && table.offset + table.length <= bytes.count
                    && data.elementsEqual(bytes[table.offset..<table.offset + table.length])
            }
        }
        return found.map(Int64.init) ?? -1
    }

    /// The face of a font file put together from the font's tables, for a font that has no file or not
    /// one that this process may read.
    private static func fromTables(_ font: CTFont) -> OpaquePointer? {
        guard let tags = CTFontCopyAvailableTables(font, []) else { return nil }
        var tables: [(tag: UInt32, data: Data)] = []
        for index in 0..<CFArrayGetCount(tags) {
            let tag = UInt32(UInt(bitPattern: CFArrayGetValueAtIndex(tags, index)))
            if let data = CTFontCopyTable(font, tag, []) { tables.append((tag, data as Data)) }
        }
        guard !tables.isEmpty else { return nil }
        tables.sort { $0.tag < $1.tag }
        var file = Data()
        func append<T: FixedWidthInteger>(_ value: T) { withUnsafeBytes(of: value.bigEndian) { file.append(contentsOf: $0) } }
        append(tables.contains { $0.tag == 0x43464620 || $0.tag == 0x43464632 } ? UInt32(0x4F54544F) : 0x00010000)
        append(UInt16(tables.count))
        for _ in 0..<3 { append(UInt16(0)) }
        var offset = 12 + 16 * tables.count
        for table in tables {
            append(table.tag); append(UInt32(0)); append(UInt32(offset)); append(UInt32(table.data.count))
            offset += (table.data.count + 3) & ~3
        }
        for table in tables {
            file.append(table.data)
            file.append(Data(count: -table.data.count & 3))
        }
        return face(file as NSData, index: 0, font)
    }

    /// What a face keeps: the bytes, and the font at its design size to measure glyphs by.
    private final class Kept: Sendable {
        nonisolated(unsafe) let data: NSData, font: CTFont

        init(_ data: NSData, _ font: CTFont) {
            self.data = data
            self.font = CTFontCreateCopyWithAttributes(font, CGFloat(CTFontGetUnitsPerEm(font)), nil, nil)
        }
    }

    /// Tables of glyphs that the core cannot measure: PingFang's outlines, and Apple Color Emoji's pictures.
    private static let unread: [CTFontTableTag] = [0x6876676C /* hvgl */, 0x73626978 /* sbix */]

    private static let measuresOutlines = RustCore.has(MML_FEATURE_OUTLINE_INK)

    private static func face(_ data: NSData, index: UInt32, _ font: CTFont) -> OpaquePointer? {
        let variations = variations(font)
        let isUnread = !measuresOutlines || unread.contains { CTFontCopyTable(font, $0, []) != nil }
        let bytes = MMLFontData(bytes: data.bytes.assumingMemoryBound(to: UInt8.self), length: data.length,
                                release: { Unmanaged<Kept>.fromOpaque($0!).release() },
                                ink: isUnread ? { context, glyph, ink in
                                    var glyph = glyph
                                    let rect = CTFontGetBoundingRectsForGlyphs(Unmanaged<Kept>.fromOpaque(context!).takeUnretainedValue().font,
                                                                               .default, &glyph, nil, 1)
                                    guard !rect.isNull else { return false }
                                    if rect.isEmpty {
                                        guard !RustFace.measuresOutlines else { return false }
                                        ink!.pointee = MMLRect(x: 0, y: 0, width: 0, height: 0)
                                        return true
                                    }
                                    ink!.pointee = MMLRect(x: rect.minX, y: rect.minY, width: rect.width, height: rect.height)
                                    return true
                                } : nil,
                                context: Unmanaged.passRetained(Kept(data, font)).toOpaque(),
                                outline: isUnread ? { context, glyph, path, add in
                                    let font = Unmanaged<Kept>.fromOpaque(context!).takeUnretainedValue().font
                                    guard let outline = CTFontCreatePathForGlyph(font, glyph, nil) else { return false }
                                    outline.applyWithBlock { element in
                                        var added = RustFace.pathElement(element.pointee)
                                        add!(path, &added, 1)
                                    }
                                    return true
                                } : nil)
        return mml_face_new(bytes, index, variations, variations.count)
    }

    private static func pathElement(_ element: CGPathElement) -> MMLPathElement {
        func point(_ index: Int) -> MMLPoint { MMLPoint(x: element.points[index].x, y: element.points[index].y) }
        let none = MMLPoint(x: 0, y: 0)
        switch element.type {
        case .moveToPoint: return MMLPathElement(verb: MML_PATH_VERB_MOVE.rawValue, points: (point(0), none, none))
        case .addLineToPoint: return MMLPathElement(verb: MML_PATH_VERB_LINE.rawValue, points: (point(0), none, none))
        case .addQuadCurveToPoint: return MMLPathElement(verb: MML_PATH_VERB_QUAD.rawValue, points: (point(0), point(1), none))
        case .addCurveToPoint: return MMLPathElement(verb: MML_PATH_VERB_CURVE.rawValue, points: (point(0), point(1), point(2)))
        default: return MMLPathElement(verb: MML_PATH_VERB_CLOSE.rawValue, points: (none, none, none))
        }
    }
}

/// The fonts a formula is laid out with: the math font, and those CoreText falls back to for characters
/// it lacks.
final class RustFonts: @unchecked Sendable {
    // Unchecked: the lock guards what changes.

    /// What the core asks for fonts. It outlives this object's `fonts` by its own reference.
    private final class Source: @unchecked Sendable {
        let base: CTFont
        private let lock = NSLock()
        private var faces: [String: RustFace?] = [:]
        private var characters: [UInt32: RustFace?] = [:]
        private struct NamedFont: Hashable { let name: String; let bold: Bool; let italic: Bool }
        private var named: [NamedFont: RustFace?] = [:]
        private var known: [OpaquePointer: RustFace] = [:]

        init(_ primary: RustFace) {
            base = primary.font
            known[primary.face] = primary
        }

        func font(_ face: OpaquePointer) -> CTFont? { lock.withLock { known[face]?.font } }

        func face(for character: UInt32) -> RustFace? {
            guard let scalar = Unicode.Scalar(character) else { return nil }
            if let found = lock.withLock({ characters[character] }) { return found }
            let text = String(scalar) as CFString
            let range = CFRange(location: 0, length: CFStringGetLength(text))
            var font = CTFontCreateForString(base, text, range)
            // The core asks for a letter that the math font has when that font cannot join it to the rest of
            // its word, as Noto Sans Math cannot. STIX Two Math has no Arabic letters, so CoreText looks past it.
            if CTFontCopyPostScriptName(font) == CTFontCopyPostScriptName(base) {
                font = CTFontCreateForString(CTFontCreateWithName("STIXTwoMath-Regular" as CFString, 1, nil), text, range)
            }
            // LastResort draws a box for any character, as the core does without a face.
            let result = CTFontCopyPostScriptName(font) as String == "LastResort" ? nil : face(font)
            lock.withLock {
                if characters.count >= 4_096 { characters.removeAll() }
                characters[character] = .some(result)
            }
            return result
        }

        func face(named name: String, bold: Bool, italic: Bool) -> RustFace? {
            let key = NamedFont(name: name, bold: bold, italic: italic)
            if let found = lock.withLock({ named[key] }) { return found }
            let result = LegacyGlyphFonts().font(name: name, bold: bold, italic: italic, size: 1).flatMap(face)
            lock.withLock {
                if named.count >= 128 { named.removeAll() }
                named[key] = .some(result)
            }
            return result
        }

        /// One face for each font, kept: there are no more than the system has installed.
        private func face(_ font: CTFont) -> RustFace? {
            let url = CTFontCopyAttribute(font, kCTFontURLAttribute) as? URL
            let key = "\(CTFontCopyPostScriptName(font))|\(url?.absoluteString ?? "")|\(CTFontCopyVariation(font) as NSDictionary? ?? [:])"
            if let found = lock.withLock({ faces[key] }) { return found }
            let face = RustFace(font)
            return lock.withLock {
                // Another thread may have been first.
                if let found = faces[key] { return found }
                faces[key] = .some(face)
                if let face { known[face.face] = face }
                return face
            }
        }
    }

    let fonts: OpaquePointer
    private let source: Source

    private init?(_ font: CTFont) {
        guard let primary = RustFace(font) else { return nil }
        source = Source(primary)
        var fallback = MMLFallback(
            context: Unmanaged.passRetained(source).toOpaque(),
            face_for: { context, character in
                mml_face_retain(Unmanaged<Source>.fromOpaque(context!).takeUnretainedValue().face(for: character)?.face)
            },
            face_named: { context, name, bold, italic in
                mml_face_retain(Unmanaged<Source>.fromOpaque(context!).takeUnretainedValue()
                    .face(named: RustCore.string(name), bold: bold, italic: italic)?.face)
            },
            release: { Unmanaged<Source>.fromOpaque($0!).release() })
        var face: OpaquePointer? = primary.face
        guard let fonts = mml_fonts_new(&face, 1, &fallback) else { return nil }
        self.fonts = fonts
    }

    deinit { mml_fonts_free(fonts) }

    /// CoreText's font for a face of a layout with these fonts, at 1 point.
    func font(_ face: OpaquePointer) -> CTFont? { source.font(face) }

    private struct SizedFont: Hashable { let face: OpaquePointer; let size: Double }
    private let sizedLock = NSLock()
    private var sized: [SizedFont: CTFont] = [:]

    /// `font(_:)` at `size` points. Formulas in one text share a few sizes, so 64 are kept:
    /// CoreText takes longer to make a font than this takes to look one up.
    func font(_ face: OpaquePointer, size: Double) -> CTFont? {
        let key = SizedFont(face: face, size: size)
        if let known = sizedLock.withLock({ sized[key] }) { return known }
        guard let base = source.font(face) else { return nil }
        let font = CTFontCreateCopyWithAttributes(base, size, nil, nil)
        sizedLock.withLock {
            if sized.count >= 64 { sized.removeAll() }
            sized[key] = font
        }
        return font
    }

    /// What tells one math font from another, so that equal ones are read once.
    private struct Key: Hashable {
        let name: String
        let variations: [MathFont.Variation]
    }

    private static let cacheLock = NSLock()
    nonisolated(unsafe) private static var cache = RecentlyUsed<Key, RustFonts>(capacity: 16)

    /// The fonts for the math font of this name and these settings, kept for the next layout. nil when the core
    /// cannot read it.
    static func named(_ name: String?, variations: [UInt32: CGFloat]) -> RustFonts? {
        let key = Key(name: name ?? "", variations: MathFont.Variation.effective(variations))
        let (known, emptied) = cacheLock.withLock { (cache.value(for: key), cache.emptied) }
        if let known { return known }
        guard let fonts = RustFonts(MathFont.named(name, variations: key.variations).base) else { return nil }
        let (kept, oldest) = cacheLock.withLock { () -> (RustFonts, RustFonts?) in
            // What was read before the cache was emptied is not for a layout after it.
            guard cache.emptied == emptied else { return (fonts, nil) }
            // Another thread may have been first.
            if let known = cache.value(for: key) { return (known, nil) }
            return (fonts, cache.add(fonts, for: key))
        }
        // What is not kept ends after the lock, since the end of a font may take a while.
        withExtendedLifetime((fonts, oldest)) {}
        return kept
    }

    /// Lets go of the fonts that are kept for the next layout. Those in use end with their last user.
    static func emptyCache() {
        // They end after the lock.
        let kept = cacheLock.withLock { cache.empty() }
        withExtendedLifetime(kept) {}
    }
}

/// Up to `capacity` values. A new one takes the place of the one that was not used for the longest.
struct RecentlyUsed<Key: Equatable, Value> {
    let capacity: Int
    /// The one that was used last is at the end.
    private var entries: [(key: Key, value: Value)] = []
    /// How many times it was emptied.
    private(set) var emptied = 0

    init(capacity: Int) { self.capacity = capacity }

    mutating func value(for key: Key) -> Value? {
        guard let index = entries.lastIndex(where: { $0.key == key }) else { return nil }
        if index < entries.count - 1 { entries.append(entries.remove(at: index)) }
        return entries.last?.value
    }

    /// Adds what it does not have, and returns what goes for it.
    mutating func add(_ value: Value, for key: Key) -> Value? {
        let oldest = entries.count >= capacity ? entries.removeFirst().value : nil
        entries.append((key, value))
        return oldest
    }

    /// Returns what it had.
    mutating func empty() -> [Value] {
        defer { entries = [] }
        emptied += 1
        return entries.map(\.value)
    }
}
