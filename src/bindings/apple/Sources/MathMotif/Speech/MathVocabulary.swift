/// The four corners of an `mmultiscripts` base, independent of reading order.
public enum MathScriptPosition: CaseIterable, Sendable {
    case rightSubscript, rightSuperscript, leftSubscript, leftSuperscript
}

/// One language's way of reading a formula aloud. The speaker walks the tree and hands each
/// construct's spoken parts to these functions, so every language puts its own words in its own
/// order: "x squared" is "x au carré", "x vector" is "vecteur x". Nothing here is optional but
/// the names that `MathSymbols` and `MathAccents` say may be empty and the functions that have a default in
/// the vocabulary's own words: a language that lacked a phrase would otherwise borrow another's in the
/// middle of a reading.
public protocol MathVocabulary: Sendable {
    /// BCP 47 tag of the language.
    static var language: String { get }
    static var symbols: MathSymbols { get }
    static var accents: MathAccents { get }
    static var spatial: MathSpatialWords { get }
    /// Ordinals for the roots of indices: "4" to "fourth". An index without one is read by `root`. A
    /// vocabulary with an empty ordinal is left out of a catalog.
    static var ordinalRoots: [String: String] { get }
    /// Join already-read parts. Empty parts represent content omitted by the traversal budgets.
    /// Implementations must not re-read source nodes or automatically translate author text.
    static func phrase(_ parts: [String]) -> String
    /// Compose an accent with its already-read base, allowing language-specific joining.
    static func accent(_ accent: MathAccent, on base: String) -> String
    static func column(_ number: Int) -> String
    static func alignment(_ alignment: MathStackAlignment) -> String
    static func ordinalRoot(_ radicand: String, ordinal: String) -> String

    /// `simple` when both parts are single tokens, which speech need not bracket.
    static func fraction(_ numerator: String, _ denominator: String, simple: Bool) -> String
    static func squared(_ base: String) -> String
    static func cubed(_ base: String) -> String
    /// Compose a bounded sequence of primes in one pass. `count` is positive and at most four
    /// times the already-consumed source-text budget; avoid repeated concatenation of the base.
    static func primed(_ base: String, count: Int) -> String
    /// `simple` when the exponent is a single token, so the listener hears where it ends.
    static func power(_ base: String, _ exponent: String, simple: Bool) -> String
    static func subscripted(_ base: String, _ script: String) -> String
    /// `closed` marks the end of a radicand that is more than a single token.
    static func squareRoot(_ radicand: String, closed: Bool) -> String
    static func cubeRoot(_ radicand: String) -> String
    static func root(_ radicand: String, index: String) -> String
    static func under(_ base: String, _ script: String) -> String
    static func over(_ base: String, _ script: String) -> String
    static func limits(_ base: String, from lower: String, to upper: String) -> String
    /// One script at a named corner; compound readings explicitly mark their end.
    static func script(_ script: String, position: MathScriptPosition, simple: Bool) -> String
    static func table(rows: Int) -> String
    /// Introduces row `number`, from 1, of a table or of a stack.
    static func row(_ number: Int) -> String

    // Elementary math: a stack of digit rows, or a long division, read row by row.

    /// Opens an `mstack` of `rows` digit rows; its lines and carries are announced but not counted.
    static func stack(rows: Int) -> String
    static var endStack: String { get }
    /// An `msline`.
    static var line: String { get }
    /// Compose a group of carries or borrows written above the next row, listed left to right.
    static func carries(_ carries: String) -> String
    /// A column without a carry, or a row without digits.
    static var blank: String { get }
    /// A carry whose `crossout` strikes the annotated column’s digit.
    static func crossedOut(_ carry: String) -> String
    /// Opens an `mlongdiv` with `rows` digit rows of working under its dividend.
    static func longDivision(rows: Int) -> String
    static func divisor(_ divisor: String) -> String
    static func dividend(_ dividend: String) -> String
    static func result(_ result: String) -> String
    static var endLongDivision: String { get }

    // Each of these has a default, in the words of the functions above.

