"""What each binding offers is what doc/binding-parity.md says it offers.

The tables there have a row for each capability and a column for each binding. A code span in a
binding's column is a public name of that binding. This reads the public names out of the sources of
each binding and compares them with the tables, both ways: a name that a binding gains fails here
until a row says what the other bindings have for it, and a name that the tables give is one that a
host can use.

The readers follow how these four bindings are written, not the whole of each language. What counts
as public is said at each reader. Where a reader cannot tell the name of a declaration that may be
public, it fails and gives the file and the line, so that the reader or the source is changed.

The first half is the readers and the comparison, the second their tests on small invented sources
and then the repository's own files.
"""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
TABLE = "doc/binding-parity.md"
COLUMNS = ["Capability", "Swift", "Kotlin", "C++", "C#"]

# Folders of what a build writes, which a checkout may have beside the sources.
BUILT = {".build", "build", "bin", "obj"}


class NotUnderstood(AssertionError):
    """A source has a declaration that its reader cannot name."""


# Reading sources

# Comments, the text of string and character literals, and preprocessor lines. Their braces and words
# are not declarations.
NOT_CODE = re.compile(
    r"""//[^\n]*|/\*.*?\*/|\"\"\".*?\"\"\"|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|^[ \t]*#[^\n]*""", re.S | re.M)


def code(text):
    """The text with what is not code made blank, so that each character keeps its place and its line.
    A literal keeps its quotes: `name = "x"` still ends in a value."""
    def blank(found):
        text = found.group()
        quotes = 1 if text[0] in "\"'" else 0
        return text[:quotes] + re.sub(r"[^\n]", " ", text[quotes:len(text) - quotes]) + text[len(text) - quotes:]
    return NOT_CODE.sub(blank, text)


def line_of(text, at):
    return text.count("\n", 0, at) + 1


def closing(text, at, end):
    """Where the bracket at `at` closes."""
    depth = 0
    for place in range(at, end):
        if text[place] in "([{":
            depth += 1
        elif text[place] in ")]}":
            depth -= 1
            if depth == 0:
                return place
    raise NotUnderstood(f"line {line_of(text, at)}: this bracket does not close")


def statements(text, start, end, lines):
    """Each statement of `text[start:end]` as its head, its body and its place.

    The head is the text up to the end of the statement, or up to the brace that opens its body. The
    body is where the text between the braces starts and ends, or None. A semicolon outside every
    bracket ends a statement. With `lines` a line break does too, as in Swift and Kotlin, unless the
    line ends in a comma, a colon or an equals sign.
    """
    first, depth, at = start, 0, start
    while at <= end:
        character = text[at] if at < end else ";"
        body = None
        if depth == 0 and character == "{":
            body = (at + 1, closing(text, at, end))
        elif character in "([{":
            depth += 1
        elif character in ")]}":
            depth -= 1
        if body or depth == 0 and (character == ";" or lines and character == "\n"):
            head = text[first:at].strip()
            if not body and character == "\n" and head.endswith((",", ":", "=")):
                at += 1
                continue
            if head or body:
                yield head, body, first + len(text[first:at]) - len(text[first:at].lstrip())
            at = body[1] if body else at
            first = at + 1
        at += 1


def pieces(text, separator=","):
    """The parts of the text between the separators that are outside every bracket."""
    result, depth, first = [], 0, 0
    for at, character in enumerate(text):
        if character in "([{":
            depth += 1
        elif character in ")]}":
            depth -= 1
        elif character == separator and depth == 0:
            result.append(text[first:at])
            first = at + 1
    return result + [text[first:]]


def enumerators(text):
    """The names of an enumeration's body: the first word of each part between commas."""
    found = (re.match(r"\s*(?:\[[^\]]*\]\s*)*(\w+)", piece) for piece in pieces(text))
    return [name.group(1) for name in found if name]


def without_angles(text):
    """The text without type arguments: `Map<String, List<Int>> names` as `Map names`."""
    previous = None
    while previous != text:
        previous, text = text, re.sub(r"<[^<>(){};=]*>", "", text)
    return text


def last_words(head):
    """What a C++ or C# declaration declares: the last word before its parameters, or the last word
    before the value of each part between commas, as in `float width = 0, height = 0`. None stands for
    a part that has no such word."""
    found = (re.search(r"([\w:~]+)\s*$", piece.split("=")[0]) for piece in head.split("(")[0].split(","))
    return [name.group(1) if name else None for name in found]


# Swift. Public is what has `public` or `open`, in a type that has it too. A requirement of a public
# protocol, a case of a public enumeration and a member of a `public extension` are public without
# the word. The name of a function, an initializer or a subscript has its argument labels, as Swift
# has it: `parse(xml:)` is another name than `parse(latex:)`. An operator is not a name.

SWIFT_WORD = r"(?:@?\w+(?:\([^()]*\))?\s+)"
SWIFT = re.compile(
    rf"({SWIFT_WORD}*?)(import|struct|enum|protocol|actor|extension|typealias|associatedtype|let|var|func|init|"
    r"subscript|case|deinit|class(?!\s+(?:func|var|let|subscript)\b))\b\s*(.*)", re.S)
