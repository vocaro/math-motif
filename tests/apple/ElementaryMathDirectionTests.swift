import CoreGraphics
import CoreText
import Foundation
@testable import MathMotif
import Testing

extension ElementaryMathTests {
    /// MathML 3's elementary exception: columns and carries remain LTR in RTL contexts.
    private func sameDrawing(_ lhs: String, _ rhs: String, sourceLocation: SourceLocation = #_sourceLocation) throws {
        let a = try drawing(lhs), b = try drawing(rhs)
        equal(a.box.width, b.box.width, sourceLocation: sourceLocation)
        equal(a.box.ascent, b.box.ascent, sourceLocation: sourceLocation)
        equal(a.box.descent, b.box.descent, sourceLocation: sourceLocation)
        #expect(a.glyphs.map(\.name) == b.glyphs.map(\.name), sourceLocation: sourceLocation)
        for (x, y) in zip(a.glyphs, b.glyphs) {
            equal(x.origin.x, y.origin.x, sourceLocation: sourceLocation)
            equal(x.origin.y, y.origin.y, sourceLocation: sourceLocation)
        }
        #expect(a.rules.map(\.rect) == b.rules.map(\.rect), sourceLocation: sourceLocation)
        #expect(a.segments.count == b.segments.count, sourceLocation: sourceLocation)
        for (x, y) in zip(a.segments, b.segments) {
            #expect(x.from == y.from, sourceLocation: sourceLocation)
            #expect(x.to == y.to, sourceLocation: sourceLocation)
            #expect(x.isCurve == y.isCurve, sourceLocation: sourceLocation)
        }
    }

    @Test("testRTLColumnsKeepPhysicalAlignmentPositionsAndDecimalPoint") @MainActor func testRTLColumnsKeepPhysicalAlignmentPositionsAndDecimalPoint() throws {
        for alignment in MathStackAlignment.allCases {
            for charAlignment in ["left", "center", "right"] {
                let body = "<msgroup position='1' shift='-1'><msrow><mo>+</mo><none/><mn>12.3</mn></msrow>"
                    + "<msrow position='-1'><mn>4.56</mn></msrow><msline length='3' position='1' "
                    + "leftoverhang='0.3em' rightoverhang='0.1em'/></msgroup>"
                let attrs = "stackalign='\(alignment.rawValue)' charalign='\(charAlignment)'"
                try sameDrawing("<mstack \(attrs) dir='ltr'>\(body)</mstack>", "<mstack \(attrs) dir='rtl'>\(body)</mstack>")
                try assertCoversInk("<mstack \(attrs) dir='rtl'>\(body)</mstack>")
            }
        }
        let arabic = "<mstack><mn>١٢٫٣</mn><mn>٤٫٥٦</mn><msline/></mstack>"
        try sameDrawing("<mstyle dir='rtl'>\(arabic)</mstyle>", "<mstyle dir='ltr'>\(arabic)</mstyle>")
        let decimal = "<mstack><mn>12,3</mn><msrow position='1'><mn>4,56</mn></msrow></mstack>"
        try sameDrawing("<math dir='rtl' decimalpoint=','>\(decimal)</math>",
                        "<math dir='ltr' decimalpoint=','>\(decimal)</math>")
    }

    @Test("testRTLCompassCarriesCrossoutsAndOverhangsKeepPhysicalSides") @MainActor func testRTLCompassCarriesCrossoutsAndOverhangsKeepPhysicalSides() throws {
        for location in CarryLocation.allCases {
            let body = "<mscarries position='1' location='\(location.rawValue)' "
                + "crossout='updiagonalstrike downdiagonalstrike verticalstrike horizontalstrike'>"
                + "<mn>1</mn><mscarry location='e' crossout='none'><mn>2</mn></mscarry></mscarries>"
                + "<mn>345</mn><msline leftoverhang='0.7em' rightoverhang='0.2em'/>"
            try sameDrawing("<mstack dir='ltr'>\(body)</mstack>", "<mstack dir='rtl'>\(body)</mstack>")
            try assertCoversInk("<mstack dir='rtl'>\(body)</mstack>")
        }
    }

    @Test("testEveryDivisionFrameKeepsOperandsAndSeparatorsOnNamedSidesInRTL") @MainActor func testEveryDivisionFrameKeepsOperandsAndSeparatorsOnNamedSidesInRTL() throws {
        for frame in LongDivision.allCases {
            let body = "<mn>3</mn><mn>24</mn><mn>72</mn><msgroup shift='-1'><mn>6</mn>"
                + "<msline length='1'/><mn>12</mn><mn>12</mn><msline/><mn>0</mn></msgroup>"
            let attrs = "longdivstyle='\(frame.rawValue)'"
            try sameDrawing("<mlongdiv \(attrs) dir='ltr'>\(body)</mlongdiv>",
                            "<mlongdiv \(attrs) dir='rtl'>\(body)</mlongdiv>")
            try assertCoversInk("<mlongdiv \(attrs) dir='rtl'>\(body)</mlongdiv>")
        }
    }

