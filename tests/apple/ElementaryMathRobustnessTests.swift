import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    @Test("testInnerElementsOutsideAStackLayOut") @MainActor func testInnerElementsOutsideAStackLayOut() throws {
        let row = "<msrow><mn>12</mn><mo>+</mo></msrow>"
        equal(try stackBox(row).width, try stackBox("<mstack>\(row)</mstack>").width)
        #expect(try drawing(row).glyphs.map(\.name) == ["one", "two", "plus"])
        let orphans = [
            row, "<msgroup shift='1'><mn>12</mn><mn>34</mn></msgroup>", "<mscarries><mn>1</mn><none/></mscarries>",
            "<mscarry crossout='updiagonalstrike' location='w'><mn>1</mn></mscarry>", "<msline length='2'/>", "<msline/>",
            "<msrow/>", "<msgroup/>", "<mscarries/>", "<mscarry/>", "<mstack/>", "<msrow mathbackground='yellow'><mn>1</mn></msrow>",
        ]
        for body in orphans {
            let box = try stackBox(body)
            #expect(box.width.isFinite && box.ascent.isFinite && box.descent.isFinite && box.width >= 0, Comment(rawValue: body))
            #expect(throws: Never.self, Comment(rawValue: body)) { try layout("<mi>x</mi><mo>=</mo>\(body)<mo>+</mo><mfrac><mn>1</mn>\(body)</mfrac>") }
        }
        equal(try drawing("<mscarry><mn>1</mn></mscarry>").glyph("one").size, 0.6 * em)
        equal(try stackBox("<msline length='2'/>").width, 2 * (try drawing("<mn>0</mn>").glyphs[0].advance) + 0.1 * em)
        #expect(try drawing("<msrow mathbackground='yellow'><mn>1</mn></msrow>").rules.count == 1, "painted once")
        equal(try drawing("<msrow mathsize='2em' mathcolor='red'><mn>1</mn></msrow>").glyph("one").size, 2 * em, "sized once")
        // Elements in the wrong place inside a stack, and stacks inside stacks.
        let misplaced = [
            "<mstack><mscarry><mn>1</mn></mscarry><mn>23</mn></mstack>",
            "<mstack><msrow><msline/><mn>1</mn><msrow><mn>2</mn></msrow></msrow></mstack>",
            "<mstack><msrow><mstack><mn>12</mn><mn>34</mn></mstack><mn>5</mn></msrow>"
                + "<mlongdiv><mn>3</mn><mn>4</mn><mn>12</mn></mlongdiv></mstack>",
            "<mstack><mscarries><mscarries><mn>1</mn></mscarries><msline/><mscarry><mscarry><mn>2</mn></mscarry></mscarry>"
                + "</mscarries><mn>345</mn></mstack>",
            "<mstack><mn></mn><mn> </mn><none/><msrow><none/></msrow><mtext>total</mtext><mfrac><mn>1</mn><mn>2</mn></mfrac></mstack>",
            "<mlongdiv><msline/><mscarries><mn>1</mn></mscarries><mscarries><mn>1</mn></mscarries><msline/></mlongdiv>",
            "<mstack><mscarries><mn>1</mn></mscarries><msline/><mn>2</mn></mstack>",
        ]
        for body in misplaced { try assertCoversInk(body) }
        // Attributes that say nothing sensible are ignored.
        let odd = "<mstack stackalign='up' charalign='down' charspacing='wide' align='sideways 1.5'>"
            + "<mscarries location='north' crossout='scribble' position='left' scriptsizemultiplier='nan'><mn>1</mn></mscarries>"
            + "<msrow position='1.5'><mn>23</mn></msrow>"
            + "<msline length='-4' position='x' leftoverhang='far' mslinethickness='heavy'/>"
            + "<msgroup position='' shift='1e3'><mn>4</mn><mn>5</mn></msgroup></mstack>"
        let plain = "<mstack><mscarries><mn>1</mn></mscarries><mn>23</mn><msline/><mn>4</mn><mn>5</mn></mstack>"
        #expect(signature(try drawing(odd)) == signature(try drawing(plain)))
    }

    @Test("testHostileStacksAreBounded") @MainActor func testHostileStacksAreBounded() throws {
        func assertLimit(_ body: String, _ limit: MathLimit = .nodes, size: CGFloat = 20, sourceLocation: SourceLocation = #_sourceLocation) {
            #expect(throws: MathLayoutError.limitExceeded(limit), Comment(rawValue: String(body.prefix(80))), sourceLocation: sourceLocation) { try layout(body, size: size) }
        }
        // Columns that cost nothing to ask for: a position, a shift or a length may not make the grid huge.
        for huge in ["999999999", "-999999999", "9223372036854775807", "-9223372036854775808", "30000"] {
            assertLimit("<mstack><mn>1</mn><msrow position='\(huge)'><mn>2</mn></msrow></mstack>")
            assertLimit("<mstack><msgroup shift='\(huge)'><mn>1</mn><mn>2</mn><mn>3</mn></msgroup></mstack>")
            assertLimit("<mstack><mn>1</mn><mscarries position='\(huge)'><mn>2</mn></mscarries><mn>3</mn></mstack>")
            assertLimit("<mstack><mn>1</mn><msline length='2' position='\(huge)'/></mstack>")
            assertLimit("<mstack><mn>1</mn><msgroup position='\(huge)'><msgroup position='\(huge)'><mn>2</mn></msgroup></msgroup></mstack>")
            assertLimit("<mlongdiv><mn>1</mn><mn>2</mn><mn>3</mn><msrow position='\(huge)'><mn>4</mn></msrow></mlongdiv>")
        }
        assertLimit("<mstack><mn>1</mn><msline length='999999999'/></mstack>")
        assertLimit("<mstack><msline length='9223372036854775807'/></mstack>")
        // Too large to be a number at all, it is no position.
        equal(try stackBox("<mstack><mn>1</mn><msrow position='99999999999999999999'><mn>2</mn></msrow></mstack>").width,
              try stackBox("<mstack><mn>1</mn><mn>2</mn></mstack>").width)
        // Where every row moves alike nothing is far from anything, and the stack is as small as ever.
        let rows = "<mn>12</mn><msrow position='1'><mn>34</mn></msrow>"
        equal(try stackBox("<mstack><msgroup position='999999999'>\(rows)</msgroup></mstack>").width,
              try stackBox("<mstack>\(rows)</mstack>").width)
        #expect(try stackBox("<mstack><mn>1</mn><msrow position='1000'><mn>2</mn></msrow></mstack>").width < MathLimits.extent)
        // Lengths are clamped like any other, and too wide a result is refused.
        assertLimit("<mstack charspacing='999em'><mn>1234567890</mn></mstack>", .extent, size: 100)
        assertLimit("<mstack><mn>1</mn><msline leftoverhang='999em' rightoverhang='999em'/></mstack>", .extent, size: 100)
        #expect(try stackBox("<mstack><mn>1</mn><msline mslinethickness='999em'/></mstack>").height <= 3 * em)
        // Depth: groups, styles, carries and stacks nest no deeper than anything else.
        func nested(_ open: String, _ close: String, _ count: Int = 100) -> String {
            String(repeating: open, count: count) + "<mn>1</mn>" + String(repeating: close, count: count)
        }
        assertLimit("<mstack>\(nested("<msgroup>", "</msgroup>"))</mstack>", .depth)
        assertLimit("<mstack><msrow>\(nested("<mstyle>", "</mstyle>"))</msrow></mstack>", .depth)
        assertLimit(nested("<mstack><msrow>", "</msrow></mstack>"), .depth)
        assertLimit(nested("<mstack><mscarries><mscarry>", "</mscarry></mscarries></mstack>"), .depth)
        assertLimit(nested("<mlongdiv><mn>1</mn><mn>2</mn>", "</mlongdiv>"), .depth)
        assertLimit(nested("<mscarry>", "</mscarry>"), .depth)
        #expect(throws: Never.self) { try layout("<mstack>\(nested("<msgroup>", "</msgroup>", 40))</mstack>") }
        // Size: every digit, group, row, carry and line counts as a node, and digits as text.
        assertLimit("<mstack><mn>\(String(repeating: "7", count: 25_000))</mn></mstack>", size: 1)
        assertLimit("<mstack><mn>\(String(repeating: "7", count: 60_000))</mn></mstack>", size: 1)
        assertLimit("<mstack>\(String(repeating: "<mn>7</mn>", count: 5_000))</mstack>", .extent)
        let style = MathStyle(fontSize: 1, color: black)
        func tree(_ outer: String, _ inner: String, _ count: Int) -> MathMLNode {
            let child = MathMLNode(name: outer, children: Array(repeating: MathMLNode(name: inner), count: count))
            return MathMLNode(name: "math", children: [outer == "mstack" ? child : MathMLNode(name: "mstack", children: [child])])
        }
        for (outer, inner) in [("mstack", "msline"), ("mstack", "msrow"), ("mstack", "msgroup"), ("mstack", "mscarries"),
                               ("msrow", "none"), ("msrow", "mstyle"), ("mscarries", "none"), ("mscarries", "mscarry"),
                               ("msgroup", "msline")] {
            #expect(throws: MathLayoutError.limitExceeded(.nodes), "\(outer) of \(inner)") { try MathLayout(tree(outer, inner, 30_000), style: style) }
            #expect(throws: Never.self, "\(outer) of \(inner)") { try MathLayout(tree(outer, inner, 3_000), style: style) }
        }
        // Within the limits, large stacks lay out, and stay inside the bounds.
        let tall = try layout("<mstack>\(String(repeating: "<mn>7</mn><msline/>", count: 2_000))</mstack>", size: 2)
        #expect(height(tall) < MathLimits.extent)
        let wide = try layout("<mstack><mn>\(String(repeating: "7", count: 8_000))</mn><msline/></mstack>", size: 2)
        #expect(wide.width < MathLimits.extent)
        #expect(wide.width > 8_000)
    }

    /// More of the specification's examples (3.6.8.1), and that every box covers its ink.
    @Test("testStacksCoverTheirInk") @MainActor func testStacksCoverTheirInk() throws {
        let bodies = [
            "<mstack><mn>424</mn><msrow><mo>+</mo><none/><mn>33</mn></msrow><msline/></mstack>",
            "<mstack><mn>123</mn><msrow><mn>456</mn><mo>+</mo></msrow><msline/><mn>579</mn></mstack>",
            "<mstack stackalign='right'><msrow><mo>.</mo><none/><none/><none/><none/><mo>.</mo></msrow><mn> 0.142857 </mn></mstack>",
            "<mstack><mscarries location='w'><mn>12</mn><none/></mscarries><mn>34</mn></mstack>",
            "<mstack><mscarries location='e'><none/><mn>12</mn></mscarries><mn>34</mn></mstack>",
            "<mstack charspacing='0'><mscarries><mn>12345</mn><none/></mscarries><mn>34</mn></mstack>",
            "<mstack><mscarries location='s' crossout='verticalstrike horizontalstrike'><mn>1</mn><mn>2</mn></mscarries>"
                + "<mn>34</mn></mstack>",
            "<mstack charalign='center'><msrow><mtext>remainder</mtext><mn>1</mn></msrow><mn>22</mn></mstack>",
            "<mstack><msline length='2' leftoverhang='1em' rightoverhang='1em' mslinethickness='thick'/></mstack>",
            "<mstack><mn>12</mn><msrow><mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mn>3</mn></msqrt></msrow></mstack>",
        ]
        for body in bodies {
            try assertCoversInk(body)
            for align in ["top", "bottom", "axis", "baseline 1"] {
                try assertCoversInk(body.replacingOccurrences(of: "<mstack", with: "<mstack align='\(align)'"))
            }
        }
        // One unbreakable box: beside other things it takes its width and nothing more.
        let alone = try layout(bodies[0]).width, x = try layout("<mi>x</mi>").width
        equal(try layout("<mi>x</mi>\(bodies[0])<mi>x</mi>").width, alone + 2 * x)
    }

    /// `decimalpoint` is `mstyle`'s attribute (3.3.4.2): a stack inherits it from any ancestor.
    @Test("testDecimalPointIsInherited") @MainActor func testDecimalPointIsInherited() throws {
        // German numbers: "." groups the thousands and "," is the decimal point.
        let rows = "<mn>1.234,5</mn><mn>12,75</mn>"
        let own = "<mstack decimalpoint=\",\">\(rows)</mstack>", plain = "<mstack>\(rows)</mstack>"
        func drawn(_ body: String) throws -> CGRect? { try ink(layout(body)) }
        #expect(try drawn(own) != drawn(plain), "aligned on the comma, the rows sit differently")
        #expect(try drawn("<mstyle decimalpoint=\",\">\(plain)</mstyle>") == drawn(own))
        #expect(try drawn("<mstyle decimalpoint=\",\"><mfrac>\(plain)<mn>2</mn></mfrac></mstyle>") == drawn("<mfrac>\(own)<mn>2</mn></mfrac>"), "through any number of ancestors")
        // On the `math` element too.
        var root = try node(plain)
        root.attributes["decimalpoint"] = ","
        #expect(try ink(MathLayout(root, style: MathStyle(fontSize: 20, color: black))) == drawn(own))
        // The stack's own wins over an ancestor's, and an empty one sets nothing.
        #expect(try drawn("<mstyle decimalpoint=\"x\">\(own)</mstyle>") == drawn(own))
        #expect(try drawn("<mstyle decimalpoint=\" \">\(plain)</mstyle>") == drawn(plain))
    }
}