SWIFT_HIDDEN = {"private", "fileprivate", "internal", "package"}


def swift_labels(parameters, is_subscript):
    """`name:other:` for a parameter list. A subscript's parameter has a label only where it has two words."""
    found = (re.match(r"\s*(\w+)(\s+\w+)?\s*:", piece) for piece in pieces(parameters))
    return "".join((label.group(1) if label.group(2) or not is_subscript else "_") + ":" for label in found if label)


def swift(text, start=0, end=None, scope="", is_open=False):
    """The public names of Swift code, each with its place. `scope` is the type around them, with its
    dot, and `is_open` whether a member there is public without the word."""
    for head, body, at in statements(text, start, len(text) if end is None else end, True):
        found = SWIFT.match(head)
        if not found:
            if re.match(rf"{SWIFT_WORD}*(?:public|open)\s", head):
                raise NotUnderstood(f"line {line_of(text, at)}: a public declaration of a kind that is not known here")
            continue
        modifiers, keyword, rest = set(found.group(1).split()), found.group(2), found.group(3)
        is_hidden = bool(SWIFT_HIDDEN & modifiers)
        is_public = not is_hidden and (is_open or keyword == "case" or bool({"public", "open"} & modifiers))
        if keyword == "extension":
            # An extension adds to the type it names.
            if body and not is_hidden:
                yield from swift(text, *body, re.match(r"[\w.]+", rest).group() + ".", "public" in modifiers)
        elif keyword in ("struct", "class", "enum", "protocol", "actor"):
            if is_public:
                name = scope + re.match(r"\w+", rest).group()
                if not body:
                    raise NotUnderstood(f"line {line_of(text, at)}: the body of `{name}` does not open on the line of its name")
                yield name, at
                yield from swift(text, *body, name + ".", keyword == "protocol")
        elif not is_public or keyword in ("import", "deinit"):
            continue
        elif keyword in ("let", "var"):
            # `a, b: T` declares two, and so does `a: T = 1, b = 2`.
            names = [name.group(1) for name in (re.match(r"\s*(\w+)\s*(?:[:=]|$)", piece) for piece in pieces(rest)) if name]
            if not names:
                raise NotUnderstood(f"line {line_of(text, at)}: `{keyword}` declares no name that is known here")
            for name in names:
                yield scope + name, at
        elif keyword == "case":
            for name in enumerators(rest):
                yield scope + name, at
        elif keyword in ("typealias", "associatedtype"):
            yield scope + re.match(r"\w+", rest).group(), at
        else:
            signature = keyword + rest if keyword in ("init", "subscript") else rest
            found = re.match(r"(\w+)\s*[?!]?\s*(?:<[^(]*>)?\s*\(", signature)
            # A function without a word for its name is an operator.
            if found:
                parameters = signature[found.end():closing(signature, found.end() - 1, len(signature))]
                yield f"{scope}{found.group(1)}({swift_labels(parameters, keyword == 'subscript')})", at


# Kotlin. Public is what is not `private`, `internal` or `protected`, in a type that is public too:
# Kotlin has no word for it. A property that a primary constructor declares with `val` or `var` is a
# member, and a member of a companion object is named as a member of its class. An overload has the
# name of what it overloads, and a member with `override` the name of what it overrides, so neither
# is a new name. A constructor is used by the name of its type, which is the name here.

KOTLIN_WORD = r"(?:@[\w.:]+(?:\([^()]*\))?\s*|\w+\s+)"
KOTLIN = re.compile(
    rf"({KOTLIN_WORD}*?)(package|import|class|interface|object|typealias|constructor|init|val|var|"
    r"fun(?!\s+interface\b))\b\s*(.*)", re.S)
KOTLIN_HIDDEN = {"private", "internal", "protected"}


def kotlin(text, start=0, end=None, scope=""):
    """The public names of Kotlin code, each with its place. `scope` is the type around them, with its dot."""
    for head, body, at in statements(text, start, len(text) if end is None else end, True):
        found = KOTLIN.match(head)
        if not found:
            continue
        modifiers, keyword, rest = set(found.group(1).split()), found.group(2), found.group(3)
        if KOTLIN_HIDDEN & modifiers or keyword in ("package", "import", "constructor", "init"):
            continue
        if keyword in ("class", "interface", "object"):
            if "companion" in modifiers:
                yield from kotlin(text, *body, scope)
                continue
            rest = re.sub(r"@[\w.:]+(?:\([^()]*\))?", " ", rest)
            name = scope + re.match(r"\s*(\w+)", rest).group(1)
            yield name, at
            constructor = re.match(r"\s*\w+\s*(?:<[^>]*>)?\s*(?:(?:\w+\s+)*constructor\s*)?\(", rest)
            if constructor:
                for piece in pieces(rest[constructor.end():closing(rest, constructor.end() - 1, len(rest))]):
                    property = re.match(r"\s*((?:\w+\s+)*)(?:val|var)\s+(\w+)", piece)
                    if property and not (KOTLIN_HIDDEN | {"override"}) & set(property.group(1).split()):
                        yield f"{name}.{property.group(2)}", at
            if body:
                first, last = body
                if "enum" in modifiers:
                    # The entries end at a semicolon, and members may follow it.
                    entries = pieces(text[first:last], ";")[0]
                    for entry in enumerators(entries):
                        yield f"{name}.{entry}", at
                    first = min(first + len(entries) + 1, last)
                yield from kotlin(text, first, last, name + ".")
        elif "override" in modifiers:
            continue
        else:
            # The name is the last word before the parameters, the type or the value: `fun <T> List<T>.first()`.
            found = re.search(r"([\w.]+)\s*$", without_angles(re.split(r"[(:=]|\bby\b", rest, maxsplit=1)[0]))
            if not found:
                raise NotUnderstood(f"line {line_of(text, at)}: `{keyword}` declares no name that is known here")
            yield scope + found.group(1), at


