/// The names of digits, punctuation and places, for elementary math. A vocabulary with an empty name
/// here, or without one for a case of a table or for a strike, is left out of a catalog.
public struct MathSpatialWords: Sendable {
    /// Zero through nine. Always ten: a name that the initializer is not given is empty.
    public let digits: [String]
    public let point, comma, space, colon, semicolon: String
    public let column, alignment, fullWidth, carriesOrBorrows: String
    public let alignments: [MathStackAlignment: String]
    public let locations: [CarryLocation: String]
    public let strikes: [String: String]
    public let frames: [LongDivision: String]

    public init(digits: [String], point: String, comma: String, space: String, colon: String,
                semicolon: String, column: String, alignment: String, fullWidth: String,
                carriesOrBorrows: String, alignments: [MathStackAlignment: String],
                locations: [CarryLocation: String], strikes: [String: String], frames: [LongDivision: String]) {
        self.digits = (0..<10).map { digits.indices.contains($0) ? digits[$0] : "" }
        self.point = point; self.comma = comma; self.space = space
        self.colon = colon; self.semicolon = semicolon
        self.column = column; self.alignment = alignment; self.fullWidth = fullWidth
        self.carriesOrBorrows = carriesOrBorrows
        self.alignments = alignments; self.locations = locations
        self.strikes = strikes; self.frames = frames
    }
}

public extension MathVocabulary {
    static func column(_ number: Int) -> String {
        phrase(spatial.column, number < 0 ? symbols.minus : "", String(number.magnitude)) + ":"
    }

    static func alignment(_ align: MathStackAlignment) -> String {
        phrase(spatial.alignment, spatial.alignments[align] ?? "")
    }
}
