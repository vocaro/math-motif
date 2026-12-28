//! What each operator, function, constant and constructor of Content MathML is drawn as.
//!
//! An entry has both names of an operator: that of MathML 3's empty element, and its content
//! dictionary's name with the symbol there, which Strict Content MathML uses. So a formula is drawn
//! the same whichever it is written in.

use super::build::Level;

/// How an operator is drawn with its arguments.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    /// Its text alone: it takes no arguments.
    Constant,
    /// Its text between each two of its arguments. One that is `associative` needs no parentheses
    /// around an argument that it made itself. `large` is its form over a domain, if it has one.
    Infix { level: Level, associative: bool, large: &'static str },
    /// Its text before its one argument.
    Prefix,
    /// Its text and then this one before the argument: the nabla of a divergence and its dot.
    Nabla(&'static str),
    /// Its arguments between these.
    Fence(&'static str, &'static str),
    /// A function that needs no parentheses around a simple argument: sin x.
    Function,
    /// A function that has them always: gcd(a, b).
    Named,
    /// A function whose arguments are the members of a set: max{a, b}.
    Extreme,
    /// Its text, large, with the domain under and over it: a sum.
    Series,
    Plus,
    Minus,
    Times,
    Divide,
    Power,
    Root,
    Quotient,
    Factorial,
    Exponential,
    Logarithm,
    Conjugate,
    Transpose,
    Inverse,
    Determinant,
    Selector,
    Variance,
    Moment,
    Integral,
    Derivative,
    PartialDerivative,
    Limit,
    TendsTo,
    Quantifier,
    Lambda,
    Restriction,
    /// An operator applied to the members of a list, which is how Strict Content MathML writes a < b < c.
    OnList,
    /// An interval between these brackets, or those that its `closure` names.
    Interval(&'static str, &'static str),
    /// Members between these, listed or by a condition.
    Collection(&'static str, &'static str),
    /// The members of a set that a condition holds for, between these.
    SuchThat(&'static str, &'static str),
    /// The values of a function on a set, between these.
    Image(&'static str, &'static str),
    Vector,
    Matrix,
    MatrixRow,
    Piecewise,
    Piece,
    Otherwise,
    /// A `cn` of this type, which Strict Content MathML writes as a function of its parts.
    Number(&'static str),
}

pub(super) struct Operator {
    /// The name of its empty element, or nothing.
    pub element: &'static str,
    /// The content dictionaries that have it, with a space between.
    dictionaries: &'static str,
    /// Its name there.
    symbol: &'static str,
    /// What stands for the operator itself.
    pub text: &'static str,
    pub kind: Kind,
}

impl Operator {
    /// What it is known by: its element, or else its symbol.
    pub fn name(&self) -> &'static str {
        if self.element.is_empty() { self.symbol } else { self.element }
    }
}

const fn op(element: &'static str, dictionaries: &'static str, symbol: &'static str, text: &'static str, kind: Kind) -> Operator {
    Operator { element, dictionaries, symbol, text, kind }
}

const fn infix(level: Level, associative: bool, large: &'static str) -> Kind {
    Kind::Infix { level, associative, large }
}

const RELATION: Kind = infix(Level::Relation, false, "");

static OPERATORS: &[Operator] = &[
    // Arithmetic and algebra (4.4.2).
    op("plus", "arith1", "plus", "+", Kind::Plus),
    op("minus", "arith1", "minus", "\u{2212}", Kind::Minus),
    op("", "arith1", "unary_minus", "\u{2212}", Kind::Minus),
    op("times", "arith1", "times", "\u{D7}", Kind::Times),
    op("divide", "arith1", "divide", "\u{F7}", Kind::Divide),
    op("power", "arith1", "power", "power", Kind::Power),
    op("root", "arith1", "root", "root", Kind::Root),
    op("abs", "arith1", "abs", "abs", Kind::Fence("|", "|")),
    op("gcd", "arith1", "gcd", "gcd", Kind::Named),
    op("lcm", "arith1", "lcm", "lcm", Kind::Named),
    op("quotient", "integer1", "quotient", "quotient", Kind::Quotient),
    op("rem", "integer1", "remainder", "mod", infix(Level::Product, false, "")),
    op("factorial", "integer1", "factorial", "factorial", Kind::Factorial),
    op("factorof", "integer1", "factorof", "|", RELATION),
    op("max", "minmax1", "max", "max", Kind::Extreme),
    op("min", "minmax1", "min", "min", Kind::Extreme),
    op("conjugate", "complex1", "conjugate", "conjugate", Kind::Conjugate),
    op("arg", "complex1", "argument", "arg", Kind::Named),
    op("real", "complex1", "real", "\u{211C}", Kind::Named),
    op("imaginary", "complex1", "imaginary", "\u{2111}", Kind::Named),
    op("floor", "rounding1", "floor", "floor", Kind::Fence("\u{230A}", "\u{230B}")),
    op("ceiling", "rounding1", "ceiling", "ceiling", Kind::Fence("\u{2308}", "\u{2309}")),
    // Logic.
    op("and", "logic1", "and", "\u{2227}", infix(Level::And, true, "\u{22C0}")),
    op("or", "logic1", "or", "\u{2228}", infix(Level::Or, true, "\u{22C1}")),
    op("xor", "logic1", "xor", "xor", infix(Level::Or, true, "")),
    op("not", "logic1", "not", "\u{AC}", Kind::Prefix),
    op("implies", "logic1", "implies", "\u{21D2}", infix(Level::Implies, false, "")),
    op("equivalent", "logic1", "equivalent", "\u{2261}", infix(Level::Implies, false, "")),
    op("forall", "quant1", "forall", "\u{2200}", Kind::Quantifier),
    op("exists", "quant1", "exists", "\u{2203}", Kind::Quantifier),
    // Relations (4.4.3).
    op("eq", "relation1", "eq", "=", RELATION),
    op("neq", "relation1", "neq", "\u{2260}", RELATION),
    op("gt", "relation1", "gt", ">", RELATION),
    op("lt", "relation1", "lt", "<", RELATION),
    op("geq", "relation1", "geq", "\u{2265}", RELATION),
    op("leq", "relation1", "leq", "\u{2264}", RELATION),
    op("approx", "relation1", "approx", "\u{2248}", RELATION),
    // Functions (4.4.1).
    op("interval", "interval1", "interval", "interval", Kind::Interval("[", "]")),
    op("", "interval1", "interval_cc", "interval", Kind::Interval("[", "]")),
    op("", "interval1", "interval_oo", "interval", Kind::Interval("(", ")")),
    op("", "interval1", "interval_oc", "interval", Kind::Interval("(", "]")),
    op("", "interval1", "interval_co", "interval", Kind::Interval("[", ")")),
    op("", "interval1", "oriented_interval", "interval", Kind::Interval("[", "]")),
    op("", "interval1", "integer_interval", "interval", Kind::Interval("[", "]")),
    op("inverse", "fns1", "inverse", "inverse", Kind::Inverse),
    op("lambda", "fns1", "lambda", "\u{3BB}", Kind::Lambda),
    op("", "fns1", "restriction", "restriction", Kind::Restriction),
    op("compose", "fns1", "left_compose", "\u{2218}", infix(Level::Product, true, "")),
    op("ident", "fns1", "identity", "id", Kind::Constant),
    op("", "fns2", "predicate_on_list", "predicate_on_list", Kind::OnList),
    op("", "fns2", "apply_to_list", "apply_to_list", Kind::OnList),
    op("domain", "fns1", "domain", "domain", Kind::Named),
    op("codomain", "fns1", "range", "codomain", Kind::Named),
    op("image", "fns1", "image", "image", Kind::Named),
    op("piecewise", "piece1", "piecewise", "piecewise", Kind::Piecewise),
    op("piece", "piece1", "piece", "piece", Kind::Piece),
    op("otherwise", "piece1", "otherwise", "otherwise", Kind::Otherwise),
    // Calculus (4.4.4).
    op("int", "calculus1", "int", "\u{222B}", Kind::Integral),
    op("", "calculus1", "defint", "\u{222B}", Kind::Integral),
    op("diff", "calculus1", "diff", "d", Kind::Derivative),
    op("", "calculus1", "nthdiff", "d", Kind::Derivative),
    op("partialdiff", "calculus1", "partialdiff", "\u{2202}", Kind::PartialDerivative),
    op("", "calculus1", "partialdiffdegree", "\u{2202}", Kind::PartialDerivative),
    op("divergence", "veccalc1", "divergence", "div", Kind::Nabla("\u{22C5}")),
    op("grad", "veccalc1", "grad", "grad", Kind::Nabla("")),
    op("curl", "veccalc1", "curl", "curl", Kind::Nabla("\u{D7}")),
    op("laplacian", "veccalc1", "Laplacian", "\u{2207}\u{B2}", Kind::Nabla("2")),
    // Sets (4.4.5).
    op("set", "set1", "set", "set", Kind::Collection("{", "}")),
    op("list", "list1", "list", "list", Kind::Collection("(", ")")),
    op("", "set1", "suchthat", "suchthat", Kind::SuchThat("{", "}")),
    op("", "list1", "suchthat", "suchthat", Kind::SuchThat("(", ")")),
    op("", "set1", "map", "map", Kind::Image("{", "}")),
    op("", "list1", "map", "map", Kind::Image("(", ")")),
    op("union", "set1", "union", "\u{222A}", infix(Level::Set, true, "\u{22C3}")),
    op("intersect", "set1", "intersect", "\u{2229}", infix(Level::Set, true, "\u{22C2}")),
    op("in", "set1", "in", "\u{2208}", RELATION),
    op("notin", "set1", "notin", "\u{2209}", RELATION),
    op("subset", "set1", "subset", "\u{2286}", RELATION),
    op("prsubset", "set1", "prsubset", "\u{2282}", RELATION),
    op("notsubset", "set1", "notsubset", "\u{2288}", RELATION),
    op("notprsubset", "set1", "notprsubset", "\u{2284}", RELATION),
    op("setdiff", "set1", "setdiff", "\u{2216}", infix(Level::Set, false, "")),
    op("card", "set1", "size", "card", Kind::Fence("|", "|")),
    op("cartesianproduct", "set1", "cartesian_product", "\u{D7}", infix(Level::Set, false, "\u{2A09}")),
    // Sequences and series (4.4.6).
    op("sum", "arith1", "sum", "\u{2211}", Kind::Series),
    op("product", "arith1", "product", "\u{220F}", Kind::Series),
    op("limit", "limit1", "limit", "lim", Kind::Limit),
    op("tendsto", "limit1", "tendsto", "\u{2192}", Kind::TendsTo),
    // Elementary functions (4.4.7).
    op("sin", "transc1", "sin", "sin", Kind::Function),
    op("cos", "transc1", "cos", "cos", Kind::Function),
    op("tan", "transc1", "tan", "tan", Kind::Function),
    op("sec", "transc1", "sec", "sec", Kind::Function),
    op("csc", "transc1", "csc", "csc", Kind::Function),
    op("cot", "transc1", "cot", "cot", Kind::Function),
    op("arcsin", "transc1", "arcsin", "arcsin", Kind::Function),
    op("arccos", "transc1", "arccos", "arccos", Kind::Function),
    op("arctan", "transc1", "arctan", "arctan", Kind::Function),
    op("arcsec", "transc1", "arcsec", "arcsec", Kind::Function),
    op("arccsc", "transc1", "arccsc", "arccsc", Kind::Function),
    op("arccot", "transc1", "arccot", "arccot", Kind::Function),
    op("sinh", "transc1", "sinh", "sinh", Kind::Function),
    op("cosh", "transc1", "cosh", "cosh", Kind::Function),
    op("tanh", "transc1", "tanh", "tanh", Kind::Function),
    op("sech", "transc1", "sech", "sech", Kind::Function),
    op("csch", "transc1", "csch", "csch", Kind::Function),
    op("coth", "transc1", "coth", "coth", Kind::Function),
    op("arcsinh", "transc1", "arcsinh", "arcsinh", Kind::Function),
    op("arccosh", "transc1", "arccosh", "arccosh", Kind::Function),
    op("arctanh", "transc1", "arctanh", "arctanh", Kind::Function),
    op("arcsech", "transc1", "arcsech", "arcsech", Kind::Function),
    op("arccsch", "transc1", "arccsch", "arccsch", Kind::Function),
    op("arccoth", "transc1", "arccoth", "arccoth", Kind::Function),
    op("exp", "transc1", "exp", "exp", Kind::Exponential),
    op("ln", "transc1", "ln", "ln", Kind::Function),
    op("log", "transc1", "log", "log", Kind::Logarithm),
    // Statistics (4.4.8).
    op("mean", "s_data1 s_dist1", "mean", "mean", Kind::Fence("\u{27E8}", "\u{27E9}")),
    op("sdev", "s_data1 s_dist1", "sdev", "\u{3C3}", Kind::Named),
    op("variance", "s_data1 s_dist1", "variance", "variance", Kind::Variance),
    op("median", "s_data1", "median", "median", Kind::Named),
    op("mode", "s_data1", "mode", "mode", Kind::Named),
    op("moment", "s_data1 s_dist1", "moment", "moment", Kind::Moment),
    // Linear algebra (4.4.9).
    op("vector", "linalg2", "vector", "vector", Kind::Vector),
    op("matrix", "linalg2", "matrix", "matrix", Kind::Matrix),
    op("matrixrow", "linalg2", "matrixrow", "matrixrow", Kind::MatrixRow),
    op("determinant", "linalg1", "determinant", "det", Kind::Determinant),
    op("transpose", "linalg1", "transpose", "transpose", Kind::Transpose),
    op("selector", "linalg1", "vector_selector", "selector", Kind::Selector),
    op("", "linalg1", "matrix_selector", "selector", Kind::Selector),
    op("vectorproduct", "linalg1", "vectorproduct", "\u{D7}", infix(Level::Product, false, "")),
    op("scalarproduct", "linalg1", "scalarproduct", "\u{22C5}", infix(Level::Product, false, "")),
    op("outerproduct", "linalg1", "outerproduct", "\u{2297}", infix(Level::Product, false, "")),
    // Constants (4.4.10).
    op("integers", "setname1", "Z", "\u{2124}", Kind::Constant),
    op("reals", "setname1", "R", "\u{211D}", Kind::Constant),
    op("rationals", "setname1", "Q", "\u{211A}", Kind::Constant),
    op("naturalnumbers", "setname1", "N", "\u{2115}", Kind::Constant),
    op("complexes", "setname1", "C", "\u{2102}", Kind::Constant),
    op("primes", "setname1", "P", "\u{2119}", Kind::Constant),
    op("exponentiale", "nums1", "e", "e", Kind::Constant),
    op("imaginaryi", "nums1", "i", "i", Kind::Constant),
    op("notanumber", "nums1", "NaN", "NaN", Kind::Constant),
    op("true", "logic1", "true", "true", Kind::Constant),
    op("false", "logic1", "false", "false", Kind::Constant),
    op("emptyset", "set1", "emptyset", "\u{2205}", Kind::Constant),
    op("pi", "nums1", "pi", "\u{3C0}", Kind::Constant),
    op("eulergamma", "nums1", "gamma", "\u{3B3}", Kind::Constant),
    op("infinity", "nums1", "infinity", "\u{221E}", Kind::Constant),
    // The parts of a `cn` (4.2.1.3), and OpenMath's other names of what is above.
    op("", "nums1", "rational", "rational", Kind::Number("rational")),
    op("", "nums1", "based_integer", "based_integer", Kind::Number("based")),
    op("", "nums1", "based_float", "based_float", Kind::Number("based")),
    op("", "bigfloat1 nums1", "bigfloat", "bigfloat", Kind::Number("e-notation")),
    op("", "complex1", "complex_cartesian", "complex", Kind::Number("complex-cartesian")),
    op("", "complex1", "complex_polar", "Polar", Kind::Number("complex-polar")),
    op("", "alg1", "zero", "0", Kind::Constant),
    op("", "alg1", "one", "1", Kind::Constant),
];

/// The operator whose empty element, or whose container, is named `element`.
pub(super) fn of_element(element: &str) -> Option<&'static Operator> {
    OPERATORS.iter().find(|operator| !element.is_empty() && operator.element == element)
}

/// The operator named `symbol` in the content dictionary `dictionary`.
pub(super) fn of_symbol(dictionary: &str, symbol: &str) -> Option<&'static Operator> {
    OPERATORS.iter().find(|operator| operator.symbol == symbol && operator.dictionaries.split(' ').any(|name| name == dictionary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_one_operators() {
        for (index, operator) in OPERATORS.iter().enumerate() {
            assert!(!operator.symbol.is_empty() && !operator.dictionaries.is_empty() && !operator.text.is_empty(), "{index}");
            for dictionary in operator.dictionaries.split(' ') {
                assert!(std::ptr::eq(of_symbol(dictionary, operator.symbol).unwrap(), operator), "{dictionary} {}", operator.symbol);
            }
            if !operator.element.is_empty() {
                assert!(std::ptr::eq(of_element(operator.element).unwrap(), operator), "{}", operator.element);
                assert!(super::super::is_content(operator.element), "{}", operator.element);
            }
        }
    }
}
