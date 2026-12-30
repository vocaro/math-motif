import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension LineBreakingTests {
    @Test("testDefaultIndentation") @MainActor func testDefaultIndentation() throws {
        let body = mi("y") + mo("=") + sum(names)
        // Display style: rows are flush left and the rows after the first are indented by an em.
        let display = try broken(body, width: 150, display: true)
        #expect(display.rows.count > 2)
        #expect(display.rows.map(\.origin.x) == [0] + [CGFloat](repeating: em, count: display.rows.count - 1))
        for row in display.rows { #expect(row.origin.x + row.width <= 150.001) }
        // An inline formula does not indent: its rows continue the text's lines.
        let inline = try broken(body, width: 150)
        #expect(inline.rows.count > 2)
        #expect(inline.rows.map(\.origin.x) == [CGFloat](repeating: 0, count: inline.rows.count))
        // Forced breaks indent the same way.
        let forced = try broken(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta"), display: true)
        #expect(forced.rows.map(\.origin.x) == [0, em])
        #expect(abs(forced.width - max(forced.rows[0].width, em + forced.rows[1].width)) <= 0.001)
        // The em is the formula's.
        let large = try MathLayout(node(body, display: true), style: MathStyle(fontSize: 30, color: black), maximumWidth: 150)
        #expect(large.rows[1].origin.x == 30)
        // An unbreakable unit too wide for what the indentation leaves gives the indentation up.
        let wide = try width(mo("=") + mi("abcdefghijklmnop"))
        let tight = try broken(mi("y") + mo("=") + mi("abcdefghijklmnop") + mo("+") + mi("z"), width: wide - thick + 5, display: true)
        #expect(tight.rows.count == 3)
        #expect(abs(tight.rows[1].origin.x - 5) <= 0.01)
        #expect(tight.rows[2].origin.x == em)
        #expect(tight.widestUnbreakableWidth <= wide - thick + 5)
    }

    @Test("testIndentAlignAndShift") @MainActor func testIndentAlignAndShift() throws {
        let body = mi("y") + mo("=") + sum(names)
        func styled(_ attributes: String, width: CGFloat = 150, display: Bool = true) throws -> MathLayout {
            try broken("<mstyle \(attributes)>\(body)</mstyle>", width: width, display: display)
        }
        // Explicit alignment always applies, in either style, within the line's width.
        for display in [false, true] {
            var layout = try styled("indentalign=\"left\"", display: display)
            #expect(layout.rows.count > 2)
            for row in layout.rows { #expect(row.origin.x == 0) }
            layout = try styled("indentalign=\"center\"", display: display)
            for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - 75) <= 0.001) }
            layout = try styled("indentalign=\"right\"", display: display)
            for row in layout.rows { #expect(abs((row.origin.x + row.width) - 150) <= 0.001) }
            #expect(abs(layout.width - 150) <= 0.001)
        }
        // `indentshift` moves every row from where its alignment puts it; a share is of the line's width.
        var layout = try styled("indentalign=\"left\" indentshift=\"1.5em\"")
        for row in layout.rows { #expect(abs(row.origin.x - (1.5 * em)) <= 0.001) }
        layout = try styled("indentshift=\"10%\"")
        for row in layout.rows { #expect(abs(row.origin.x - 15) <= 0.001) }
        layout = try styled("indentalign=\"right\" indentshift=\"-12px\"")
        for row in layout.rows { #expect(abs((row.origin.x + row.width) - 138) <= 0.001) }
        layout = try styled("indentalign=\"center\" indentshift=\"10px\"")
        for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - 85) <= 0.001) }
        for row in layout.rows { #expect(row.origin.x + row.width <= 150.001) }
        // The first and last rows have their own.
        layout = try styled("indentalign=\"left\" indentshift=\"2em\" indentshiftfirst=\"0\" indentalignlast=\"right\" indentshiftlast=\"0\"")
        #expect(layout.rows.count > 3)
        #expect(layout.rows[0].origin.x == 0)
        for row in layout.rows.dropFirst().dropLast() { #expect(abs(row.origin.x - (2 * em)) <= 0.001) }
        #expect(abs((layout.rows.last!.origin.x + layout.rows.last!.width) - 150) <= 0.001)
        layout = try styled("indentalignfirst=\"center\" indentshiftlast=\"3em\"")
        #expect(abs((layout.rows[0].origin.x + layout.rows[0].width / 2) - 75) <= 0.001)
        #expect(layout.rows[1].origin.x == em, "the rest are `auto`: the default indentation")
        #expect(abs(layout.rows.last!.origin.x - (3 * em)) <= 0.001)
        // With exactly two rows the second is the last (MathML 3, 3.2.5.2.3).
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"1em\" indentshiftlast=\"4em\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [0, 4 * em])
        // The first row's apply to a formula of one row, with or without a width.
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>")
        #expect(layout.rows[0].origin.x == 2 * em)
        #expect(abs(layout.width - (2 * em + layout.rows[0].width)) <= 0.001)
        layout = try broken("<mstyle indentalignfirst=\"right\">" + mi("alpha") + "</mstyle>", width: 200)
        #expect(abs((layout.rows[0].origin.x + layout.rows[0].width) - 200) <= 0.001)
        // The attributes are read at the operator the line breaks at, which may set its own.
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"3em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentalign=\"left\"") + mi("gamma"), display: true)
        #expect(layout.rows.map(\.origin.x) == [0, 3 * em, 0])
        // And on `math` itself.
        var root = try node(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta"))
        root.attributes["indentshift"] = "25px"
        root.attributes["indentshiftfirst"] = "5px"
        let rooted = try MathLayout(root, style: MathStyle(fontSize: em, color: black))
        #expect(rooted.rows.map(\.origin.x) == [5, 25])
        // With no line to align within, centered and right-aligned rows align within the widest row.
        let free = "<mstyle indentalign=\"ALIGN\">" + sum(Array(names.prefix(3))) + mo("=", "linebreak=\"newline\"") + mi("x")
            + mo("+", "linebreak=\"newline\"") + mi("yy") + "</mstyle>"
        layout = try broken(free.replacingOccurrences(of: "ALIGN", with: "center"))
        #expect(layout.rows.count == 3)
        #expect(layout.rows[0].origin.x == 0)
        #expect(abs(layout.width - layout.rows[0].width) <= 0.001)
        for row in layout.rows { #expect(abs((row.origin.x + row.width / 2) - (layout.width / 2)) <= 0.001) }
        layout = try broken(free.replacingOccurrences(of: "ALIGN", with: "right"))
        for row in layout.rows { #expect(abs((row.origin.x + row.width) - layout.width) <= 0.001) }
        // Values that do not parse change nothing.
        layout = try styled("indentalign=\"middle\" indentshift=\"wide\" lineleading=\"tall\" linebreak=\"maybe\"")
        let plain = try broken(body, width: 150, display: true)
        #expect(layout.rows.map(\.origin) == plain.rows.map(\.origin))
    }

    @Test("testIndentationIsReadAtTheOperatorALineBreaksAt") @MainActor func testIndentationIsReadAtTheOperatorALineBreaksAt() throws {
        // On an operator the attributes "control linebreaking and indentation of the following line"
        // (MathML 3, 3.1.7.1): the row after the break there, and no row after that.
        var layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshift=\"3em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 3 * em, 0])
        // They "apply if a linebreak occurs at that element" (3.2.5.2.3): where none does, they do nothing.
        layout = try broken(mi("alpha") + mo("=", "indentshift=\"3em\" indentshiftfirst=\"2em\"") + mi("beta")
            + mo("+", "linebreak=\"newline\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 0])
        // Whose `indentshiftfirst` places the first row the specification leaves open. Here it is the
        // operator the first row ends at,
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentshiftfirst=\"2em\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em, 0])
        // not one that a later row ends at,
        layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentshiftfirst=\"2em\"") + mi("gamma"))
        #expect(layout.rows.map(\.origin.x) == [0, 0, 0])
        // and failing that the row the formula starts in, which is all a formula of one row has.
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>" + mo("=") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em])
        layout = try broken("<mstyle indentshiftfirst=\"2em\">" + mi("alpha") + "</mstyle>" + mo("=", "linebreak=\"newline\"") + mi("beta"))
        #expect(layout.rows.map(\.origin.x) == [2 * em, 0])
    }

    @Test("testIndentTargetAlignsWithAnElementAbove") @MainActor func testIndentTargetAlignsWithAnElementAbove() throws {
        // MathML 3's own example (3.2.5.9): the second "=" under the first, the last "+" under the first.
        let lhs = "<mrow><mi>f</mi><mo>\u{2061}</mo><mo>(</mo><mi>x</mi><mo>)</mo></mrow>"
        let power = "<msup><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mn>4</mn></msup>"
        let first = "<msup><mi>x</mi><mn>4</mn></msup>"
        let body = "<mrow>\(lhs)<mo id='eq1-equals'>=</mo><mrow>\(power)"
            + "<mo linebreak='newline' linebreakstyle='before' indentalign='id' indenttarget='eq1-equals'>=</mo>"
            + "<mrow>\(first)<mo id='eq1-plus'>+</mo><mrow><mn>4</mn><mo>\u{2062}</mo><msup><mi>x</mi><mn>3</mn></msup></mrow>"
            + "<mo>+</mo><mrow><mn>6</mn><mo>\u{2062}</mo><msup><mi>x</mi><mn>2</mn></msup></mrow>"
            + "<mo linebreak='newline' linebreakstyle='before' indentalignlast='id' indenttarget='eq1-plus'>+</mo>"
            + "<mrow><mn>4</mn><mo>\u{2062}</mo><mi>x</mi></mrow><mo>+</mo><mn>1</mn></mrow></mrow></mrow>"
        let equals = try width(lhs) + thick
        for display in [false, true] {
            let layout = try broken(body, display: display)
            #expect(layout.rows.count == 3)
            #expect(layout.rows[0].origin.x == 0)
            #expect(abs(layout.rows[1].origin.x - equals) <= 0.01, "the row starts where the first \"=\" does")
            let plus = equals + (try width(mo("="))) + thick + (try width(first)) + medium
            #expect(abs(layout.rows[2].origin.x - plus) <= 0.01, "on the second row, the first \"+\" is that far in")
            #expect(abs(layout.width - max(layout.rows[1].origin.x + layout.rows[1].width, layout.rows[0].width)) <= 0.001)
        }
        // The target may be any element of the row above: an operand, a nested row.
        var layout = try broken(mi("alpha") + mo("=") + "<mrow id=\"rhs\">" + mi("beta") + mo("+") + mi("gamma") + "</mrow>"
            + mo("+", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"rhs\"") + mi("delta"), display: true)
        #expect(try abs(layout.rows[1].origin.x - (width(mi("alpha")) + 2 * thick + (try width(mo("="))))) <= 0.01)
        // `indentshift` is from there.
        layout = try broken(mi("alpha") + mo("=", "id=\"eq\"") + mi("beta")
            + mo("+", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"eq\" indentshift=\"1em\"") + mi("delta"))
        #expect(try abs(layout.rows[1].origin.x - (width(mi("alpha")) + thick + em)) <= 0.01)
        // It follows automatic breaks too, row after row, and the rows still fit.
        let long = "<mstyle indentalign=\"id\" indenttarget=\"rhs\">" + mi("y") + mo("=") + "<mrow id=\"rhs\">" + sum(names) + "</mrow></mstyle>"
        layout = try broken(long, width: 160, display: true)
        #expect(layout.rows.count > 3)
        let rhs = try width(mi("y")) + 2 * thick + (try width(mo("=")))
        for row in layout.rows.dropFirst() { #expect(abs(row.origin.x - rhs) <= 0.01) }
        for row in layout.rows { #expect(row.origin.x + row.width <= 160.001) }
        // An element that is not on a row above (unknown, on the same row, or later) makes it `auto`.
        for target in ["nowhere", "same", "later"] {
            layout = try broken(mi("alpha") + mo("=", "linebreak=\"newline\" indentalign=\"id\" indenttarget=\"\(target)\"")
                + "<mi id=\"same\">beta</mi>" + mo("+", "linebreak=\"newline\"") + "<mi id=\"later\">gamma</mi>", display: true)
            #expect(layout.rows[1].origin.x == em, Comment(rawValue: target))
        }
    }

    @Test("testIndentTargetPreservesNestedWrapperOrigins") @MainActor func testIndentTargetPreservesNestedWrapperOrigins() throws {
        // 3.2.5.2.3 references the element's left side, not its first child's left side.
        // A leading operator with explicit space distinguishes the two positions.
        for wrapper in ["mrow", "mstyle"] {
            let body = mi("alpha") + "<\(wrapper) id='group'><mrow>"
                + mo("=", "lspace='2em'") + mi("beta") + "</mrow></\(wrapper)>"
                + mo("=", "linebreak='newline' indentalign='id' indenttarget='group'") + mi("x")
            let result = try broken(body)
            #expect(result.rows.count == 2)
            #expect(try abs(result.rows[1].origin.x - width(mi("alpha"))) <= 0.01, Comment(rawValue: wrapper))
        }
    }

    @Test("testIndentTargetUsesWrapperFirstFragmentAfterDiscardingLeadingSpace") @MainActor func testIndentTargetUsesWrapperFirstFragmentAfterDiscardingLeadingSpace() throws {
        let body = mi("alpha") + "<mstyle><mrow id='group'>"
            + mo("=", "linebreak='newline' indentshift='3em' lspace='2em'") + mi("beta") + "</mrow></mstyle>"
            + mo("=", "linebreak='newline' indentalign='id' indenttarget='group'") + mi("x")
        let result = try broken(body, width: 400)
        #expect(result.rows.count == 3)
        #expect(abs(result.rows[1].origin.x - (3 * em)) <= 0.01)
        #expect(abs(result.rows[2].origin.x - result.rows[1].origin.x) <= 0.01)
    }

    @Test("testIndentTargetUsesFinallyAlignedNestedCoordinates") @MainActor func testIndentTargetUsesFinallyAlignedNestedCoordinates() throws {
        for alignment in ["center", "right"] {
            for limit in [CGFloat.infinity, 400] {
                // Leave room after a right-aligned target; a renderer may drop indentation
                // when the continuation cannot fit there (3.2.5.2.3).
                let aboveTail = limit.isFinite ? "alphabetagamma" : "y"
                let belowTail = limit.isFinite ? "x" : "alphabetagamma"
                let body = "<mstyle indentalignfirst='\(alignment)' indentshiftfirst='1em'><mrow>"
                    + mi("x") + "<mstyle><mrow>" + red("=", "id='nested'") + mi(aboveTail)
                    + "</mrow></mstyle>"
                    + blue("=", "linebreak='newline' indentalign='left' indentalignlast='id' indenttarget='nested' indentshiftlast='1em'")
                    + mi(belowTail) + "</mrow></mstyle>"
                let result = try broken(body, width: limit)
                #expect(result.rows.count == 2)
                let above = try #require(ink(result.rows[0], .red))
                let below = try #require(ink(result.rows[1], .blue))
                #expect(abs((result.rows[1].origin.x + below.minX) - (result.rows[0].origin.x + above.minX + em)) <= 0.6, "\(alignment), \(limit)")
                if alignment == "right", !limit.isFinite {
                    // A longer ID continuation extends the chosen frame. Recentring against
                    // its new right edge would move the anchor again without a finite solution.
                    #expect(result.width > result.rows[0].origin.x + result.rows[0].width)
                }
            }
        }
    }

    @Test("testIndentTargetInsideOpaqueStyleAndPhantomRows") @MainActor func testIndentTargetInsideOpaqueStyleAndPhantomRows() throws {
        for wrapper in ["mstyle mathbackground='white'", "mphantom"] {
            let closing = wrapper.hasPrefix("mstyle") ? "mstyle" : "mphantom"
            let body = mi("alpha") + "<\(wrapper)><mrow>" + mi("beta") + mo("=", "id='hidden'")
                + mi("gamma") + "</mrow></\(closing)>"
                + mo("=", "linebreak='newline' indentalign='id' indenttarget='hidden'") + mi("x")
            let result = try broken(body)
            #expect(result.rows.count == 2)
            #expect(try abs(result.rows[1].origin.x - (width(mi("alpha")) + (try width(mi("beta"))) + thick)) <= 0.01, Comment(rawValue: wrapper))
        }
    }

    @Test("testNestedIndentTargetFollowsResizedFenceCoordinates") @MainActor func testNestedIndentTargetFollowsResizedFenceCoordinates() throws {
        let tall = "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>"
        let body = mo("(") + mi("x") + mo(")") + "<mstyle><mrow>"
            + red("=", "id='after-fence'") + mi("y") + "</mrow></mstyle>"
            + blue("=", "linebreak='newline' indentalign='id' indenttarget='after-fence'") + tall
        let result = try broken(body, width: 400)
        #expect(result.rows.count == 2)
        let above = try #require(ink(result.rows[0], .red))
        let below = try #require(ink(result.rows[1], .blue))
        #expect(abs((result.rows[0].origin.x + above.minX) - (result.rows[1].origin.x + below.minX)) <= 0.6)
    }

    @Test("testOpaqueIndentTargetsPreserveNegativeChildOffsets") @MainActor func testOpaqueIndentTargetsPreserveNegativeChildOffsets() throws {
        let opening = mi("alpha") + mo("=", "linebreak='newline' linebreakstyle='after' indentshift='3em'")
        let target = "<mrow><mspace width='-1em'/>" + red("=", "id='negative'") + mi("x") + "</mrow>"
        let continuation = blue("=", "linebreak='newline' indentalign='id' indenttarget='negative'") + mi("y")
        let visible = try broken(opening + "<mstyle mathbackground='white'>" + target + "</mstyle>" + continuation,
                                 width: 400)
        #expect(visible.rows.count == 3)
        let above = try #require(ink(visible.rows[1], .red))
        let below = try #require(ink(visible.rows[2], .blue))
        #expect(abs((visible.rows[1].origin.x + above.minX) - (visible.rows[2].origin.x + below.minX)) <= 0.6)
        let hidden = try broken(opening + "<mphantom>" + target + "</mphantom>" + continuation, width: 400)
        #expect(hidden.rows.count == 3)
        let transparent = try broken(opening + target + continuation, width: 400)
        #expect(abs(hidden.rows[2].origin.x - transparent.rows[2].origin.x) <= 0.01)
    }

    @Test("testUnavailableAndAmbiguousIndentTargetsRevertToAuto") @MainActor func testUnavailableAndAmbiguousIndentTargetsRevertToAuto() throws {
        let continuation = mo("=", "linebreak='newline' indentalign='id' indenttarget='target'") + mi("x")
        for body in [
            mi("alpha") + mo("=", "id='target'") + mi("beta") + continuation + "<mi id='target'>z</mi>",
            mi("alpha") + "<mfrac><mi id='target'>x</mi><mi>y</mi></mfrac>" + continuation,
            mi("alpha") + continuation + "<mi id='target'>z</mi>",
            mi("alpha") + continuation,
        ] {
            let result = try broken(body, display: true)
            #expect(result.rows.count == 2)
            #expect(abs(result.rows[1].origin.x - em) <= 0.01)
        }
    }

    @Test("testIndentTargetCanReachMoreThanSearchWindowRowsAbove") @MainActor func testIndentTargetCanReachMoreThanSearchWindowRowsAbove() throws {
        let first = mi("alpha") + "<mrow><mstyle>" + mo("=", "id='early'") + mi("beta") + "</mstyle></mrow>"
        let middle = (0..<100).map { index in
            mo("+", "linebreak='newline'") + "<mi id='unrelated\(index)'>x</mi>"
        }.joined()
        let last = mo("=", "linebreak='newline' indentalignlast='id' indenttarget='early'") + mi("x")
        let result = try broken(first + middle + last, width: 400)
        #expect(result.rows.count == 102)
        #expect(try abs(#require(result.rows.last).origin.x - (width(mi("alpha")) + thick)) <= 0.01)
    }

    @Test("testAutomaticIndentTargetsInsideNestedStyles") @MainActor func testAutomaticIndentTargetsInsideNestedStyles() throws {
        let prefix = mi("y") + "<mstyle><mrow>" + mo("=", "id='relation'") + mi("z") + "</mrow></mstyle>"
        let body = "<mstyle indentalign='id' indenttarget='relation'>" + prefix + mo("+") + sum(names) + "</mstyle>"
        let result = try broken(body, width: 160)
        #expect(result.rows.count > 3)
        for row in result.rows.dropFirst() {
            #expect(try abs(row.origin.x - (width(mi("y")) + thick)) <= 0.01)
            #expect(row.origin.x + row.width <= 160.001)
        }
    }
}