# C++. Public is what `math_motif.hpp` declares in the namespace `math_motif` outside `detail`: in a
# struct what no `private:` or `protected:` is in front of, and in a class what `public:` is in front
# of. Names are as they are written inside the namespace: `Node::parse`. A constructor, a destructor
# and an operator are not names, a member with `override` has the name of what it overrides, and a
# definition outside its class (`Node Node::parse(...)`) repeats a name that the class declares.

CPP_TYPE = re.compile(r"(?:template\s+)?(class|struct|union|enum(?:\s+(?:class|struct))?)\s+(\w+)\s*(?:final\s*)?(?::[^()]*)?$")


def cpp(text, start=0, end=None, scope="", is_public=True):
    """The public names of C++ code, each with its place. `scope` is the type or namespace around them,
    with its colons, and `is_public` whether a member there is public until a label says otherwise."""
    for head, body, at in statements(text, start, len(text) if end is None else end, False):
        # An access label has no end of its own, so it is at the front of the declaration after it.
        while label := re.match(r"(public|private|protected)\s*:(?!:)\s*", head):
            is_public, head, at = label.group(1) == "public", head[label.end():], at + label.end()
        head = without_angles(re.sub(r"\[\[.*?\]\]", " ", head)).strip()
        if not head or not is_public:
            continue
        namespace = re.match(r"(?:inline\s+)?namespace\b\s*([\w:]*)$", head)
        if namespace:
            # `detail`, and a namespace without a name, are the header's own.
            if body and namespace.group(1) not in ("", "detail"):
                yield from cpp(text, *body, scope if namespace.group(1) == "math_motif" else f"{scope}{namespace.group(1)}::")
            continue
        type = CPP_TYPE.match(head)
        if type and body:
            name = scope + type.group(2)
            yield name, at
            if type.group(1).startswith("enum"):
                for enumerator in enumerators(text[body[0]:body[1]]):
                    yield f"{name}::{enumerator}", at
            else:
                yield from cpp(text, *body, name + "::", type.group(1) != "class")
            continue
        alias = re.match(r"using\s+(\w+)\s*=", head)
        if alias:
            yield scope + alias.group(1), at
            continue
        # A type that is only said to exist, a name taken from elsewhere, a friend, an assertion, an operator
        # and an override.
        if type or re.match(r"(?:using|friend|static_assert)\b", head) or re.search(r"\boperator\b|\)[^()]*\boverride\b", head):
            continue
        for name in last_words(head):
            if name is None:
                raise NotUnderstood(f"line {line_of(text, at)}: a declaration without a name that is known here: {' '.join(head.split())[:60]}")
            # Its own type's name is a constructor's, a `~` a destructor's, and colons a definition outside its class.
            if name != scope[:-2].rpartition("::")[2] and "~" not in name and "::" not in name:
                yield scope + name, at


# C#. Public is what has `public`, in a type that has it too, and each member of a public interface
# and of a public enumeration. A property that a record's parameter list declares is a member. An
# overload has the name of what it overloads and a member with `override` the name of what it
# overrides, so neither is a new name. A constructor is used by the name of its type, and an operator
# is not a name.

CSHARP = re.compile(r"((?:\w+\s+)*?)(namespace|using|class|struct|interface|enum|record|delegate)\b\s*(.*)", re.S)
CSHARP_HIDDEN = {"private", "internal", "protected", "file"}
CSHARP_WORDS = CSHARP_HIDDEN | {"public", "static", "sealed", "abstract", "virtual", "override", "readonly", "unsafe", "partial",
                                "const", "extern", "new", "required", "volatile", "async", "event", "ref"}


