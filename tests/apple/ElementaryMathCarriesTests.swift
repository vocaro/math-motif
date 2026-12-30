import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    @Test("testCarriesAreSmallAndAnnotateTheNextRow") @MainActor func testCarriesAreSmallAndAnnotateTheNextRow() throws {
        let stack = try drawing("<mstack><mn>678</mn><mscarries><mn>1</mn><mn>2</mn><none/></mscarries><mn>345</mn></mstack>")
        let one = try stack.glyph("one"), two = try stack.glyph("two")
        // 0.6 of the size, centered over the hundreds and tens of the row below, between the rows.
        equal(one.size, 0.6 * em); equal(two.size, 0.6 * em)
        equal(try stack.glyph("three").size, em)
        equal(one.middle, try stack.glyph("three").middle)
        equal(two.middle, try stack.glyph("four").middle)
        #expect(try one.ink.minY > stack.glyph("three").ink.maxY)
        #expect(try one.ink.maxY < stack.glyph("six").ink.minY)
        equal(one.origin.y, two.origin.y)
        // They have no width: with a fixed spacing the columns are as far apart as without them.
        func pitches(_ carries: String, spacing: String = " charspacing='0.1em'") throws -> [CGFloat] {
            let digits = try drawing("<mstack\(spacing)>\(carries)<mn>345</mn></mstack>").glyphs.filter { $0.size == em }
            return [digits[1].origin.x - digits[0].origin.x, digits[2].origin.x - digits[1].origin.x].map { ($0 * 100).rounded() }
        }
        let wide = "<mscarries><mn>888</mn><mn>888</mn><mn>888</mn></mscarries>"
        #expect(try pitches(wide) == pitches(""))
        #expect(try pitches(wide, spacing: "")[0] > pitches("", spacing: "")[0], "the keywords do make room")
        // position moves the columns they belong to.
        let moved = try drawing("<mstack><mscarries position='1'><mn>1</mn></mscarries><mn>345</mn></mstack>")
        equal(try moved.glyph("one").middle, try moved.glyph("four").middle)
        let unmoved = try drawing("<mstack><mscarries><mn>1</mn></mscarries><mn>345</mn></mstack>")
        equal(try unmoved.glyph("one").middle, try unmoved.glyph("five").middle)
        // scriptsizemultiplier on the element, or inherited, replaces the 0.6.
        func size(_ carries: String, _ open: String = "", _ close: String = "") throws -> CGFloat {
            try drawing("\(open)<mstack><mscarries\(carries)><mn>1</mn></mscarries><mn>345</mn></mstack>\(close)").glyph("one").size
        }
        equal(try size(" scriptsizemultiplier='0.8'"), 0.8 * em)
        equal(try size("", "<mstyle scriptsizemultiplier='0.9'>", "</mstyle>"), 0.9 * em)
        equal(try size(" scriptsizemultiplier='0.8'", "<mstyle scriptsizemultiplier='0.9'>", "</mstyle>"), 0.8 * em)
        equal(try size(" scriptsizemultiplier='0'"), 0.6 * em)
        // Two rows of carries stack; one after the last row, which is an error, is still drawn.
        let twice = try drawing("<mstack><mscarries><mn>1</mn></mscarries><mscarries><mn>2</mn></mscarries><mn>345</mn></mstack>")
        #expect(try twice.glyph("one").ink.minY > twice.glyph("two").ink.maxY)
        #expect(try twice.glyph("two").ink.minY > twice.glyph("five").ink.maxY)
        equal(try twice.glyph("one").middle, try twice.glyph("five").middle)
        let dangling = try drawing("<mstack><mn>345</mn><mscarries location='w'><mn>1</mn></mscarries></mstack>")
        #expect(try dangling.glyph("one").ink.maxY < dangling.glyph("five").ink.minY)
        // A carry may be any element.
        let fraction = try drawing("<mstack><mscarries><mfrac><mn>1</mn><mn>2</mn></mfrac></mscarries><mn>345</mn></mstack>")
        #expect(try fraction.glyph("two").ink.minY > fraction.glyph("five").ink.maxY)
    }

    @Test("testCarryLocations") @MainActor func testCarryLocations() throws {
        /// A carry of 1 on the 4 of 345, between two other rows.
        func carry(_ location: String, on element: String) throws -> (carry: Glyph, digit: Glyph, box: MathBox) {
            let attribute = " location='\(location)'"
            let child = element == "mscarry" ? "<mscarry\(attribute)><mn>1</mn></mscarry>" : "<mn>1</mn>"
            let body = "<mstack><mn>678</mn><mscarries\(element == "mscarries" ? attribute : "")><none/>\(child)<none/>"
                + "</mscarries><mn>345</mn><mn>290</mn></mstack>"
            let stack = try drawing(body)
            try assertCoversInk(body)
            return (try stack.glyph("one"), try stack.glyph("four"), stack.box)
        }
        let raise = constants.superscriptShiftUp * em, drop = constants.subscriptShiftDown * em
        for element in ["mscarries", "mscarry"] {
            let north = try carry("n", on: element), south = try carry("s", on: element)
            equal(north.carry.middle, north.digit.middle); equal(south.carry.middle, south.digit.middle)
            #expect(north.carry.ink.minY > north.digit.ink.maxY)
            #expect(south.carry.ink.maxY < south.digit.ink.minY)
            for location in ["w", "nw", "sw", "e", "ne", "se"] {
                let (carry, digit, _) = try carry(location, on: element)
                let isWest = location.hasSuffix("w")
                equal(isWest ? carry.right : carry.origin.x, isWest ? digit.origin.x : digit.right, location)
                switch location.first {
                case "n": equal(carry.origin.y, digit.origin.y + raise, location)
                case "s": equal(carry.origin.y, digit.origin.y - drop, location)
                default: equal(carry.ink.midY, digit.ink.midY, location)
                }
            }
            // Only a carry above takes a line of its own; one below makes room under its row.
            #expect(try north.box.height > carry("w", on: element).box.height + 5)
            #expect(try south.box.height > carry("e", on: element).box.height + 5)
            equal(try carry("nonsense", on: element).carry.origin.y, north.carry.origin.y)
        }
        // The specification's second borrow: 2 above the struck 3, 1 at the top left of the 2 beside it.
        let borrow = try drawing("<mstack><mscarries location='nw'><none/>"
            + "<mscarry crossout='updiagonalstrike' location='n'><mn>2</mn></mscarry><mn>1</mn><none/></mscarries>"
            + "<mn>2,327</mn><msrow><mo>-</mo><mn> 1,156</mn></msrow><msline/><mn>1,171</mn></mstack>")
        let small = borrow.glyphs.filter { $0.size < em }
        #expect(small.map(\.name) == ["two", "one"])
        equal(small[0].middle, try borrow.glyph("three").middle)
        equal(small[1].right, try borrow.glyph("two", 2).origin.x)
        #expect(try small[1].origin.y > borrow.glyph("three").origin.y)
        #expect(small[0].origin.y > small[1].origin.y)
        #expect(borrow.segments.count == 1)
    }

    @Test("testCrossouts") @MainActor func testCrossouts() throws {
        func stack(_ crossout: String, carry: String = "<mn>1</mn>", color: String = "") throws -> Drawing {
            try drawing("<mstack><mscarries crossout='\(crossout)'\(color)>\(carry)<none/>"
                + "<mscarry crossout='none'><mn>2</mn></mscarry></mscarries><mn>345</mn></mstack>")
        }
        // Only the column with a carry that asks for it is struck: the 3, not the 4 or the 5.
        func struck(_ crossout: String) throws -> (strike: Segment, three: Glyph, four: Glyph) {
            let drawn = try stack(crossout)
            #expect(drawn.segments.count == 1, Comment(rawValue: crossout))
            return (try #require(drawn.segments.first), try drawn.glyph("three"), try drawn.glyph("four"))
        }
        var (strike, three, four) = try struck("updiagonalstrike")
        #expect(strike.from.x < three.ink.minX); #expect(strike.to.x > three.ink.maxX)
        #expect(strike.from.y < three.ink.minY); #expect(strike.to.y > three.ink.maxY)
        #expect(strike.to.x < four.ink.midX)
        (strike, three, four) = try struck("downdiagonalstrike")
        #expect(strike.from.x < three.ink.minX); #expect(strike.to.x > three.ink.maxX)
        #expect(strike.from.y > three.ink.maxY); #expect(strike.to.y < three.ink.minY)
        (strike, three, four) = try struck("verticalstrike")
        equal(strike.from.x, three.middle); equal(strike.to.x, strike.from.x)
        #expect(min(strike.from.y, strike.to.y) < three.ink.minY)
        #expect(max(strike.from.y, strike.to.y) > three.ink.maxY)
        (strike, three, four) = try struck("horizontalstrike")
        equal(strike.from.y, three.ink.midY); equal(strike.to.y, strike.from.y)
        #expect(strike.from.x < three.ink.minX); #expect(strike.to.x > three.ink.maxX)
        #expect(strike.to.x < four.ink.minX)
        // Every value given is drawn, and none among them means nothing.
        let all = "none updiagonalstrike  downdiagonalstrike verticalstrike horizontalstrike bogus"
        #expect(try stack(all).segments.count == 4)
        #expect(try stack("none").segments.isEmpty)
        // A column without a carry is not struck, and an empty mscarry strikes without a carry.
        #expect(try stack("updiagonalstrike", carry: "<none/>").segments.isEmpty)
        let bare = try stack("updiagonalstrike", carry: "<mscarry><none/></mscarry>")
        #expect(bare.segments.count == 1)
        #expect(bare.glyphs.filter { $0.size < em }.map(\.name) == ["two"])
        // In the carry's color, and really drawn: the ink reaches past the digit's corners.
        #expect(try stack("updiagonalstrike", color: " mathcolor='red'").segments[0].color == namedColor("red"))
        let crossed = "<mstack><mscarries crossout='updiagonalstrike'><mscarry><none/></mscarry></mscarries><mn>7</mn></mstack>"
        let marks = try #require(ink(try layout(crossed))), clean = try #require(ink(try layout("<mstack><mn>7</mn></mstack>")))
        #expect(marks.width > clean.width + 1)
        #expect(marks.height > clean.height + 1)
        // The specification's first borrow: 3 and 2 struck with 2 and 12 above them, the 7 untouched.
        let body = "<mstack><mscarries crossout='updiagonalstrike'><mn>2</mn><mn>12</mn>"
            + "<mscarry crossout='none'><none/></mscarry></mscarries>"
            + "<mn>2,327</mn><msrow><mo>-</mo><mn> 1,156</mn></msrow><msline/><mn>1,171</mn></mstack>"
        let borrow = try drawing(body)
        #expect(borrow.glyphs.filter { $0.size < em }.map(\.name) == ["two", "one", "two"])
        #expect(borrow.segments.count == 2)
        #expect(try borrow.segments[0].from.x < borrow.glyph("three").ink.minX)
        #expect(try borrow.segments[1].to.x > borrow.glyph("two", 3).ink.maxX)
        #expect(try borrow.segments[1].to.x < borrow.glyph("seven").ink.minX + 2)
        equal(try borrow.glyph("uni2212").origin.x, 0)
        try assertCoversInk(body)
        // The Swedish borrow: an underlined 10 over the 2, and the 5 struck by a carry that draws nothing.
        let swedish = "<mstack><mscarries><mscarry crossout='updiagonalstrike'><none/></mscarry>"
            + "<menclose notation='bottom'><mn>10</mn></menclose></mscarries>"
            + "<mn>52</mn><msrow><mo>-</mo><mn> 7</mn></msrow><msline/><mn>45</mn></mstack>"
        let sweden = try drawing(swedish)
        let diagonal = try #require(sweden.segments.first { $0.from.x != $0.to.x && $0.from.y != $0.to.y })
        #expect(try diagonal.from.x < sweden.glyph("five").ink.minX)
        #expect(try diagonal.to.x > sweden.glyph("five").ink.maxX)
        #expect(try sweden.glyph("one").ink.minY > sweden.glyph("two").ink.maxY)
        try assertCoversInk(swedish)
    }
}