    /// Introduces line `number`, from 1, of several equations: "line 1:". `row` by default.
    static func equationLine(_ number: Int) -> String
    /// The label of an equation, read after the equation: "label 1". The label alone by default.
    static func label(_ label: String) -> String
    /// A binomial coefficient, `upper` over `lower` in parentheses: "n choose k". `simple` when both are single
    /// tokens and nothing follows that could be heard as part of them. A `fraction` in parentheses by default.
    static func binomial(_ upper: String, _ lower: String, simple: Bool) -> String
    /// One part above another with no line between them and no parentheses around them: "n above k". `simple` as
    /// for `binomial`. A `fraction` by default.
    static func above(_ upper: String, _ lower: String, simple: Bool) -> String
    /// Content that is struck out: "crossed out x". `simple` when it is a single token and nothing follows that
    /// could be heard as part of it. The content alone by default.
    static func struck(_ content: String, simple: Bool) -> String
    /// Content with a box around it: "boxed x". `simple` as for `struck`. The content alone by default.
    static func boxed(_ content: String, simple: Bool) -> String
    /// The `count` cases of a definition by cases, each introduced by `caseLine`, without the brace before them:
    /// "2 cases case 1: ...". `last` when nothing follows them in the formula, so that speech need not say where
    /// they end. A `table` after the name of the brace by default.
    static func cases(_ cases: String, count: Int, last: Bool) -> String
    /// Introduces case `number`, from 1: "case 1:". `row` by default.
    static func caseLine(_ number: Int) -> String
    /// Two or more conditions under an operator, with a comma between each: "conditions ... end conditions". What
    /// follows is the operand, so say where they end. The conditions alone by default.
    static func conditions(_ conditions: String) -> String
    /// A base of more than one part that a brace, or what is over or under it, belongs to: "quantity a plus b end
    /// quantity". The base alone by default.
    static func quantity(_ base: String) -> String
    /// `base` with `script` over it, where that is neither a limit nor an accent: "goes to with f above". `over` by default.
    static func withAbove(_ base: String, _ script: String) -> String
    /// `base` with `script` under it, likewise: "goes to with f below". `under` by default.
    static func withBelow(_ base: String, _ script: String) -> String
}

public extension MathVocabulary {
    /// Convenience for one prime; traversal uses the counted composition hook.
    static func primed(_ base: String) -> String { primed(base, count: 1) }
    static func accent(_ accent: MathAccent, on base: String) -> String { accent.reading(on: base) }
    /// The parts that say something, a space apart: an operand the bounds left out leaves no gap.
    static func phrase(_ parts: String...) -> String { phrase(parts) }
    static func phrase(_ parts: [String]) -> String { parts.lazy.filter { !$0.isEmpty }.joined(separator: " ") }
    static func equationLine(_ number: Int) -> String { row(number) }
    static func label(_ label: String) -> String { label }
    static func binomial(_ upper: String, _ lower: String, simple: Bool) -> String {
        phrase([symbols.openParen, fraction(upper, lower, simple: simple), symbols.closeParen])
    }
    static func above(_ upper: String, _ lower: String, simple: Bool) -> String { fraction(upper, lower, simple: simple) }
    static func struck(_ content: String, simple: Bool) -> String { content }
    static func boxed(_ content: String, simple: Bool) -> String { content }
    static func cases(_ cases: String, count: Int, last: Bool) -> String { phrase([symbols.openBrace, table(rows: count), cases]) }
    static func caseLine(_ number: Int) -> String { row(number) }
    static func conditions(_ conditions: String) -> String { conditions }
    static func quantity(_ base: String) -> String { base }
    static func withAbove(_ base: String, _ script: String) -> String { over(base, script) }
    static func withBelow(_ base: String, _ script: String) -> String { under(base, script) }
}

