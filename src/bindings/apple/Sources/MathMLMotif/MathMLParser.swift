import Foundation

extension MathMLNode {
    /// Parses LaTeX math using the shared layout and speech tree.
    public static func parse(latex: String) throws -> MathMLNode {
        try RustCore.parse(Data(latex.utf8), latex: true)
    }

    /// Parses a MathML document or fragment (`<math>…</math>`) with Foundation's `XMLParser`,
    /// for callers that have no DOM of their own. Namespaces are resolved and dropped, so a
    /// prefixed `<m:math>` reads the same. Only XML's predefined and numeric character
    /// references are known. Document type declarations are refused (in an encoding that hides
    /// one from the search for it, whatever it declares is), so no entity can expand and
    /// nothing external loads; depth and node count are bounded. An `mglyph` in a token
    /// becomes a child and one U+FFFC in the token's text, as `MathMLNode` describes.
    public static func parse(xml data: Data) throws -> MathMLNode {
        try RustCore.parse(data)
    }
}
