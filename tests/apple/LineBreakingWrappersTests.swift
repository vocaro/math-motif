import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension LineBreakingTests {
    @Test("testDefaultPaddingMatchesAnInferredRowAcrossBreaks") @MainActor func testDefaultPaddingMatchesAnInferredRowAcrossBreaks() throws {
        let contents = sum(Array(names.prefix(4)))
        for limit in [CGFloat.infinity, 0, 110, 200] {
            let before = mi("f") + mo("=")
            let after = mo("+") + mi("j")
            let expected = try broken(before + "<mrow>\(contents)</mrow>" + after, width: limit)
            let padded = try broken(before + "<mpadded>\(contents)</mpadded>" + after, width: limit)
            assertWidths(padded, expected.rows.map(\.width))
            #expect(padded.rows.map(\.origin) == expected.rows.map(\.origin))
            #expect(ink(padded) == ink(expected))
        }
        let forced = mi("f") + mo("+", "linebreak=\"newline\"") + mi("j")
        let expected = try broken("<mrow>\(forced)</mrow>")
        assertWidths(try broken("<mpadded>\(forced)</mpadded>"), expected.rows.map(\.width))
    }

    @Test("testPhantomKeepsVisibleGeometryWithoutDrawingAnyFragments") @MainActor func testPhantomKeepsVisibleGeometryWithoutDrawingAnyFragments() throws {
        // Include overhangs, a background, duplicates and visible substitutions at forced breaks.
        let cases = [
            sum(["j", "f", "alpha", "beta"]),
            mi("f") + red("+", "linebreak=\"newline\" linebreakstyle=\"duplicate\"") + mi("j"),
            mi("f") + mo("\u{2062}", "linebreak=\"newline\" linebreakmultchar=\"×\"") + mi("j"),
            "<mpadded><mrow mathbackground=\"blue\">" + sum(["a", "b", "c"]) + "</mrow></mpadded>",
            "<mfenced>" + sum(["a", "b", "c", "d"]) + "</mfenced>",
            "<merror>" + sum(["a", "b", "c"]) + "</merror>",
        ]
        for contents in cases {
            for limit in [CGFloat.infinity, 0, 70] {
                let expected = try broken("<mrow>\(contents)</mrow>", width: limit)
                let hidden = try broken("<mphantom>\(contents)</mphantom>", width: limit)
                assertWidths(hidden, expected.rows.map(\.width), contents)
                #expect(hidden.rows.map(\.origin) == expected.rows.map(\.origin), Comment(rawValue: contents))
                #expect(hidden.rows.map(\.ascent) == expected.rows.map(\.ascent), Comment(rawValue: contents))
                #expect(hidden.rows.map(\.descent) == expected.rows.map(\.descent), Comment(rawValue: contents))
                #expect(abs(hidden.widestUnbreakableWidth - expected.widestUnbreakableWidth) <= 0.01)
                for row in hidden.rows { #expect(ink(row) == nil, Comment(rawValue: contents)) }
            }
        }
    }

    @Test("testPhantomTextRetainsOperandSpacing") @MainActor func testPhantomTextRetainsOperandSpacing() throws {
        let text = "<mtext>left right</mtext>"
        for limit in [CGFloat.infinity, 0, 50] {
            let expected = try broken(mi("a") + mo("+") + "<mrow>\(text)</mrow>", width: limit)
            let hidden = try broken(mi("a") + mo("+") + "<mphantom>\(text)</mphantom>", width: limit)
            assertWidths(hidden, expected.rows.map(\.width))
            #expect(hidden.rows.map(\.origin) == expected.rows.map(\.origin))
        }
    }

    @Test("testPhantomDoesNotHideItsVisibleNeighbors") @MainActor func testPhantomDoesNotHideItsVisibleNeighbors() throws {
        let contents = mi("a") + red("+", "linebreak=\"newline\"") + mi("b")
        let hidden = try broken(blue("=") + "<mpadded><mphantom>\(contents)</mphantom></mpadded>" + blue("+"))
        #expect(hidden.rows.count == 2)
        #expect(rows(hidden, drawing: .red) == [])
        #expect(rows(hidden, drawing: .blue) == [0, 1])
        let decorated = try broken(mi("a") + "<mphantom mathbackground=\"blue\"><mo mathcolor=\"red\">+</mo></mphantom>" + mi("b"))
        #expect(try abs(decorated.width - width(mi("a") + mo("+") + mi("b"))) <= 0.01)
        #expect(ink(decorated.rows[0], .blue) != nil)
        #expect(ink(decorated.rows[0], .red) == nil)
    }

    @Test("testNaturalErrorAndBackgroundGeometry") @MainActor func testNaturalErrorAndBackgroundGeometry() throws {
        let contents = sum(["a", "b", "c"])
        let plain = try broken("<mrow>\(contents)</mrow>")
        let background = try broken("<mrow mathbackground=\"blue\">\(contents)</mrow>")
        #expect(abs(background.width - plain.width) <= 0.01)
        #expect(abs(background.ascent - plain.ascent) <= 0.01)
        #expect(abs(background.descent - plain.descent) <= 0.01)
        let error = try broken("<merror>\(contents)</merror>")
        // The room beside the content, and the frame's line, which is as thick as STIX Two Math's overbar rule.
        let pad = em * (0.15 + 0.068)
        #expect(abs(error.width - (plain.width + 2 * pad)) <= 0.01)
        #expect(abs(error.ascent - (plain.ascent + pad)) <= 0.01)
        #expect(abs(error.descent - (plain.descent + pad)) <= 0.01)
        #expect(ink(error.rows[0], .red) != nil)
        #expect(ink(background.rows[0], .blue) != nil)
    }

    @Test("testErrorAndBackgroundFragmentOntoHostRows") @MainActor func testErrorAndBackgroundFragmentOntoHostRows() throws {
        let forcedContents = mi("f") + mo("+", "linebreak=\"newline\"") + mi("j")
        for wrapper in ["merror", "mrow mathbackground=\"blue\""] {
            let closing = wrapper == "merror" ? "merror" : "mrow"
            let forced = try broken("<\(wrapper)>\(forcedContents)</\(closing)>")
            #expect(forced.rows.count == 2)
            for row in forced.rows {
                #expect(ink(row, wrapper == "merror" ? .red : .blue) != nil)
                let bounds = try #require(ink(row))
                #expect(bounds.minX >= -0.5)
                #expect(bounds.maxX <= row.width + 0.5)
                #expect(bounds.minY >= -row.descent - 0.5)
                #expect(bounds.maxY <= row.ascent + 0.5)
            }
            // Neighbors remain on the same two host rows, outside the wrapper's drawing.
            let hosted = try broken(mi("before") + "<\(wrapper)>\(forcedContents)</\(closing)>" + mi("after"))
            #expect(hosted.rows.count == 2)
            #expect(hosted.rows[0].width > forced.rows[0].width)
            #expect(hosted.rows[1].width > forced.rows[1].width)
            if wrapper != "merror" {
                let left = try #require(ink(hosted.rows[0], .blue))
                let right = try #require(ink(hosted.rows[1], .blue))
                #expect(left.minX > 10)
                #expect(right.maxX < hosted.rows[1].width - 10)
            }
        }
        let nested = try broken("<mrow mathbackground=\"blue\"><merror><mpadded>\(forcedContents)</mpadded></merror></mrow>")
        #expect(nested.rows.count == 2)
        for row in nested.rows {
            #expect(ink(row, .red) != nil)
            #expect(ink(row, .blue) != nil)
        }
    }

    @Test("testNestedWrapperRetriesStayWithinBudgetAndReproduceReportedWidth") @MainActor func testNestedWrapperRetriesStayWithinBudgetAndReproduceReportedWidth() throws {
        let contents = sum(Array(names.prefix(4)))
        let body = "<mrow mathbackground=\"blue\"><merror><mpadded><mphantom>\(contents)</mphantom></mpadded></merror></mrow>"
        let root = try node(body)
        let style = MathStyle(fontSize: em, color: black)
        let narrow = try MathLayout(root, style: style, maximumWidth: 40)
        let exact = try MathLayout(root, style: style, maximumWidth: narrow.widestUnbreakableWidth)
        for row in exact.rows {
            #expect(row.origin.x + row.width <= narrow.widestUnbreakableWidth + 0.001)
        }
    }

    @Test("testWrapperBudgetsStillRejectExcessiveGeometry") @MainActor func testWrapperBudgetsStillRejectExcessiveGeometry() throws {
        let forced = mo("+", "linebreak=\"newline\"")
        // Absolute lengths are capped at 1000em: three gaps exceed the 50,000-point limit.
        let content = "<mstyle lineleading=\"50000pt\">" + ["a", "b", "c", "d"].map(mi).joined(separator: forced) + "</mstyle>"
        for wrapper in ["mpadded", "mphantom", "merror", "mrow mathbackground=\"blue\""] {
            let closing = wrapper.hasPrefix("mrow") ? "mrow" : wrapper
            #expect(throws: MathLayoutError.limitExceeded(.extent)) { try broken("<\(wrapper)>\(content)</\(closing)>") }
        }
        var deep = "<mi>a</mi>"
        for _ in 0..<MathLimits.depth { deep = "<mphantom><mpadded>\(deep)</mpadded></mphantom>" }
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try broken(deep, width: 40) }
    }

    @Test("testExplicitPaddingResolvesMetricsOnEachFragment") @MainActor func testExplicitPaddingResolvesMetricsOnEachFragment() throws {
        let contents = mi("a") + mo("+", "linebreak=\"newline\"") + mi("b")
        for attribute in ["width=\"+1em\"", "lspace=\"1em\"", "height=\"200%\"", "voffset=\"-0.5em\""] {
            let padded = try broken("<mpadded \(attribute)>\(contents)</mpadded>")
            #expect(padded.rows.count == 2, Comment(rawValue: attribute))
            let expectedFirst = try broken("<mpadded \(attribute)>" + mi("a") + "</mpadded>")
            let expectedSecond = try broken("<mpadded \(attribute)>" + mo("+", "form=\"infix\"") + mi("b") + "</mpadded>")
            #expect(abs(padded.rows[0].width - expectedFirst.width) <= 0.01, Comment(rawValue: attribute))
            #expect(abs(padded.rows[0].ascent - expectedFirst.ascent) <= 0.01, Comment(rawValue: attribute))
            #expect(abs(padded.rows[0].descent - expectedFirst.descent) <= 0.01, Comment(rawValue: attribute))
            #expect(padded.rows[1].width > 0)
            #expect(expectedSecond.width > 0)
        }
    }

    @Test("testPaddedTextFragmentPseudoUnitsAndOffsets") @MainActor func testPaddedTextFragmentPseudoUnitsAndOffsets() throws {
        for direction in ["ltr", "rtl"] {
            let attributes = "width=\"+1em\" lspace=\"50%\" height=\"200%\" voffset=\"0.25em\""
            let body = "<mpadded \(attributes)><mtext>alpha beta</mtext></mpadded>"
            var root = try node(body)
            root.attributes["dir"] = direction
            let result = try MathLayout(root, style: MathStyle(fontSize: em, color: black), maximumWidth: 90)
            #expect(result.rows.count == 2, Comment(rawValue: direction))
            for (index, word) in ["alpha", "beta"].enumerated() {
                let expected = try broken("<mstyle dir=\"\(direction)\"><mpadded \(attributes)><mtext>\(word)</mtext></mpadded></mstyle>")
                #expect(abs(result.rows[index].width - expected.width) <= 0.01, Comment(rawValue: direction))
                #expect(abs(result.rows[index].ascent - expected.ascent) <= 0.01, Comment(rawValue: direction))
                #expect(abs(result.rows[index].descent - expected.descent) <= 0.01, Comment(rawValue: direction))
            }
        }
    }

    @Test("testTextBackgroundFragmentsPreserveSoftWrapWords") @MainActor func testTextBackgroundFragmentsPreserveSoftWrapWords() throws {
        let plain = try broken("<mtext>alpha beta gamma</mtext>", width: 80)
        let decorated = try broken("<mtext mathbackground=\"blue\">alpha beta gamma</mtext>", width: 80)
        assertWidths(decorated, plain.rows.map(\.width))
        for row in decorated.rows { #expect(ink(row, .blue) != nil) }
    }

    @Test("testUnderOverAnnotationsFollowEachBaseFragment") @MainActor func testUnderOverAnnotationsFollowEachBaseFragment() throws {
        let contents = mi("a") + mo("+", "linebreak=\"newline\"") + mi("b")
        for body in [
            "<munder><mrow>\(contents)</mrow><mo mathcolor=\"red\">⏟</mo></munder>",
            "<mover><mrow>\(contents)</mrow><mo mathcolor=\"red\">¯</mo></mover>",
            "<munderover><mrow>\(contents)</mrow><mi mathcolor=\"red\">lower</mi><mi mathcolor=\"blue\">upper</mi></munderover>",
        ] {
            let result = try broken(body)
            #expect(result.rows.count == 2)
            for row in result.rows { #expect(ink(row, .red) != nil) }
            if body.hasPrefix("<munderover>") {
                for row in result.rows { #expect(ink(row, .blue) != nil) }
            }
        }
    }
}