/// The names of operators, relations and fences in one language. A struct rather than a table by
/// character: its initializer does not compile with a name missing, except for those that may be empty, and
/// characters that read alike share one, so a language cannot name the minus sign and forget the hyphen.
public struct MathSymbols: Sendable {
    public var plus, minus, plusOrMinus, minusOrPlus, times, dividedBy, slash, equals, notEqual, less, greater: String
    public var lessOrEqual, greaterOrEqual, approximately, equivalent, similar, proportional, rightArrow, leftArrow: String
    public var implies, ifAndOnlyIf, element, notElement, subset, subsetOrEqual, union, intersection, sum, product: String
    public var integral, contourIntegral, partial, nabla, squareRoot, prime, doublePrime, factorial, percent, degrees: String
    public var infinity, openParen, closeParen, openBracket, closeBracket, openBrace, closeBrace, verticalBar: String
    public var doubleVerticalBar, openAngle, closeAngle, ellipsis, forAll, exists, not, and, or: String
    // Each of these may be empty: the symbol is then read as it is written.
    public var parallel, perpendicular, bottom, top, congruent, asymptoticallyEqual, muchLess, muchGreater: String
    public var mapsTo, leftRightArrow, upArrow, downArrow, emptySet, setMinus, superset, supersetOrEqual: String
    public var properSubset, circledPlus, circledTimes, composed, bigUnion, bigIntersection, directSum: String
    public var coproduct, doubleIntegral, tripleIntegral, hBar, scriptL, realPart, imaginaryPart, aleph: String
    public var angle, leftFloor, rightFloor, leftCeiling, rightCeiling, proves, models, therefore, because: String
    public var dagger, precedes, succeeds, verticalEllipsis, diagonalEllipsis: String
    /// What "!" is over, under or beside a base, where it is no `factorial`.
    public var exclamationMark: String

    public init(
        plus: String, minus: String, plusOrMinus: String,
        minusOrPlus: String, times: String, dividedBy: String,
        slash: String, equals: String, notEqual: String,
        less: String, greater: String, lessOrEqual: String,
        greaterOrEqual: String, approximately: String, equivalent: String,
        similar: String, proportional: String, rightArrow: String,
        leftArrow: String, implies: String, ifAndOnlyIf: String,
        element: String, notElement: String, subset: String,
        subsetOrEqual: String, union: String, intersection: String,
        sum: String, product: String, integral: String,
        contourIntegral: String, partial: String, nabla: String,
        squareRoot: String, prime: String, doublePrime: String,
        factorial: String, percent: String, degrees: String,
        infinity: String, openParen: String, closeParen: String,
        openBracket: String, closeBracket: String, openBrace: String,
        closeBrace: String, verticalBar: String, doubleVerticalBar: String,
        openAngle: String, closeAngle: String, ellipsis: String,
        forAll: String, exists: String, not: String,
        and: String, or: String,
        parallel: String = "", perpendicular: String = "", bottom: String = "",
        top: String = "", congruent: String = "", asymptoticallyEqual: String = "",
        muchLess: String = "", muchGreater: String = "", mapsTo: String = "",
        leftRightArrow: String = "", upArrow: String = "", downArrow: String = "",
        emptySet: String = "", setMinus: String = "", superset: String = "",
        supersetOrEqual: String = "", properSubset: String = "", circledPlus: String = "",
        circledTimes: String = "", composed: String = "", bigUnion: String = "",
        bigIntersection: String = "", directSum: String = "", coproduct: String = "",
        doubleIntegral: String = "", tripleIntegral: String = "", hBar: String = "",
        scriptL: String = "", realPart: String = "", imaginaryPart: String = "",
        aleph: String = "", angle: String = "", leftFloor: String = "",
        rightFloor: String = "", leftCeiling: String = "", rightCeiling: String = "",
        proves: String = "", models: String = "", therefore: String = "",
        because: String = "", dagger: String = "", precedes: String = "",
        succeeds: String = "", verticalEllipsis: String = "", diagonalEllipsis: String = "",
        exclamationMark: String = ""
    ) {
        self.plus = plus
        self.minus = minus
        self.plusOrMinus = plusOrMinus
        self.minusOrPlus = minusOrPlus
        self.times = times
        self.dividedBy = dividedBy
        self.slash = slash
        self.equals = equals
        self.notEqual = notEqual
        self.less = less
        self.greater = greater
        self.lessOrEqual = lessOrEqual
        self.greaterOrEqual = greaterOrEqual
        self.approximately = approximately
        self.equivalent = equivalent
        self.similar = similar
        self.proportional = proportional
        self.rightArrow = rightArrow
        self.leftArrow = leftArrow
        self.implies = implies
        self.ifAndOnlyIf = ifAndOnlyIf
        self.element = element
        self.notElement = notElement
        self.subset = subset
        self.subsetOrEqual = subsetOrEqual
        self.union = union
        self.intersection = intersection
        self.sum = sum
        self.product = product
        self.integral = integral
        self.contourIntegral = contourIntegral
        self.partial = partial
        self.nabla = nabla
        self.squareRoot = squareRoot
        self.prime = prime
        self.doublePrime = doublePrime
        self.factorial = factorial
        self.percent = percent
        self.degrees = degrees
        self.infinity = infinity
        self.openParen = openParen
        self.closeParen = closeParen
        self.openBracket = openBracket
        self.closeBracket = closeBracket
        self.openBrace = openBrace
        self.closeBrace = closeBrace
        self.verticalBar = verticalBar
        self.doubleVerticalBar = doubleVerticalBar
        self.openAngle = openAngle
        self.closeAngle = closeAngle
        self.ellipsis = ellipsis
        self.forAll = forAll
        self.exists = exists
        self.not = not
        self.and = and
        self.or = or
        self.parallel = parallel
        self.perpendicular = perpendicular
        self.bottom = bottom
        self.top = top
        self.congruent = congruent
        self.asymptoticallyEqual = asymptoticallyEqual
        self.muchLess = muchLess
        self.muchGreater = muchGreater
        self.mapsTo = mapsTo
        self.leftRightArrow = leftRightArrow
        self.upArrow = upArrow
        self.downArrow = downArrow
        self.emptySet = emptySet
        self.setMinus = setMinus
        self.superset = superset
        self.supersetOrEqual = supersetOrEqual
        self.properSubset = properSubset
        self.circledPlus = circledPlus
        self.circledTimes = circledTimes
        self.composed = composed
        self.bigUnion = bigUnion
        self.bigIntersection = bigIntersection
        self.directSum = directSum
        self.coproduct = coproduct
        self.doubleIntegral = doubleIntegral
        self.tripleIntegral = tripleIntegral
        self.hBar = hBar
        self.scriptL = scriptL
        self.realPart = realPart
        self.imaginaryPart = imaginaryPart
        self.aleph = aleph
        self.angle = angle
        self.leftFloor = leftFloor
        self.rightFloor = rightFloor
        self.leftCeiling = leftCeiling
        self.rightCeiling = rightCeiling
        self.proves = proves
        self.models = models
        self.therefore = therefore
        self.because = because
        self.dagger = dagger
        self.precedes = precedes
        self.succeeds = succeeds
        self.verticalEllipsis = verticalEllipsis
        self.diagonalEllipsis = diagonalEllipsis
        self.exclamationMark = exclamationMark
    }
}

