import CMathMotif
import Foundation

/// A formula parsed from its markup, with where in the markup each element and each character of its text
/// is. `MathLayout` lays out `node`. With `MathStyle.links`, the layout names an element by its place in
/// document order, and a source has the markup of that element.
///
/// Places are in UTF-16 units from the start of the markup, as `NSRange` has them. A document that is
/// parsed from data has them in its decoded text, without a byte order mark.
public final class MathSource: @unchecked Sendable {
    // Unchecked: the core's object never changes, and any thread may read it.

    /// The formula. A tree that an app changes has no longer the places that the source knows.
    public let node: MathMLNode
    private let source: OpaquePointer

    /// Parses LaTeX math, as `MathMLNode.parse(latex:)` does.
    public convenience init(latex: String) throws(MathSourceError) {
        try self.init(Data(latex.utf8), latex: true)
    }

    /// Parses a MathML document or fragment, as `MathMLNode.parse(xml:)` does.
    public convenience init(xml data: Data) throws(MathSourceError) {
        try self.init(data, latex: false)
    }

    private init(_ data: Data, latex: Bool) throws(MathSourceError) {
        (node, source) = try RustCore.parseWithSource(data, latex: latex).get()
    }

    deinit { mml_source_free(source) }

    /// The markup of the element at `index` in document order, where the root is 0: in MathML from its
    /// start tag through its end tag, and in LaTeX what the element was made from. For an element that the
    /// parser adds and nothing is written for, it is empty and at the place where the element belongs. nil
    /// when there is no such element.
    public func range(ofElement index: Int) -> Range<Int>? {
        var range = MMLRange()
        return index >= 0 && mml_source_element(source, index, &range) ? range.start..<range.end : nil
    }

    /// The markup of a part of an element's `text`, such as `MathLayout.Link.text`. A character that an
    /// entity, a character reference or a LaTeX command stands for has all of it. nil for an element
    /// without text, and when there is no such element.
    public func range(ofText text: Range<Int>, inElement index: Int) -> Range<Int>? {
        var range = MMLRange()
        guard index >= 0, text.lowerBound >= 0 else { return nil }
        return mml_source_text(source, index, text.lowerBound, text.upperBound, &range) ? range.start..<range.end : nil
    }
}

/// Why markup was not parsed, and where.
public struct MathSourceError: Error, Equatable, Sendable {
    /// Why.
    public let error: MathLayoutError
    /// The place in the markup of what is at fault, in UTF-16 units as `MathSource` has them; nil where
    /// the parser knows none, as for an encoding that it cannot read.
    public let offset: Int?
}