def csharp(text, start=0, end=None, scope="", is_open=False):
    """The public names of C# code, each with its place. `scope` is the type around them, with its dot,
    and `is_open` whether a member there is public without the word: in an interface."""
    for head, body, at in statements(text, start, len(text) if end is None else end, False):
        head = re.sub(r"^(?:\[[^\]]*\]\s*)+", "", head)
        found = CSHARP.match(head)
        if found and found.group(2) in ("namespace", "using"):
            # A namespace with braces holds the same names as one without.
            if body and found.group(2) == "namespace":
                yield from csharp(text, *body, scope)
            continue
        modifiers = set((found.group(1) if found else re.match(r"(?:\w+\s+)*", head).group()).split()) & CSHARP_WORDS
        if CSHARP_HIDDEN & modifiers or not (is_open or "public" in modifiers):
            continue
        if found:
            keyword, rest = found.group(2), without_angles(re.sub(r"^(?:struct|class)\s+", "", found.group(3)))
            if keyword == "delegate":
                # `delegate Result Name(parameters)`.
                rest = rest.split("(")[0].split()[-1]
            name = scope + re.match(r"\w+", rest).group()
            yield name, at
            parameters = re.match(r"\w+\s*\(", rest)
            if keyword == "record" and parameters:
                for piece in rest[parameters.end():closing(rest, parameters.end() - 1, len(rest))].split(","):
                    yield name + "." + re.search(r"(\w+)\s*$", piece.split("=")[0]).group(1), at
            if body and keyword == "enum":
                for enumerator in enumerators(text[body[0]:body[1]]):
                    yield f"{name}.{enumerator}", at
            elif body:
                yield from csharp(text, *body, name + ".", keyword == "interface")
            continue
        # Arrays are part of the type, and type arguments too.
        head = re.sub(r"\[[\s,]*\]", "", without_angles(head))
        if {"operator", "override"} & set(head.split("(")[0].split()):
            continue
        for name in last_words(head):
            if name is None or name in CSHARP_WORDS:
                raise NotUnderstood(f"line {line_of(text, at)}: a public declaration without a name that is known here: {' '.join(head.split())[:60]}")
            # Its own type's name is a constructor's.
            if name != scope[:-1].rpartition(".")[2]:
                yield scope + name, at


# Where each binding's sources are, which of the files there are its sources, and their reader.
BINDINGS = {
    "Swift": ("src/bindings/apple/Sources", "*.swift", swift),
    "Kotlin": ("src/bindings/android/src/main", "*.kt", kotlin),
    "C++": ("src/bindings/windows/cpp/include", "math_motif.hpp", cpp),
    "C#": ("src/bindings/windows/dotnet/MathMotif", "*.cs", csharp),
}


def names_of(reader, file, text):
    """The public names of one source, each with the file and the line of its first declaration."""
    text, names = code(text), {}
    try:
        for name, at in reader(text):
            names.setdefault(name, f"{file}:{line_of(text, at)}")
    except NotUnderstood as problem:
        raise NotUnderstood(f"{file}: {problem}. scripts/tests/test_parity.py reads this file for its public names.") from None
    return names


def names_in(binding, root=ROOT):
    """The public names of a binding's sources."""
    folder, pattern, reader = BINDINGS[binding]
    names = {}
    for path in sorted((root / folder).rglob(pattern)):
        if not BUILT & set(path.relative_to(root / folder).parts):
            for name, place in names_of(reader, path.relative_to(root).as_posix(), path.read_text(encoding="utf-8")).items():
                names.setdefault(name, place)
    return names


# Reading the tables


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def tables(text, file=TABLE):
    """What the tables name for each binding, each name with the capability of its first row, and what
    is wrong with the form of the tables themselves.

    A table is one whose first line has COLUMNS. A cell of a binding begins with a name in a code span,
    or with `Absent:` or `No name:` and a reason, and each code span in it is a name.
    """
    named, problems, capabilities, is_table = {binding: {} for binding in COLUMNS[1:]}, [], set(), False
    for number, line in enumerate(text.splitlines(), 1):
        if not line.startswith("|"):
            is_table = False
        elif cells(line) == COLUMNS:
            is_table = True
        elif is_table and not set(line) <= set("|-: "):
            capability, *row = cells(line)
            if len(row) != len(COLUMNS) - 1:
                problems.append(f"{file}:{number}: the row \"{capability}\" has {len(row) + 1} cells, not the {len(COLUMNS)} of its table.")
                continue
            if capability in capabilities:
                problems.append(f"{file}:{number}: there are two rows \"{capability}\". Give each capability one row.")
            capabilities.add(capability)
            for binding, cell in zip(COLUMNS[1:], row):
                if not re.match(r"`[^`]|(?:Absent|No name): \S", cell):
                    problems.append(f"{file}:{number}: the {binding} cell of \"{capability}\" begins with neither a name in a code span "
                                    "nor `Absent:` or `No name:` and the reason.")
                for name in re.findall(r"`([^`]*)`", cell):
                    named[binding].setdefault(name, capability)
    if not capabilities:
        problems.append(f"{file}: no table has the columns {', '.join(COLUMNS)}.")
    return named, problems


# Comparing


def covers(entry, name):
    """Whether an entry of the tables stands for a name: it is the name, or with `.*` or `::*` at its
    end it is the name's type, for the type itself and each of its members."""
    for ending in (".*", "::*"):
        if entry.endswith(ending):
            return name == entry[:-len(ending)] or name.startswith(entry[:-1])
    return name == entry