/// An accent's name and the side of its base it is said on: "x hat", but "vecteur x".
public enum MathAccent: Sendable {
    case after(String), before(String)

    public func reading(on base: String) -> String {
        switch self {
        case .after(let name): base.isEmpty ? name : "\(base) \(name)"
        case .before(let name): base.isEmpty ? name : "\(name) \(base)"
        }
    }
}

/// The recognized over- and under-accents in one language.
public struct MathAccents: Sendable {
    public var hat, tilde, bar, underbar, dot, doubleDot, vector, check, breve, overbrace, underbrace: MathAccent
    // Each of these may have an empty name: the accent is then read as any other script over its base.
    public var acute, grave, ring, leftArrow, leftRightArrow: MathAccent

    public init(
        hat: MathAccent, tilde: MathAccent, bar: MathAccent,
        underbar: MathAccent, dot: MathAccent, doubleDot: MathAccent,
        vector: MathAccent, check: MathAccent, breve: MathAccent,
        overbrace: MathAccent, underbrace: MathAccent,
        acute: MathAccent = .after(""), grave: MathAccent = .after(""), ring: MathAccent = .after(""),
        leftArrow: MathAccent = .after(""), leftRightArrow: MathAccent = .after("")
    ) {
        self.hat = hat
        self.tilde = tilde
        self.bar = bar
        self.underbar = underbar
        self.dot = dot
        self.doubleDot = doubleDot
        self.vector = vector
        self.check = check
        self.breve = breve
        self.overbrace = overbrace
        self.underbrace = underbrace
        self.acute = acute
        self.grave = grave
        self.ring = ring
        self.leftArrow = leftArrow
        self.leftRightArrow = leftRightArrow
    }
}
