import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    /// What a division draws before and after its dividend, and what the dividend's stack draws: as
    /// rectangles, a glyph's its advance wide and its ink high, with x from the dividend's first digit.
    private struct Sides {
        var before: [CGRect] = [], after: [CGRect] = [], work: [CGRect] = []
        /// Where what precedes the dividend ends, where what follows it starts, and where the box ends.
        var trailing: CGFloat { before.map(\.maxX).max() ?? 0 }
        var leading: CGFloat { after.map(\.minX).min() ?? 0 }
        var right: CGFloat = 0
    }

    /// 1 ÷ 8 = 0.125 with `work` under the 1: rows that reach past it, or none. Color tells what is drawn
    /// apart: the dividend and the work are lime, the divisor red and the result blue, which leaves the
    /// frame and the signs black. The top is on the baseline, so that work moves nothing up or down.
    private func eighth(_ style: String, work: String = "", divisor: String = "<mn>8</mn>",
                        result: String = "<mn>0.125</mn>") -> String {
        "<mlongdiv longdivstyle=\"\(style)\" align='top'><msgroup mathcolor='red'>\(divisor)</msgroup>"
            + "<msgroup mathcolor='blue'>\(result)</msgroup><mn mathcolor='lime'>1</mn>"
            + "<msgroup mathcolor='lime'>\(work)</msgroup></mlongdiv>"
    }

    /// The work of 1 ÷ 8: 10 − 8, 20 − 16, 40 − 40. Its first row is a column longer than the dividend.
    private static let eighths = "<msgroup position='-1' shift='-1'><msgroup><mn>10</mn><mn>8</mn><msline length='2'/></msgroup>"
        + "<msgroup><mn>20</mn><mn>16</mn><msline length='2'/></msgroup>"
        + "<msgroup><mn>40</mn><mn>40</mn><msline length='2'/><mn>0</mn></msgroup></msgroup>"

    /// The sides of a division that `eighth` wrote, having asserted that nothing on either is drawn over
    /// anything of the dividend's stack, and that the box covers them all.
    private func sides(_ body: String, sourceLocation: SourceLocation = #_sourceLocation) throws -> Sides {
        let drawn = try drawing(body), lime = namedColor("lime")
        let dividend = try #require(drawn.glyphs.first { $0.color == lime }, Comment(rawValue: body), sourceLocation: sourceLocation).origin.x
        var sides = Sides(right: drawn.box.width - dividend)
        func sort(_ rect: CGRect, _ color: CGColor) {
            let rect = rect.offsetBy(dx: -dividend, dy: 0)
            if color == lime { sides.work.append(rect) } else if rect.midX < 0 { sides.before.append(rect) } else {
                sides.after.append(rect)
            }
        }
        for glyph in drawn.glyphs {
            sort(CGRect(x: glyph.origin.x, y: glyph.ink.minY, width: glyph.advance, height: glyph.ink.height), glyph.color)
        }
        for rule in drawn.rules { sort(rule.rect, rule.color) }
        for part in sides.before + sides.after {
            for other in sides.work {
                let shared = part.intersection(other)
                #expect(!(shared.width > 0.01 && shared.height > 0.01), "\(part) is drawn over \(other): \(body)", sourceLocation: sourceLocation)
            }
        }
        try assertCoversInk(body, sourceLocation: sourceLocation)
        return sides
    }

    /// Asserts that `moved` are the rectangles that `plain` are, `distance` to the right.
    private func assertMoved(_ moved: [CGRect], _ plain: [CGRect], by distance: CGFloat = 0, _ message: String = "",
                             sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(moved.count == plain.count, Comment(rawValue: message), sourceLocation: sourceLocation)
        for (now, then) in zip(moved, plain) {
            equal(now.minX, then.minX + distance, message, sourceLocation: sourceLocation)
            equal(now.minY, then.minY, message, sourceLocation: sourceLocation)
            equal(now.width, then.width, message, sourceLocation: sourceLocation)
            equal(now.height, then.height, message, sourceLocation: sourceLocation)
        }
    }

    /// 1 ÷ 8 = 0.125. The first row of the work, "10", is level with the result and a column longer than
    /// the dividend, and the result began where the dividend ends: one was drawn over the other. What
    /// follows the dividend follows the "10" instead, as one piece, as far from it as from a dividend.
    @Test("testAShortStackedResultStandsClearOfTheWork") @MainActor func testAShortStackedResultStandsClearOfTheWork() throws {
        let style = "shortstackedrightright", pad = 0.2 * em, rule = constants.fractionRuleThickness * em
        // With no work: a line 0.2 em after the dividend, then the 8 over a line over the result.
        let plain = try sides(eighth(style))
        let digit = plain.work[0].width
        #expect(plain.after.count == 8)
        let line = plain.after[7], bar = plain.after[6]
        equal(line.minX, digit + pad); equal(line.width, rule); equal(plain.leading, line.minX)
        equal(bar.minX, line.minX); equal(bar.minY, line.minY); equal(bar.height, rule); equal(plain.right, bar.maxX)
        equal(plain.after[0].minX, line.maxX + pad, "the divisor"); equal(plain.after[1].minX, line.maxX + pad, "the result")
        equal(bar.maxX, plain.after[5].maxX + pad)
        // With the work, the 0 of "10" is where the line was. All of it is a column further right.
        let moved = try sides(eighth(style, work: Self.eighths))
        let ten = moved.work[2]
        equal(ten.minX, digit + 0.1 * em); #expect(ten.maxX > line.maxX + pad)
        equal(moved.leading, ten.maxX + pad)
        assertMoved(moved.after, plain.after, by: ten.maxX - digit)
        equal(moved.right, moved.after[6].maxX, "and the box with it")
        // The rest of the work runs on under the result as before: only what is level with it is in its way.
        #expect(moved.work.map(\.maxX).max() ?? 0 > moved.leading + 1)
        // Work no longer than the dividend moves nothing, nor does work that is longer further down.
        assertMoved(try sides(eighth(style, work: "<mn>1</mn>")).after, plain.after)
        let lower = try sides(eighth(style, work: "<mn>1</mn>" + Self.eighths))
        assertMoved(lower.after, plain.after)
        #expect(lower.work[3].maxX > lower.leading + 1, "the 10 does reach under the result")
        // A divisor of two rows has the line beside the first row of the work, and that is in its way too.
        let tall = try sides(eighth(style, work: Self.eighths, divisor: "<mn>8</mn><mn>8</mn>"))
        equal(tall.leading, tall.work[2].maxX + pad)
        // The specification's example (3.6.8.3) is as it was: its work is longer than 1306 only well below the result.
        let spec = try drawing("<mlongdiv longdivstyle='\(style)'><mn>3</mn><mn>435.3</mn><mn>1306</mn><msgroup position='2' shift='-1'>"
            + "<msgroup><mn>12</mn><msline length='2'/></msgroup><msgroup><mn>10</mn><mn>9</mn><msline length='2'/></msgroup>"
            + "<msgroup><mn>16</mn><mn>15</mn><msline length='2'/><mn>1.0</mn></msgroup>"
            + "<msgroup position='-1'><mn>9</mn><msline length='3'/><mn>1</mn></msgroup></msgroup></mlongdiv>")
        let six = try spec.glyph("six"), corner = try #require(spec.verticals.first)
        equal(corner.minX, six.right + pad); equal(try spec.glyph("three", 1).origin.x, corner.maxX + pad)
        equal(try spec.glyph("four").origin.x, corner.maxX + pad); equal(spec.box.width, try spec.glyph("three", 3).right + pad)
        // The move is part of the box, so a division that it makes too wide is refused like any other.
        func long(_ digits: Int) -> String {
            let number = String(repeating: "1", count: digits)
            return "<mlongdiv longdivstyle='\(style)'><mn>8</mn><mn>\(number)</mn><mn>1</mn>"
                + "<msrow position='\(1 - digits)'><mn>\(number)</mn></msrow></mlongdiv>"
        }
        let wide = try layout(long(1_500)).width
        #expect(wide > 2 * 1_500 * digit); #expect(wide < MathLimits.extent)
        #expect(throws: MathLayoutError.limitExceeded(.extent)) { try layout(long(3_000)) }
    }

    /// The one-line styles. What is on the dividend's line is a row high and has the work under it, however
    /// far that reaches. A divisor or a result of two rows is level with the first row of the work: where it
    /// would be drawn over that, it and the signs on its side of the dividend stand past the work instead.
    private func assertOneLineStandsClear(_ style: String) throws {
        let space = 0.25 * em, rows = "<mn>0.125</mn><mn>0.000</mn>", pair = "<mn>8</mn><mn>8</mn>"
        let isAfter = style == ":right=right"
        // A row high: 0.25 em from the dividend each side, with the work or without it.
        let flat = try sides(eighth(style)), digit = flat.work[0].width
        equal(flat.leading, digit + space, style)
        if isAfter { #expect(flat.before.isEmpty) } else { equal(flat.trailing, -space, style) }
        for work in [Self.eighths, "<mn>111</mn>", "<msrow position='-6'><mn>111000000</mn></msrow>"] {
            let low = try sides(eighth(style, work: work))
            assertMoved(low.before, flat.before, style); assertMoved(low.after, flat.after, style)
        }
        // A result of two rows, and work that stops short of its second.
        let plain = try sides(eighth(style, result: rows))
        equal(plain.leading, digit + space, style)
        let short = try sides(eighth(style, work: "<msrow position='-1'><mn>10</mn></msrow>", result: rows))
        assertMoved(short.after, plain.after, style); assertMoved(short.before, plain.before, style)
        // Work that reaches into it: the sign that follows the dividend follows the work, and the rest follows the sign.
        let far = try sides(eighth(style, work: "<msrow position='-6'><mn>1000000</mn></msrow>", result: rows))
        #expect(far.work[7].maxX > plain.after[plain.after.count - 5].minX + 1, Comment(rawValue: style))
        equal(far.leading, far.work[7].maxX + space, style)
        assertMoved(far.after, plain.after, by: far.work[7].maxX - digit, style); assertMoved(far.before, plain.before, style)
        equal(far.right, far.after.map(\.maxX).max() ?? 0, style)
        // A divisor of two rows. After the dividend it is as the result is.
        let tall = try sides(eighth(style, divisor: pair))
        guard !isAfter else {
            let moved = try sides(eighth(style, work: "<msrow position='-2'><mn>100</mn></msrow>", divisor: pair))
            #expect(moved.work[3].maxX > tall.after[tall.after.count - 1].minX + 1, Comment(rawValue: style))
            equal(moved.leading, moved.work[3].maxX + space, style)
            return assertMoved(moved.after, tall.after, by: moved.work[3].maxX - digit, style)
        }
        // Before it, it is in the way of work that reaches left of the dividend, and it goes left with its sign.
        let left = try sides(eighth(style, work: "<mn>111</mn>", divisor: pair))
        #expect(left.work[1].minX < tall.before[2].maxX - 1, Comment(rawValue: style))
        equal(left.trailing, left.work[1].minX - space, style)
        assertMoved(left.before, tall.before, by: left.work[1].minX, style); assertMoved(left.after, tall.after, style)
        // Both at once: each side moves away from the dividend by what is in its own way.
        let both = try sides(eighth(style, work: "<msrow position='-6'><mn>111000000</mn></msrow>", divisor: pair, result: rows))
        let outer = try sides(eighth(style, divisor: pair, result: rows))
        assertMoved(both.before, outer.before, by: both.work[1].minX, style)
        assertMoved(both.after, outer.after, by: both.work[9].maxX - digit, style)
    }

    @Test("testLeftSlashRightStandsClearOfTheWork") @MainActor func testLeftSlashRightStandsClearOfTheWork() throws { try assertOneLineStandsClear("left/\\right") }

    @Test("testLeftParenRightStandsClearOfTheWork") @MainActor func testLeftParenRightStandsClearOfTheWork() throws { try assertOneLineStandsClear("left)(right") }

    @Test("testColonRightEqualsRightStandsClearOfTheWork") @MainActor func testColonRightEqualsRightStandsClearOfTheWork() throws { try assertOneLineStandsClear(":right=right") }
}