def compare(binding, offered, named, file=TABLE):
    """What a binding declares and the tables lack, and what the tables name and the binding lacks, one
    message each."""
    folder = BINDINGS[binding][0]
    problems = [f"{binding}: `{name}`, declared at {place}, is in no row of {file}. Add it to the {binding} cell of the row for "
                "what it gives, or add a row, and fill in the cell of each other binding: its names, or `Absent:` and why."
                for name, place in sorted(offered.items()) if not any(covers(entry, name) for entry in named)]
    problems += [f"{binding}: {file} has `{entry}` in the row \"{capability}\", and no source under {folder} declares that "
                 "public name. Give the name as its declaration has it, or take it out of the row."
                 for entry, capability in sorted(named.items()) if not any(covers(entry, name) for name in offered)]
    return problems


# Tests of the readers and the comparison on invented sources


class ParityCase(unittest.TestCase):
    def none(self, problems):
        if problems:
            self.fail("\n" + "\n".join(problems))

    def one(self, problems, *parts):
        """One problem, whose message has all of these."""
        self.assertEqual(len(problems), 1, problems)
        for part in parts:
            self.assertIn(part, problems[0])

    def names(self, reader, text):
        return sorted(names_of(reader, "a", text))

    def not_understood(self, reader, text, *parts):
        with self.assertRaises(NotUnderstood) as raised:
            names_of(reader, "a.source", text)
        for part in parts:
            self.assertIn(part, str(raised.exception))


SWIFT_SOURCE = """
import Foundation
// A comment with { a brace, and public var hidden: Int
public struct Shape: Equatable, Sendable {
    public var width, height: Double
    public let name: String = "a { b"
    var secret: Int
    private(set) public var count = 0
    public var area: Double { width * height }
    public init(_ name: String, width: Double = 1,
                options: [String: (Int, Int)] = [:]) { }
    public static func make(from data: Data, _ flag: Bool) throws -> Shape { fatalError() }
    public static func == (lhs: Shape, rhs: Shape) -> Bool { true }
    public subscript(index: Int) -> Int { 0 }
    public enum Kind: String {
        case round, square = "sq"
        case other(String)
    }
    struct Hidden { public var inside: Int }
    private final class Storage { public func leak() {} }
}
extension Shape {
    public func draw(in context: Context) {}
    func hidden() {}
}
public extension Shape {
    func scaled(by factor: Double) -> Shape { self }
    internal func helper() {}
}
public protocol Drawable: Sendable {
    associatedtype Surface
    static var title: String { get }
    func draw(_ shape: Shape, at point: Point)
}
enum Internal { public static let visible = 1 }
"""

KOTLIN_SOURCE = """
package a.b
import x.Y
/** A comment with { a brace. */
class Node @JvmOverloads constructor(
    val name: String,
    attributes: Map<String, String> = emptyMap(),
    private val hidden: Int = 0,
    val text: String = "",
) {
    val attributes: Map<String, String> = HashMap(attributes)
    internal val pointer: Long = 0
    val description: String
        get() = "x"
    @JvmOverloads
    fun description(locale: Locale, deep: Boolean = false): String =
        read(this)
    override fun toString(): String = "Node { $name }"
    private fun secret() {}
    class Row internal constructor(val x: Float, private val items: List<Int>) {
        fun draw(canvas: Canvas) { val local = 1 }
    }
    init { val local = 2 }
    companion object {
        @JvmStatic
        fun parse(xml: ByteArray): Node = Node("math")
        const val LIMIT = 3
    }
}
sealed class Failure(message: String) : Exception(message) {
    class Unsupported(val element: String) : Failure("unsupported: $element")
    class Limit : Failure("limit")
}
enum class Corner { LEFT, RIGHT }
enum class Word(val code: Int) {
    PLUS(1),
    // A comment.
    MINUS(2);
    fun spoken(): String = "x"
}
fun interface Provider { fun image(source: String): Image? }
interface Vocabulary {
    val language: String
    val before: Set<Word>
        get() = emptySet()
    fun compose(parts: List<String>): String
}
open class Regional(final override val language: String, private val base: Vocabulary) : Vocabulary {
    override fun compose(parts: List<String>): String = base.compose(parts)
}
data class Style(val size: Float, val color: Int = 0)
internal object Native { fun call() {} }
private fun helper() {}
fun <T> List<T>.second(): T = this[1]
typealias Words = Map<Word, String>
"""

