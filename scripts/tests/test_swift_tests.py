"""Every Swift test runs on the main actor and has the time limit, as doc/developer-guide.md#gate-bounds
says and why. No one declaration gives both to the whole test target, so each test and each suite declares
them, and these tests read the declarations."""
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
LIMIT = ".timeLimit(.minutes(10))"
COMMENT = re.compile(r"^\s*//")
# A test's attributes, up to its name: those before @Test on its line, and those between @Test and `func`.
TEST = re.compile(r"^([ \t]*)((?:@\w+(?:\([^\n]*?\))?[ \t]+)*)@Test\b(.*?)\bfunc\s+(\w+|`[^`\n]+`)", re.M | re.S)
# A type or extension at the outermost level, which holds the indented tests that follow it.
TYPE = re.compile(r"^((?:@.*[ \t\n])?)(?:(?:public|internal|fileprivate|private|final|nonisolated)[ \t]+)*"
                  r"(struct|class|actor|enum|extension)[ \t]+(\w+)", re.M)


def faults(sources):
    """What the tests in sources, a name and a text for each file, lack, and the number of tests read."""
    texts = {name: "\n".join("" if COMMENT.match(line) else line for line in text.splitlines())
             for name, text in sources.items()}
    # The type may have its tests in an extension, in another file.
    limited = {kind[3] for text in texts.values() for kind in TYPE.finditer(text)
               if kind[2] != "extension" and "@Suite(" in kind[1] and LIMIT in kind[1]}
    found, count = [], 0
    for name, text in texts.items():
        tests = list(TEST.finditer(text))
        count += len(tests)
        if len(tests) != len(re.findall(r"@Test\b", text)):
            found.append(f"{name}: has a test whose declaration this cannot read")
        for test in tests:
            attributes = test[2] + test[3]
            if not re.search(r"@MainActor\b", attributes):
                found.append(f"{name}: {test[4]} is not @MainActor")
            holders = [kind[3] for kind in TYPE.finditer(text, 0, test.start())] if test[1] else []
            if LIMIT not in attributes and not (holders and holders[-1] in limited):
                found.append(f"{name}: {test[4]} has no {LIMIT}, on its suite or its own")
    return found, count


class SwiftTestDeclarations(unittest.TestCase):
    def test_every_swift_test_is_on_the_main_actor_with_the_time_limit(self):
        listing = subprocess.run(["git", "ls-files", "-z", "tests/apple/*.swift"], cwd=ROOT, capture_output=True,
                                 check=True, timeout=60).stdout.decode()
        found, count = faults({path: (ROOT / path).read_text() for path in listing.split("\0") if path})
        self.assertEqual(found, [])
        self.assertTrue(count)

    def test_what_a_declaration_lacks_is_found(self):
        suite = f"@Suite({LIMIT}) struct Good: Base {{\n"
        for text, expected in (
                (suite + "    @Test @MainActor func a() {}\n}", []),
                (suite + '    @Test("a func") @MainActor func a() {}\n    @MainActor @Test func b() {}\n}', []),
                (suite + "    @Test(arguments: [\n        1, 2,\n    ]) @MainActor func a(_: Int) {}\n}", []),
                (suite + "}\nextension Good {\n    @Test @MainActor func a() {}\n}", []),
                (f"@Suite({LIMIT})\nfinal class Good {{\n    @Test @MainActor func a() {{}}\n}}", []),
                (f"@Test({LIMIT}) @MainActor func a() {{}}", []),
                (suite + "    // A @Test in a comment.\n    @Test @MainActor func a() {}\n}", []),
                (suite + "    @Test func a() {}\n    @MainActor func helper() {}\n}", ["a is not @MainActor"]),
                (suite + "    @Test func a() {}\n    @Test @MainActor func b() {}\n}", ["a is not @MainActor"]),
                ("struct Bad {\n    @Test @MainActor func a() {}\n}", ["a has no"]),
                (suite + "}\nstruct Bad {\n    @Test @MainActor func a() {}\n}", ["a has no"]),
                (suite + "}\n@Test @MainActor func a() {}", ["a has no"]),
                ("@Suite(.timeLimit(.minutes(5))) struct Bad {\n    @Test @MainActor func a() {}\n}", ["a has no"]),
                (suite + "    @Test @MainActor var a = 1\n}", ["cannot read"])):
            with self.subTest(text=text):
                found, _ = faults({"T.swift": text})
                self.assertEqual(len(found), len(expected), found)
                for fault, part in zip(found, expected):
                    self.assertIn(part, fault)


if __name__ == "__main__":
    unittest.main()
