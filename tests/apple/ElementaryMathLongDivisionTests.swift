import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    /// 406 ÷ 7 = 58, each number with a digit of its own: 7 in the divisor, 8 in the result,
    /// 4 in the dividend.
    func division(_ style: String?, divisor: String = "<mn>7</mn>", result: String = "<mn>58</mn>") -> String {
        let attribute = style.map { " longdivstyle=\"\($0)\"" } ?? ""
        return "<mlongdiv\(attribute)>\(divisor)\(result)<mn>406</mn><msgroup position='1' shift='-1'>"
            + "<msgroup><mn>35</mn><msline length='2'/></msgroup>"
            + "<msgroup><mn>56</mn><mn>56</mn><msline length='2'/><mn>0</mn></msgroup></msgroup></mlongdiv>"
    }

    static let styles = ["lefttop", "stackedrightright", "mediumstackedrightright", "shortstackedrightright", "righttop",
                                 "left/\\right", "left)(right", ":right=right", "stackedleftleft", "stackedleftlinetop"]

    /// Everything a style draws, to tell two apart.
    func signature(_ drawing: Drawing) -> String {
        func number(_ value: CGFloat) -> String { String(Int((value * 10).rounded())) }
        func numbers(_ values: CGFloat...) -> String { values.map(number).joined(separator: ",") }
        return (drawing.glyphs.map { "\($0.name)@\(numbers($0.origin.x, $0.origin.y))" }
            + drawing.rules.map { "rule@\(numbers($0.rect.minX, $0.rect.minY, $0.rect.width, $0.rect.height))" }
            + drawing.segments.map { "stroke@\(numbers($0.from.x, $0.from.y, $0.to.x, $0.to.y))" }).joined(separator: " ")
    }

    @Test("testEveryLongDivisionStyleIsItsOwnLayout") @MainActor func testEveryLongDivisionStyleIsItsOwnLayout() throws {
        var signatures: [String: String] = [:]
        let rule = constants.fractionRuleThickness * em
        for style in Self.styles {
            let body = division(style)
            try assertCoversInk(body)
            let drawn = try drawing(body)
            signatures[style] = signature(drawn)
            let seven = try drawn.glyph("seven"), eight = try drawn.glyph("eight"), four = try drawn.glyph("four")
            let six = try #require(drawn.all("six").first { $0.origin.y == four.origin.y }, Comment(rawValue: style))
            let five = try #require(drawn.all("five").first { $0.origin.y == eight.origin.y }, Comment(rawValue: style))
            // The work is the same everywhere: 35 under 40, a line, 56 under the 0 and the 6.
            let work = drawn.glyphs.filter {
                $0.origin.y < four.origin.y - 1 && $0.origin.x >= four.origin.x - 1 && $0.origin.x <= six.origin.x + 1
            }
            #expect(work.map(\.name).joined(separator: " ") == "three five five six five six zero", Comment(rawValue: style))
            equal(try drawn.glyph("three").origin.x, four.origin.x, style)
            equal(try drawn.glyph("zero", 1).origin.x, six.origin.x, style)
            equal(seven.origin.y, four.origin.y, "the divisor stands on the dividend's line: \(style)")
            // The frame is what is not one of the two lines of the work.
            let lines = drawn.horizontals.filter {
                $0.minX >= four.origin.x - 0.01 && $0.maxX <= six.right + 0.01 && $0.maxY < four.ink.minY
            }
            #expect(lines.count == 2, Comment(rawValue: style))
            let frame = drawn.horizontals.filter { !lines.contains($0) }, verticals = drawn.verticals
            for line in frame { equal(line.height, rule, style) }
            for line in verticals { equal(line.width, rule, style) }
            if ["lefttop", "righttop", "stackedleftlinetop"].contains(style) {
                // The result is a row of the stack: ones over ones, above a bar over the dividend.
                #expect(eight.ink.minY > four.ink.maxY, Comment(rawValue: style))
                equal(eight.origin.x, six.origin.x, style)
                equal(five.origin.x, try drawn.glyph("zero").origin.x, style)
                let bar = try #require(frame.first { $0.minY > four.ink.maxY && $0.maxY < eight.ink.minY }, Comment(rawValue: style))
                #expect(bar.minX <= four.origin.x, Comment(rawValue: style))
                #expect(bar.maxX >= six.right - 0.01, Comment(rawValue: style))
            } else {
                #expect(eight.origin.y <= four.origin.y, Comment(rawValue: style))
            }
            /// Left to right on the dividend's line.
            func assertInOrder(_ glyphs: [Glyph]) {
                #expect(glyphs.map(\.origin.x) == glyphs.map(\.origin.x).sorted(), Comment(rawValue: style))
                for glyph in glyphs { equal(glyph.origin.y, four.origin.y, style) }
            }
            switch style {
            case "lefttop":
                // 7 ) 406 with the hook between them, from the bar down past the baseline.
                #expect(seven.right < four.origin.x)
                #expect(drawn.segments.filter(\.isCurve).count == 1)
                let hook = drawn.segments[0]
                #expect(hook.from.x > seven.right); #expect(hook.from.x < four.origin.x)
                equal(hook.from.x, hook.to.x)
                #expect(hook.from.y > four.ink.maxY); #expect(hook.to.y < four.origin.y)
                #expect(frame.count == 1); #expect(verticals.isEmpty)
                equal(frame[0].minX, hook.from.x - rule / 2); equal(frame[0].maxX, six.right)
            case "stackedrightright", "mediumstackedrightright", "shortstackedrightright":
                // 406 | 7 over a line over 58.
                #expect(seven.origin.x > six.right, Comment(rawValue: style))
                #expect(eight.ink.maxY < seven.ink.minY, Comment(rawValue: style))
                #expect(five.origin.x > six.right, Comment(rawValue: style))
                #expect(verticals.count == 1, Comment(rawValue: style)); #expect(frame.count == 1, Comment(rawValue: style))
                #expect(drawn.segments.isEmpty, Comment(rawValue: style))
                #expect(verticals[0].minX > six.right, Comment(rawValue: style))
                #expect(verticals[0].maxX < seven.origin.x, Comment(rawValue: style))
                equal(frame[0].minX, verticals[0].minX, style)
                #expect(frame[0].maxX >= eight.right, Comment(rawValue: style))
                #expect(frame[0].maxY < seven.ink.minY, Comment(rawValue: style))
                #expect(frame[0].minY > eight.ink.maxY, Comment(rawValue: style))
                #expect(verticals[0].maxY > seven.ink.maxY, Comment(rawValue: style))
                switch style {
                case "stackedrightright":
                    equal(verticals[0].height, drawn.box.height, "the height of the work")
                case "mediumstackedrightright":
                    #expect(verticals[0].minY < eight.ink.minY, "down past the result")
                    #expect(try verticals[0].minY > drawn.glyph("five", 2).ink.maxY, "but no further")
                default:
                    equal(verticals[0].minY, frame[0].minY, "down to the line under the divisor only")
                }
            case "righttop":
                // 58 over a bar; under it 406 and the 7 in a corner: a line before it and one under it.
                #expect(seven.origin.x > six.right)
                #expect(verticals.count == 1); #expect(frame.count == 2); #expect(drawn.segments.isEmpty)
                #expect(verticals[0].minX > six.right); #expect(verticals[0].maxX < seven.origin.x)
                let bar = try #require(frame.max { $0.minY < $1.minY }), under = try #require(frame.min { $0.minY < $1.minY })
                equal(bar.minX, 0); #expect(bar.maxX > seven.right)
                equal(under.minX, verticals[0].minX); equal(under.maxX, bar.maxX)
                #expect(under.maxY < seven.ink.minY)
                equal(verticals[0].maxY, bar.maxY); equal(verticals[0].minY, under.minY)
            case "left/\\right", "left)(right":
                // 7 / 406 \ 58 or 7 ) 406 ( 58 on one line.
                let open = try drawn.glyph(style == "left)(right" ? "parenright" : "slash")
                let close = try drawn.glyph(style == "left)(right" ? "parenleft" : "backslash")
                assertInOrder([seven, open, four, six, close, five, eight])
                #expect(open.origin.x >= seven.right, Comment(rawValue: style))
                #expect(close.origin.x >= six.right, Comment(rawValue: style))
                #expect(frame.isEmpty && verticals.isEmpty && drawn.segments.isEmpty, Comment(rawValue: style))
            case ":right=right":
                // 406 : 7 = 58 on one line.
                assertInOrder([four, six, try drawn.glyph("colon"), seven, try drawn.glyph("equal"), five, eight])
                equal(four.origin.x, 0)
                #expect(frame.isEmpty && verticals.isEmpty && drawn.segments.isEmpty)
            case "stackedleftleft":
                // 7 over a line over 58, flush against a line the height of the work, then 406.
                #expect(seven.right < four.origin.x); #expect(eight.right < four.origin.x)
                #expect(eight.ink.maxY < seven.ink.minY)
                equal(seven.right, eight.right)
                #expect(verticals.count == 1); #expect(frame.count == 1); #expect(drawn.segments.isEmpty)
                #expect(verticals[0].minX > seven.right); #expect(verticals[0].maxX < four.origin.x)
                equal(verticals[0].height, drawn.box.height)
                equal(frame[0].minX, 0); equal(frame[0].maxX, verticals[0].minX)
                #expect(frame[0].maxY < seven.ink.minY); #expect(frame[0].minY > eight.ink.maxY)
            case "stackedleftlinetop":
                // 58 over a bar that turns down before 406; the 7 left of that, underlined.
                #expect(seven.right < four.origin.x)
                #expect(verticals.count == 1); #expect(frame.count == 2); #expect(drawn.segments.isEmpty)
                #expect(verticals[0].minX > seven.right); #expect(verticals[0].maxX < four.origin.x)
                let bar = try #require(frame.max { $0.minY < $1.minY }), under = try #require(frame.min { $0.minY < $1.minY })
                equal(bar.minX, verticals[0].minX); equal(bar.maxX, six.right)
                equal(under.minX, 0); equal(under.maxX, verticals[0].maxX)
                #expect(under.maxY < seven.ink.minY)
                equal(verticals[0].maxY, bar.maxY); equal(verticals[0].minY, under.minY)
                #expect(verticals[0].height < drawn.box.height / 3)
            default: Issue.record(Comment(rawValue: style))
            }
        }
        #expect(Set(signatures.values).count == 10, "no two styles draw the same")
        // lefttop is the default, and what an unknown value falls back to. Values are trimmed.
        for style in [nil, "nonsense", " lefttop "] {
            #expect(signature(try drawing(division(style))) == signatures["lefttop"], Comment(rawValue: style ?? "default"))
        }
        #expect(signature(try drawing(division(":right=right "))) == signatures[":right=right"])
        #expect(signature(try drawing(division("mediumrightright"))) == signatures["mediumstackedrightright"])
    }

    /// The specification's example (3.6.8.3), whose work runs past the dividend's decimal point.
    @Test("testLongDivisionWorkFollowsTheDividendsColumns") @MainActor func testLongDivisionWorkFollowsTheDividendsColumns() throws {
        func division(_ style: String) -> String {
            "<mlongdiv longdivstyle=\"\(style)\"><mn> 3 </mn><mn> 435.3</mn><mn> 1306</mn><msgroup position='2' shift='-1'>"
                + "<msgroup><mn> 12</mn><msline length='2'/></msgroup>"
                + "<msgroup><mn> 10</mn><mn> 9</mn><msline length='2'/></msgroup>"
                + "<msgroup><mn> 16</mn><mn> 15</mn><msline length='2'/><mn> 1.0</mn></msgroup>"
                + "<msgroup position='-1'><mn> 9</mn><msline length='3'/><mn> 1</mn></msgroup></msgroup></mlongdiv>"
        }
        let us = try drawing(division("lefttop"))
        #expect((0..<10).map { us.row($0).map(\.name).joined(separator: " ") } == ["four three five period three", "three one three zero six", "one two", "one zero", "nine", "one six",
                        "one five", "one period zero", "nine", "one"])
        let dividend = Array(us.row(1).dropFirst()), result = us.row(0)
        equal(result[2].origin.x, dividend[3].origin.x, "435.3 has its ones over those of 1306")
        equal(result[4].right, us.box.width, "and its tenths past them")
        equal(us.row(2)[0].origin.x, dividend[0].origin.x); equal(us.row(3)[1].origin.x, dividend[2].origin.x)
        equal(us.row(4)[0].origin.x, dividend[2].origin.x); equal(us.row(5)[1].origin.x, dividend[3].origin.x)
        equal(us.row(7)[0].origin.x, dividend[3].origin.x, "1.0 aligns on its point, not its last digit")
        equal(us.row(7)[1].origin.x, result[3].origin.x)
        equal(us.row(8)[0].origin.x, us.row(7)[2].origin.x); equal(us.row(9)[0].origin.x, us.row(7)[2].origin.x)
        let last = try #require(us.horizontals.min { $0.minY < $1.minY })
        equal(last.minX, us.row(7)[0].origin.x); equal(last.maxX, us.row(7)[2].right)
        // Beside the dividend, the divisor follows its digits, not the columns the work adds on the right.
        let following = [(":right=right", "colon", 0), ("left/\\right", "backslash", 0), ("shortstackedrightright", "three", 1)]
        for (style, name, index) in following {
            let drawn = try drawing(division(style))
            let next = try drawn.glyph(name, index)
            #expect(next.origin.x - (try drawn.glyph("six").right) < em, Comment(rawValue: style))
            #expect(try drawn.glyph("zero", 2).right > next.origin.x, Comment(rawValue: style))
            try assertCoversInk(division(style))
        }
        let french = try drawing(division("stackedrightright"))
        #expect(try french.verticals[0].minX > french.glyph("zero", 2).right)
    }

    @Test("testLongDivisionWithMissingParts") @MainActor func testLongDivisionWithMissingParts() throws {
        #expect(throws: MathLayoutError.invalidMarkup("mlongdiv")) { try stackBox("<mlongdiv><mn>7</mn></mlongdiv>") }
        for style in Self.styles {
            // An unfinished division: no result yet, no divisor, neither, or parts that are groups.
            for (divisor, result) in [("<mn>7</mn>", "<none/>"), ("<none/>", "<mn>58</mn>"), ("<none/>", "<none/>"),
                                      ("<msrow><mn>7</mn></msrow>", "<msgroup><mn>58</mn><msline/></msgroup>")] {
                try assertCoversInk(division(style, divisor: divisor, result: result))
            }
            let bare = try drawing("<mlongdiv longdivstyle=\"\(style)\"><mn>7</mn><mn>58</mn></mlongdiv>")
            #expect(Set(["seven", "five", "eight"]).isSubset(of: bare.glyphs.map(\.name)), Comment(rawValue: style))
            #expect(bare.box.width > 0, Comment(rawValue: style))
            let unfinished = try drawing(division(style, result: "<none/>"))
            #expect(unfinished.all("eight").isEmpty, Comment(rawValue: style))
            equal(try unfinished.glyph("seven").origin.y, try unfinished.glyph("four").origin.y, style)
        }
    }
}