CPP_SOURCE = """
#ifndef X_HPP
#define X_HPP
#include <string>
namespace math_motif {
// A comment; with { punctuation.
class Error : public std::runtime_error {
 public:
  using std::runtime_error::runtime_error;
};
class Node {
 public:
  std::string name;
  std::map<std::string, std::string> attributes;
  Node() = default;
  explicit Node(std::string element, std::map<std::string, std::string> map = {}) : name(std::move(element)), attributes(std::move(map)) {}
  ~Node() {}
  Node &operator=(const Node &other) { return *this; }
  bool operator==(const Node &other) const { return true; }
  static Node parse(std::string_view xml);
  const std::string &text() const noexcept { return text_; }
  using Pixels = std::shared_ptr<const std::vector<std::uint8_t>>;
#if defined(_WIN32)
  void draw(ID2D1RenderTarget *target, float x = 0) const {
    struct Local { int value; };
  }
#endif
 private:
  static Node parse_input(std::string_view input);
  std::string text_;
};
struct Color {
  float red = 0, green = 0;
  float alpha = 1;
 private:
  int hidden;
};
enum class Stretch { horizontal, vertical = 2 };
using Provider = std::function<std::optional<Node>(const std::string &source)>;
struct Style {
  explicit Style(float size = 16) : font_size(size) {}
  float font_size;
  struct Inner { int depth; };
};
namespace detail {
inline int helper() { return 1; }
struct Hidden { int value; };
}  // namespace detail
inline Node Node::parse(std::string_view xml) { return parse_input(xml); }
class Vocabulary {
 public:
  virtual ~Vocabulary() = default;
  virtual std::string language() const = 0;
};
class Regional final : public Vocabulary {
 public:
  std::string language() const override { return "x"; }
};
constexpr std::size_t word_count = 3;
inline std::vector<std::string> locales() { return {}; }
[[nodiscard]] inline Node read(const Node &node, std::string_view locale = "en") { return node; }
}  // namespace math_motif
#endif
"""

CSHARP_SOURCE = """
using System;
namespace MathMotif;
/// <summary>A comment with { a brace.</summary>
public sealed class Node : IEquatable<Node>
{
    public string Name { get; }
    public IReadOnlyDictionary<string, string> Attributes { get; }
    public int? Offset { get; init; }
    private static readonly List<Node> None = new() { };
    internal long Pointer => 0;
    public Node(string name, IReadOnlyDictionary<string, string>? attributes = null)
    {
        Name = name;
    }
    public Node Copy(
        string? name = null,
        int? offset = null) =>
        new(name ?? Name);
    public string Description => Read(this, "en").Text;
    public bool Equals(Node? other) => other is not null;
    public override bool Equals(object? other) => false;
    public override string ToString() => $"Node({Name})";
    public static Node Parse(ReadOnlySpan<byte> xml) => new("math");
    public byte[] Render(int width, (int, int) size) { return Array.Empty<byte>(); }
    public static bool operator ==(Node a, Node b) => true;
    public sealed class Row
    {
        internal Row(int index) { }
        public float OriginX { get; }
        public void Draw(IntPtr target) => owner.Draw(index);
    }
    private sealed class Pictures : IDisposable { public void Dispose() { } }
}
public abstract class Failure : Exception
{
    private Failure(string message) : base(message) { }
    public sealed class Unsupported : Failure
    {
        public Unsupported(string element) : base($"unsupported: {element}") => Element = element;
        public string Element { get; }
    }
}
public readonly record struct Color(float Red, float Green, float Alpha = 1f)
{
    public static Color Black { get; } = new(0f, 0f);
}
public readonly record struct Element(string? Id, IReadOnlyList<string> Parts);
public sealed record Style(float FontSize)
{
    public Color Color { get; init; } = Color.Black;
}
public enum Stretch
{
    /// <summary>Wide.</summary>
    Horizontal,
    Vertical = 2,
}
public delegate Image? Provider(string source);
public interface IVocabulary
{
    string Language { get; }
    IReadOnlySet<Word> Before => new HashSet<Word>();
    string Compose(Phrase phrase, IReadOnlyList<string> parts);
}
public class Regional : IVocabulary
{
    public string Language { get; }
    public virtual string Compose(Phrase phrase, IReadOnlyList<string> parts) => "";
}
internal static class Limits { public const int Depth = 64; }
[StructLayout(LayoutKind.Sequential)]
internal struct Native { public double X, Y; }
"""