    /// Mixed bidi tokens use their base direction inside a single physical grid column.
    @Test("testArabicHebrewTokenAndCarryDirectionsInheritAndOverride") @MainActor func testArabicHebrewTokenAndCarryDirectionsInheritAndOverride() throws {
        for text in ["+ 12 אב", "+ 12 العربية"] {
            let token = "<mtext>\(text)</mtext>"
            try sameDrawing("<math dir='rtl'><mstack><msgroup><msrow>\(token)</msrow></msgroup></mstack></math>",
                            "<mstack><mtext dir='rtl'>\(text)</mtext></mstack>")
            try sameDrawing("<mstack dir='rtl'><msrow dir='ltr'>\(token)</msrow></mstack>",
                            "<mstack dir='ltr'>\(token)</mstack>")
            try sameDrawing("<mstack dir='rtl'><mstyle dir='ltr'>\(token)</mstyle></mstack>",
                            "<mstack dir='ltr'>\(token)</mstack>")
            try sameDrawing("<mstack dir='rtl'><mscarries><mscarry dir='ltr'>\(token)</mscarry></mscarries><mn>1</mn></mstack>",
                            "<mstack dir='ltr'><mscarries><mscarry>\(token)</mscarry></mscarries><mn>1</mn></mstack>")
            let rtl = try drawing("<mstack dir='rtl'>\(token)</mstack>")
            let ltr = try drawing("<mstack dir='ltr'>\(token)</mstack>")
            #expect(rtl.glyphs.map(\.name) != ltr.glyphs.map(\.name), "base direction affects mixed token order")
            try assertCoversInk("<mstack dir='rtl'><mscarries>\(token)</mscarries>\(token)</mstack>")
        }
        // Invalid values inherit, while numeric tokens remain LTR even with an override.
        try sameDrawing("<mstack dir='rtl'><mtext dir='invalid'>+ 12 אב</mtext></mstack>",
                        "<mstack dir='rtl'><mtext>+ 12 אב</mtext></mstack>")
        try sameDrawing("<mstack><mscarries><mn dir='rtl'>12</mn></mscarries><mn dir='rtl'>345</mn></mstack>",
                        "<mstack><mscarries><mn dir='ltr'>12</mn></mscarries><mn dir='ltr'>345</mn></mstack>")
    }

    @Test("testDivisionBidiOperandsInheritAndOverrideWithoutMirroringFrames") @MainActor func testDivisionBidiOperandsInheritAndOverrideWithoutMirroringFrames() throws {
        // Unlike numeric operands, mixed bidi text changes its internal order. Explicit
        // token directions reproduce that order under an LTR parent; frame separators
        // must still draw the same parentheses, slashes, colon and equals sign.
        for frame in LongDivision.allCases {
            let attrs = "longdivstyle='\(frame.rawValue)'"
            let divisor = "<mtext>+ 12 אב</mtext>"
            let result = "<mtext>+ 34 العربية</mtext>"
            let work = "<mn>72</mn><mscarries location='ne'><mtext>+ 56 אב</mtext></mscarries><mn>12</mn><msline/>"
            let body = divisor + result + work
            let directed = body.replacingOccurrences(of: "<mtext>", with: "<mtext dir='rtl'>")
            try sameDrawing("<math dir='rtl'><mstyle><mlongdiv \(attrs)>\(body)</mlongdiv></mstyle></math>",
                            "<mlongdiv \(attrs) dir='ltr'>\(directed)</mlongdiv>")
            let overridden = body.replacingOccurrences(of: "<mtext>", with: "<mtext dir='ltr'>")
            try sameDrawing("<mlongdiv \(attrs) dir='rtl'>\(overridden)</mlongdiv>",
                            "<mlongdiv \(attrs) dir='ltr'>\(body)</mlongdiv>")
            try assertCoversInk("<mlongdiv \(attrs) dir='rtl'>\(body)</mlongdiv>")
        }
    }

    @Test("testRTLSpeechCoordinatesStayIdenticalToPhysicalLTRColumns") @MainActor func testRTLSpeechCoordinatesStayIdenticalToPhysicalLTRColumns() throws {
        let body = "<msgroup position='1' shift='-1'><mscarries position='1' location='nw' crossout='updiagonalstrike'>"
            + "<mn>1</mn><none/></mscarries><mn>12.3</mn><msline length='2' position='1'/><mn>4.56</mn></msgroup>"
        for alignment in MathStackAlignment.allCases {
            let lhs = try node("<mstack dir='ltr' stackalign='\(alignment.rawValue)'>\(body)</mstack>")
            let rhs = try node("<mstack dir='rtl' stackalign='\(alignment.rawValue)'>\(body)</mstack>")
            for language in MathReading.languages {
                #expect(lhs.accessibilityDescription(locale: Locale(identifier: language)).text == rhs.accessibilityDescription(locale: Locale(identifier: language)).text)
            }
        }
        for frame in LongDivision.allCases {
            let content = "<mn>3</mn><mn>24</mn><mn>72</mn>\(body)"
            let lhs = try node("<mlongdiv dir='ltr' longdivstyle='\(frame.rawValue)'>\(content)</mlongdiv>")
            let rhs = try node("<mlongdiv dir='rtl' longdivstyle='\(frame.rawValue)'>\(content)</mlongdiv>")
            #expect(lhs.accessibilityDescription == rhs.accessibilityDescription)
        }
    }
}
