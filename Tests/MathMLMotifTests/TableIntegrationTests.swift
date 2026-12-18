import CoreGraphics
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TableIntegrationTests: MathTestCase {
    private func space(_ width: Int, _ height: Int, _ depth: Int, _ color: String) -> String {
        "<mspace width='\(width)px' height='\(height)px' depth='\(depth)px' mathbackground='\(color)'/>"
    }

    private func rectangles(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .rect(let rect, _): return [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let child, let point): return rectangles(child, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: return []
            }
        }
    }

    @Test("testSpanningCellsUseTheirFullRectangleForVerticalAlignment") @MainActor func testSpanningCellsUseTheirFullRectangleForVerticalAlignment() throws {
        for alignment in ["top", "bottom", "center"] {
            let body = "<mstyle rowalign='\(alignment)'><mtable rowspacing='0px' columnspacing='0px'>"
                + "<mtr><mtd rowspan='2'>\(space(10, 30, 10, "red"))</mtd><mtd>\(space(10, 25, 5, "lime"))</mtd></mtr>"
                + "<mtr><mtd>\(space(10, 15, 5, "blue"))</mtd></mtr></mtable></mstyle>"
            let box = try innerBox(body)
            let rects = rectangles(box)
            #expect(rects.count == 3)
            #expect(abs(box.height - 50) <= 0.001)
            switch alignment {
            case "top": #expect(abs(rects[0].maxY - box.ascent) <= 0.001)
            case "bottom": #expect(abs(rects[0].minY - (-box.descent)) <= 0.001)
            default: #expect(abs(rects[0].midY - ((box.ascent - box.descent) / 2)) <= 0.001)
            }
        }
    }

    @Test("testSpanningAxisCellsRetainTheirOwnFontAxis") @MainActor func testSpanningAxisCellsRetainTheirOwnFontAxis() throws {
        let body = "<mtable rowalign='axis' rowspacing='0px'><mtr><mtd rowspan='2' mathsize='40px'>"
            + space(10, 30, 10, "red") + "</mtd><mtd>" + space(10, 10, 5, "lime")
            + "</mtd></mtr><mtr><mtd>" + space(10, 10, 5, "blue") + "</mtd></mtr></mtable>"
        let box = try innerBox(body, size: 20)
        let rects = rectangles(box)
        let firstBaseline = rects[0].minY + 10, secondBaseline = rects[1].minY + 5
        #expect(abs((firstBaseline + constant(\.axisHeight, size: 40)) - (secondBaseline + constant(\.axisHeight, size: 20))) <= 0.001)
        for rect in rects {
            #expect(rect.maxY <= box.ascent + 0.001)
            #expect(rect.minY >= -box.descent - 0.001)
        }
    }

    @Test("testGroupsAndInheritedListsAddressOccupiedGridColumns") @MainActor func testGroupsAndInheritedListsAddressOccupiedGridColumns() throws {
        let body = "<mstyle rowalign='top' groupalign='{left} {right}'><mtable columnspacing='0px' rowspacing='0px'>"
            + "<mtr><mtd rowspan='2'>" + space(10, 30, 10, "red") + "</mtd><mtd><maligngroup/>"
            + space(10, 8, 2, "lime") + "</mtd></mtr><mtr><mtd><maligngroup/>"
            + space(30, 8, 2, "blue") + "</mtd></mtr></mtable></mstyle>"
        let rects = rectangles(try innerBox(body))
        #expect(rects.count == 3)
        #expect(abs(rects[1].maxX - rects[2].maxX) <= 0.001)
        #expect(abs(rects[1].maxY - rects[0].maxY) <= 0.001)
        #expect(rects[1].minX > rects[2].minX)
    }

    @Test("testNestedTableWrappingInsideSpansKeepsFramesLabelsAndGroupWidths") @MainActor func testNestedTableWrappingInsideSpansKeepsFramesLabelsAndGroupWidths() throws {
        let text = "<mtext>alpha beta gamma delta epsilon zeta eta theta</mtext>"
        let inner = "<mtable frame='solid'><mtr><mtd><maligngroup/><mn>1.5</mn></mtd><mtd>\(text)</mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mn>12.75</mn></mtd><mtd>\(text)</mtd></mtr></mtable>"
        let body = "<mstyle rowalign='top' groupalign='{decimalpoint}'><mtable frame='dashed' side='left' rowlines='solid'>"
            + "<mlabeledtr><mtd rowspan='2' rowalign='center'><mi>L</mi></mtd><mtd columnspan='2'>\(inner)</mtd><mtd>\(text)</mtd></mlabeledtr>"
            + "<mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd><mtd>\(text)</mtd></mtr></mtable></mstyle>"
        let natural = try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black))
        let tiny = try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black), maximumWidth: 0)
        #expect(tiny.width < natural.width * 0.8)
        for width in [(natural.width + tiny.width) / 2, tiny.widestUnbreakableWidth] {
            let fitted = try MathLayout(node(body), style: MathStyle(fontSize: 20, color: black), maximumWidth: width)
            #expect(fitted.width <= width + 0.001)
            #expect(height(fitted) > height(natural))
            let bounds = try #require(ink(fitted))
            #expect(bounds.minX >= -0.5)
            #expect(bounds.maxX <= fitted.width + 0.5)
            #expect(bounds.minY >= -fitted.descent - 0.5)
            #expect(bounds.maxY <= fitted.ascent + 0.5)
        }
    }
}