class ReaderTests(ParityCase):
    def changed(self, text, old, new):
        self.assertEqual(text.count(old), 1, old)
        return text.replace(old, new)

    def test_swift(self):
        self.assertEqual(self.names(swift, SWIFT_SOURCE), sorted([
            "Shape", "Shape.width", "Shape.height", "Shape.name", "Shape.count", "Shape.area", "Shape.init(_:width:options:)",
            "Shape.make(from:_:)", "Shape.subscript(_:)", "Shape.Kind", "Shape.Kind.round", "Shape.Kind.square", "Shape.Kind.other",
            "Shape.draw(in:)", "Shape.scaled(by:)", "Drawable", "Drawable.Surface", "Drawable.title", "Drawable.draw(_:at:)"]))

    def test_kotlin(self):
        self.assertEqual(self.names(kotlin, KOTLIN_SOURCE), sorted([
            "Node", "Node.name", "Node.text", "Node.attributes", "Node.description", "Node.Row", "Node.Row.x", "Node.Row.draw",
            "Node.parse", "Node.LIMIT", "Failure", "Failure.Unsupported", "Failure.Unsupported.element", "Failure.Limit", "Corner",
            "Corner.LEFT", "Corner.RIGHT", "Word", "Word.code", "Word.PLUS", "Word.MINUS", "Word.spoken", "Provider", "Provider.image",
            "Vocabulary", "Vocabulary.language", "Vocabulary.before", "Vocabulary.compose", "Regional", "Style", "Style.size",
            "Style.color", "List.second", "Words"]))

    def test_cpp(self):
        self.assertEqual(self.names(cpp, CPP_SOURCE), sorted([
            "Error", "Node", "Node::name", "Node::attributes", "Node::parse", "Node::text", "Node::Pixels", "Node::draw", "Color",
            "Color::red", "Color::green", "Color::alpha", "Stretch", "Stretch::horizontal", "Stretch::vertical", "Provider", "Style",
            "Style::font_size", "Style::Inner", "Style::Inner::depth", "Vocabulary", "Vocabulary::language", "Regional", "word_count",
            "locales", "read"]))

    def test_csharp(self):
        self.assertEqual(self.names(csharp, CSHARP_SOURCE), sorted([
            "Node", "Node.Name", "Node.Attributes", "Node.Offset", "Node.Copy", "Node.Description", "Node.Equals", "Node.Parse",
            "Node.Render", "Node.Row", "Node.Row.OriginX", "Node.Row.Draw", "Failure", "Failure.Unsupported",
            "Failure.Unsupported.Element", "Color", "Color.Red", "Color.Green", "Color.Alpha", "Color.Black", "Element", "Element.Id",
            "Element.Parts", "Style", "Style.FontSize", "Style.Color", "Stretch", "Stretch.Horizontal", "Stretch.Vertical", "Provider",
            "IVocabulary", "IVocabulary.Language", "IVocabulary.Before", "IVocabulary.Compose", "Regional", "Regional.Language",
            "Regional.Compose"]))

    def test_a_name_has_the_line_of_its_declaration(self):
        self.assertEqual(names_of(swift, "a.swift", SWIFT_SOURCE)["Shape.make(from:_:)"], "a.swift:12")
        self.assertEqual(names_of(kotlin, "a.kt", KOTLIN_SOURCE)["Node.parse"], "a.kt:26")
        self.assertEqual(names_of(cpp, "a.hpp", CPP_SOURCE)["Node::name"], "a.hpp:13")
        self.assertEqual(names_of(csharp, "a.cs", CSHARP_SOURCE)["Node.Row.Draw"], "a.cs:31")

    def test_an_added_public_name_is_read(self):
        for reader, source, old, new, name in (
            (swift, SWIFT_SOURCE, "var secret: Int", "public var secret: Int", "Shape.secret"),
            (swift, SWIFT_SOURCE, "func hidden() {}", "public func draw(on page: Page) {}", "Shape.draw(on:)"),
            (kotlin, KOTLIN_SOURCE, "private fun secret() {}", "fun secret() {}", "Node.secret"),
            (kotlin, KOTLIN_SOURCE, "private val hidden: Int = 0,", "val hidden: Int = 0,", "Node.hidden"),
            (cpp, CPP_SOURCE, " private:\n  static Node parse_input(std::string_view input);",
             "  static Node parse_input(std::string_view input);\n private:", "Node::parse_input"),
            (cpp, CPP_SOURCE, "vertical = 2", "vertical = 2, both", "Stretch::both"),
            (csharp, CSHARP_SOURCE, "internal long Pointer", "public long Pointer", "Node.Pointer"),
            (csharp, CSHARP_SOURCE, "float Alpha = 1f)", "float Alpha = 1f, bool Dark = false)", "Color.Dark"),
        ):
            with self.subTest(name=name):
                before, after = self.names(reader, source), self.names(reader, self.changed(source, old, new))
                self.assertEqual(sorted(set(after) - set(before)), [name])

    def test_what_is_not_understood_fails(self):
        self.not_understood(swift, "public struct A {\n    public macro b()\n}", "a.source: line 2", "not known here")
        self.not_understood(swift, "public struct A\n{\n}", "a.source: line 1", "`A`")
        self.not_understood(swift, "public struct A {\n    public let (b, c) = pair\n}", "a.source: line 2", "`let`")
        self.not_understood(kotlin, "class A {\n    val (b, c) = pair\n}", "a.source: line 2", "`val`")
        self.not_understood(kotlin, "class A {\n    fun b() {\n", "a.source: line 1", "bracket")
        self.not_understood(cpp, "struct A {\n  int b[2] = {1, 2}, c;\n};", "a.source: line 2", "without a name")
        self.not_understood(csharp, "public class A\n{\n    public (int, int) Size { get; }\n}", "a.source: line 3", "without a name")
        self.not_understood(csharp, "public class A\n{\n    public int this[int index] => 0;\n}", "a.source: line 3")


TABLES = """
# Parity

A `code span` outside the tables is not a name.

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Parse | `Node.parse(xml:)` | `Node.parse` | `Node::parse` | `Node.Parse` |
| Words | `Symbols.*`: a property each. | `Word.*` | `Word::*` | `Word.*` |
| Draw a row | `Row.draw(in:)` | `Row.draw` | `Layout::draw_row`, by index: a `Layout::Row` is numbers. | `Row.Draw` |
| Render | Absent: a host draws into a bitmap. | Absent: a host draws into a bitmap. | `Layout::render` | `Layout.Render` |

| Other | Table |
| --- | --- |
| `Not.a.name` | here |

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Compare | No name: the == operator. | No name: equals. | No name: the == operator. | `Node.Equals` |
"""


