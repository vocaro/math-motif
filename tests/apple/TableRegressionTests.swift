import CoreGraphics
import Foundation
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableRegressionTests {
    @Test("testFramesAreOmittedWhenEitherDimensionCannotHoldTheirRule") @MainActor func testFramesAreOmittedWhenEitherDimensionCannotHoldTheirRule() throws {
        let stroke = constant(\.fractionRuleThickness)
        for frame in ["solid", "dashed"] {
            for (width, height) in [(CGFloat(0), CGFloat(0)), (stroke / 2, stroke / 2),
                                    (stroke / 2, stroke * 2), (stroke * 2, stroke / 2)] {
                for content in ["", "<mtr><mtd><mspace width=\"\(width)px\" height=\"\(height)px\"/></mtd></mtr>"] {
                    let body = "<mtable frame=\"\(frame)\" framespacing=\"0 0\">\(content)</mtable>"
                    let box = try innerBox(body)
                    #expect(box.inkBounds == nil, Comment(rawValue: body))
                    #expect(Rendering(try typeset(body)).bounds() == nil, Comment(rawValue: body))
                    #expect(abs(box.width - (content.isEmpty ? 0 : width)) <= 0.001, Comment(rawValue: body))
                    #expect(abs(box.height - (content.isEmpty ? 0 : height)) <= 0.001, Comment(rawValue: body))
                }
            }
        }
    }

    @Test("testSmallFramesWithRoomKeepTheirStrokesInsideTheBox") @MainActor func testSmallFramesWithRoomKeepTheirStrokesInsideTheBox() throws {
        let stroke = constant(\.fractionRuleThickness), size = stroke * 2
        for frame in ["solid", "dashed"] {
            let body = "<mtable frame=\"\(frame)\" framespacing=\"0 0\"><mtr><mtd><mspace width=\"\(size)px\" height=\"\(size)px\"/></mtd></mtr></mtable>"
            let box = try innerBox(body)
            let ink = try #require(box.inkBounds, Comment(rawValue: body))
            #expect(abs(ink.minX - 0) <= 0.001, Comment(rawValue: body))
            #expect(abs(ink.maxX - box.width) <= 0.001, Comment(rawValue: body))
            #expect(abs(ink.minY - (-box.descent)) <= 0.001, Comment(rawValue: body))
            #expect(abs(ink.maxY - box.ascent) <= 0.001, Comment(rawValue: body))
            let rendering = Rendering(try typeset(body), scale: 16)
            #expect(rendering.bounds() != nil, Comment(rawValue: body))
            assertBoxCoversInk(rendering.layout, body, tolerance: 0.1, rendering: rendering)
        }
    }

    @Test("testBareRowsInheritRelativeStyleOnceLikeRowsInTables") @MainActor func testBareRowsInheritRelativeStyleOnceLikeRowsInTables() throws {
        for name in ["mtr", "mlabeledtr"] {
            for attributes in ["scriptlevel=\"+1\"", "scriptlevel=\"-1\"", "mathsize=\"150%\"",
                               "mathsize=\"0.5em\"", "mathsize=\"big\"", "fontsize=\"150%\"",
                               "scriptlevel=\"+1\" mathsize=\"150%\"", "scriptlevel=\"1\"", "mathsize=\"30px\""] {
                let label = name == "mlabeledtr" ? "<mtd><mspace width=\"2em\" height=\"1em\" mathbackground=\"red\"/></mtd>" : ""
                let row = "<\(name) \(attributes)>\(label)<mtd><mspace width=\"1em\" height=\"1em\" depth=\"0.5em\" mathbackground=\"blue\"/></mtd></\(name)>"
                for outer in ["", "scriptlevel=\"2\" scriptminsize=\"1px\"", "mathsize=\"30px\""] {
                    for display in [false, true] {
                        let bare = try innerBox("<mstyle \(outer)>\(row)</mstyle>", display: display)
                        let table = try innerBox("<mstyle \(outer)><mtable>\(row)</mtable></mstyle>", display: display)
                        let message = "\(name): \(attributes), outer \(outer), display \(display)"
                        #expect(abs(bare.width - table.width) <= 0.001, Comment(rawValue: message))
                        #expect(abs(bare.ascent - table.ascent) <= 0.001, Comment(rawValue: message))
                        #expect(abs(bare.descent - table.descent) <= 0.001, Comment(rawValue: message))
                        #expect(bare.inkBounds == table.inkBounds, Comment(rawValue: message))
                    }
                }
            }
        }
        // The em in a bare row increases or shrinks exactly once.
        #expect(try abs(innerBox("<mtr scriptlevel=\"+1\"><mtd><mspace width=\"1em\"/></mtd></mtr>").width - innerBox("<mstyle scriptlevel=\"+1\"><mspace width=\"1em\"/></mstyle>").width) <= 0.001)
        #expect(try abs(innerBox("<mtr mathsize=\"150%\"><mtd><mspace width=\"1em\"/></mtd></mtr>").width - (1.5 * em)) <= 0.001)
    }
}
