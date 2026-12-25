import Foundation

extension MathMLNode {
    /// Parses LaTeX math using the shared layout and speech tree.
    public static func parse(latex: String) throws -> MathMLNode {
        try RustCore.parse(Data(latex.utf8), latex: true)
    }

    /// Parses a MathML document or fragment (`<math>…</math>`), for callers that have no DOM of
    /// their own. The Rust core reads the XML, with the system's libxml2 or, when it is built with
    /// `MATH_MOTIF_XML=rust`, with a parser in Rust. Foundation decodes the legacy encoding that an
    /// XML declaration names, unless the core is built with `MATH_MOTIF_ENCODINGS=rust`.
    ///
    /// Namespaces are resolved and dropped, so a prefixed `<m:math>` reads the same. Only XML's
    /// predefined and numeric character references are known. Document type declarations are
    /// refused in every encoding, so no entity can expand and nothing external loads; depth and
    /// node count are bounded. An `mglyph` in a token becomes a child and one U+FFFC in the
    /// token's text, as `MathMLNode` describes.
    public static func parse(xml data: Data) throws -> MathMLNode {
        try RustCore.parse(data)
    }
}