class TableTests(ParityCase):
    def changed(self, old, new):
        self.assertEqual(TABLES.count(old), 1, old)
        return tables(TABLES.replace(old, new), "a.md")

    def test_the_names_of_each_binding(self):
        named, problems = tables(TABLES, "a.md")
        self.none(problems)
        self.assertEqual(named, {
            "Swift": {"Node.parse(xml:)": "Parse", "Symbols.*": "Words", "Row.draw(in:)": "Draw a row"},
            "Kotlin": {"Node.parse": "Parse", "Word.*": "Words", "Row.draw": "Draw a row"},
            "C++": {"Node::parse": "Parse", "Word::*": "Words", "Layout::draw_row": "Draw a row", "Layout::Row": "Draw a row",
                    "Layout::render": "Render"},
            "C#": {"Node.Parse": "Parse", "Word.*": "Words", "Row.Draw": "Draw a row", "Layout.Render": "Render", "Node.Equals": "Compare"},
        })

    def test_a_cell_names_something_or_says_why_not(self):
        for old, new in (("| `Row.draw` |", "| |"), ("| `Row.draw` |", "| The layout draws it. |"), ("| `Row.draw` |", "| Absent |"),
                         ("| `Row.draw` |", "| Absent: |"), ("| No name: equals. |", "| None: equals. |")):
            with self.subTest(new=new):
                self.one(self.changed(old, new)[1], "a.md:", "the Kotlin cell of", "`Absent:` or `No name:`")
        self.one(self.changed("| `Layout::render` |", "| Layout::render |")[1], "a.md:11", "the C++ cell of \"Render\"")

    def test_a_row_has_a_cell_for_each_binding(self):
        self.one(self.changed("| `Node::parse` | `Node.Parse` |", "| `Node::parse` |")[1], "a.md:8", "\"Parse\" has 4 cells, not the 5")
        self.one(self.changed("| `Node.Equals` |", "| `Node.Equals` | `Node.Equals` |")[1], "a.md:19", "has 6 cells")

    def test_a_capability_has_one_row(self):
        self.one(self.changed("| Compare |", "| Parse |")[1], "a.md:19", "two rows \"Parse\"")

    def test_a_document_without_the_tables(self):
        self.one(tables("# Parity\n\n| Other | Table |\n| --- | --- |\n| a | b |\n", "a.md")[1], "a.md: no table has the columns")


class ComparisonTests(ParityCase):
    NAMED = {"Layout::draw_row": "Draw a row", "Layout::Row": "Draw a row", "Word::*": "Words"}
    OFFERED = {"Layout::draw_row": "a.hpp:9", "Layout::Row": "a.hpp:5", "Word": "a.hpp:20", "Word::plus": "a.hpp:20"}

    def test_the_same_names_pass(self):
        self.none(compare("C++", self.OFFERED, self.NAMED, "a.md"))

    def test_a_name_that_the_tables_lack(self):
        self.one(compare("C++", {**self.OFFERED, "Layout::render": "a.hpp:12"}, self.NAMED, "a.md"),
                 "C++: `Layout::render`, declared at a.hpp:12, is in no row of a.md", "fill in the cell of each other binding")

    def test_a_name_that_the_sources_lack(self):
        self.one(compare("C++", self.OFFERED, {**self.NAMED, "Layout::Row::draw": "Draw a row"}, "a.md"),
                 "C++: a.md has `Layout::Row::draw` in the row \"Draw a row\"", "src/bindings/windows/cpp/include")

    def test_a_name_with_a_star_is_a_type_and_its_members(self):
        self.assertTrue(covers("Word.*", "Word") and covers("Word.*", "Word.PLUS") and covers("Word::*", "Word::plus"))
        self.assertFalse(covers("Word.*", "Words") or covers("Word.*", "WordList.first") or covers("Word", "Word.PLUS"))
        self.one(compare("C++", {"Layout::draw_row": "a.hpp:9", "Layout::Row": "a.hpp:5"}, self.NAMED, "a.md"), "`Word::*`")
        self.one(compare("Kotlin", {"Word": "a.kt:1", "Words": "a.kt:2"}, {"Word.*": "Words"}, "a.md"), "Kotlin: `Words`")


class RepositoryTests(ParityCase):
    """The files as they are."""

    def test_the_tables_are_in_their_form(self):
        self.none(tables((ROOT / TABLE).read_text(encoding="utf-8"))[1])

    def test_each_binding_offers_what_the_tables_name(self):
        named, _ = tables((ROOT / TABLE).read_text(encoding="utf-8"))
        problems = []
        for binding in BINDINGS:
            offered = names_in(binding)
            self.assertTrue(offered, binding)
            problems += compare(binding, offered, named[binding])
        self.none(problems)


if __name__ == "__main__":
    unittest.main()
