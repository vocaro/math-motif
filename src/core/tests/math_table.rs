//! The MATH table reader: a table built here byte by byte from the specification
//! (https://learn.microsoft.com/typography/opentype/spec/math) must read back as written, and
//! no truncated or corrupted table may crash it. Ported from `MathTableTests.swift`.

use math_motif::internals::font::{MathConstants, MathTable};

/// Big-endian bytes.
#[derive(Default, Clone)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u16(&mut self, values: &[i32]) {
        for &value in values {
            self.0.push((value >> 8) as u8);
            self.0.push(value as u8);
        }
    }
    fn len(&self) -> i32 {
        self.0.len() as i32
    }
    fn append(&mut self, other: &Bytes) {
        self.0.extend_from_slice(&other.0);
    }
}

/// The 51 MathValueRecords of MathConstants, in the specification's order.
fn records(c: &MathConstants) -> Vec<(&'static str, f64)> {
    vec![
        ("mathLeading", c.math_leading), ("axisHeight", c.axis_height), ("accentBaseHeight", c.accent_base_height),
        ("flattenedAccentBaseHeight", c.flattened_accent_base_height), ("subscriptShiftDown", c.subscript_shift_down),
        ("subscriptTopMax", c.subscript_top_max), ("subscriptBaselineDropMin", c.subscript_baseline_drop_min),
        ("superscriptShiftUp", c.superscript_shift_up), ("superscriptShiftUpCramped", c.superscript_shift_up_cramped),
        ("superscriptBottomMin", c.superscript_bottom_min), ("superscriptBaselineDropMax", c.superscript_baseline_drop_max),
        ("subSuperscriptGapMin", c.sub_superscript_gap_min),
        ("superscriptBottomMaxWithSubscript", c.superscript_bottom_max_with_subscript),
        ("spaceAfterScript", c.space_after_script), ("upperLimitGapMin", c.upper_limit_gap_min),
        ("upperLimitBaselineRiseMin", c.upper_limit_baseline_rise_min), ("lowerLimitGapMin", c.lower_limit_gap_min),
        ("lowerLimitBaselineDropMin", c.lower_limit_baseline_drop_min), ("stackTopShiftUp", c.stack_top_shift_up),
        ("stackTopDisplayStyleShiftUp", c.stack_top_display_style_shift_up), ("stackBottomShiftDown", c.stack_bottom_shift_down),
        ("stackBottomDisplayStyleShiftDown", c.stack_bottom_display_style_shift_down), ("stackGapMin", c.stack_gap_min),
        ("stackDisplayStyleGapMin", c.stack_display_style_gap_min), ("stretchStackTopShiftUp", c.stretch_stack_top_shift_up),
        ("stretchStackBottomShiftDown", c.stretch_stack_bottom_shift_down),
        ("stretchStackGapAboveMin", c.stretch_stack_gap_above_min), ("stretchStackGapBelowMin", c.stretch_stack_gap_below_min),
        ("fractionNumeratorShiftUp", c.fraction_numerator_shift_up),
        ("fractionNumeratorDisplayStyleShiftUp", c.fraction_numerator_display_style_shift_up),
        ("fractionDenominatorShiftDown", c.fraction_denominator_shift_down),
        ("fractionDenominatorDisplayStyleShiftDown", c.fraction_denominator_display_style_shift_down),
        ("fractionNumeratorGapMin", c.fraction_numerator_gap_min),
        ("fractionNumDisplayStyleGapMin", c.fraction_num_display_style_gap_min),
        ("fractionRuleThickness", c.fraction_rule_thickness), ("fractionDenominatorGapMin", c.fraction_denominator_gap_min),
        ("fractionDenomDisplayStyleGapMin", c.fraction_denom_display_style_gap_min),
        ("skewedFractionHorizontalGap", c.skewed_fraction_horizontal_gap),
        ("skewedFractionVerticalGap", c.skewed_fraction_vertical_gap), ("overbarVerticalGap", c.overbar_vertical_gap),
        ("overbarRuleThickness", c.overbar_rule_thickness), ("overbarExtraAscender", c.overbar_extra_ascender),
        ("underbarVerticalGap", c.underbar_vertical_gap), ("underbarRuleThickness", c.underbar_rule_thickness),
        ("underbarExtraDescender", c.underbar_extra_descender), ("radicalVerticalGap", c.radical_vertical_gap),
        ("radicalDisplayStyleVerticalGap", c.radical_display_style_vertical_gap),
        ("radicalRuleThickness", c.radical_rule_thickness), ("radicalExtraAscender", c.radical_extra_ascender),
        ("radicalKernBeforeDegree", c.radical_kern_before_degree), ("radicalKernAfterDegree", c.radical_kern_after_degree),
    ]
}

/// A whole MATH table. Record `i` of the constants holds `10 * (i + 1)` design units, the last
/// one negative; glyph data is as the tests below read it back.
fn table_with(script_percent: i32, script_script_percent: i32, version: i32) -> Vec<u8> {
    let mut constants = Bytes::default();
    constants.u16(&[script_percent, script_script_percent, 1500, 2500]);
    for index in 0..51 {
        constants.u16(&[if index == 50 { -556 } else { 10 * (index + 1) }, 0]);
    }
    constants.u16(&[65]);

    // Italics corrections for glyphs 5, 9 and 20, under a format 1 coverage.
    let mut italics = Bytes::default();
    italics.u16(&[4 + 3 * 4, 3, 50, 0, -30, 0, 120, 0]);
    italics.u16(&[1, 3, 5, 9, 20]);
    // Top accent attachments for glyphs 10–12 and 30, under a format 2 (range) coverage.
    let mut accents = Bytes::default();
    accents.u16(&[4 + 4 * 4, 4, 100, 0, 200, 0, 300, 0, 400, 0]);
    accents.u16(&[2, 2, 10, 12, 0, 30, 30, 3]);
    let mut glyph_info = Bytes::default();
    glyph_info.u16(&[8, 8 + italics.len(), 0, 0]);
    glyph_info.append(&italics);
    glyph_info.append(&accents);

    // Vertical constructions for glyphs 7 (two variants and a three-part assembly) and 8 (one
    // variant); a horizontal one for glyph 40 (an assembly only).
    let mut vertical_coverage = Bytes::default();
    vertical_coverage.u16(&[1, 2, 7, 8]);
    let mut horizontal_coverage = Bytes::default();
    horizontal_coverage.u16(&[1, 1, 40]);
    let mut seven = Bytes::default();
    seven.u16(&[4 + 2 * 4, 2, 70, 1200, 71, 1800]);
    seven.u16(&[25, 0, 3, 80, 0, 100, 500, 0, 81, 100, 100, 400, 1, 82, 100, 0, 500, 0]);
    let mut eight = Bytes::default();
    eight.u16(&[0, 1, 72, 900]);
    let mut forty = Bytes::default();
    forty.u16(&[4, 0]);
    forty.u16(&[0, 0, 2, 90, 0, 50, 300, 0, 91, 50, 0, 300, 1]);
    let header = 10 + 3 * 2;
    let mut variants = Bytes::default();
    variants.u16(&[40, header, header + vertical_coverage.len(), 2, 1]);
    let first = header + vertical_coverage.len() + horizontal_coverage.len();
    variants.u16(&[first, first + seven.len(), first + seven.len() + eight.len()]);
    for part in [&vertical_coverage, &horizontal_coverage, &seven, &eight, &forty] {
        variants.append(part);
    }

    let mut whole = Bytes::default();
    whole.u16(&[version, 0, 10, 10 + constants.len(), 10 + constants.len() + glyph_info.len()]);
    whole.append(&constants);
    whole.append(&glyph_info);
    whole.append(&variants);
    whole.0
}

fn table() -> Vec<u8> {
    table_with(80, 60, 1)
}

fn read(data: &[u8], units: f64) -> MathTable {
    MathTable::new(data, units, None, None).expect("table reads")
}

#[test]
fn constants_are_read_in_specification_order() {
    let parsed = read(&table(), 1000.0);
    let c = parsed.constants();
    assert_eq!(c.script_percent_scale_down, 80.0);
    assert_eq!(c.script_script_percent_scale_down, 60.0);
    assert!((c.delimited_sub_formula_min_height - 1.5).abs() <= 1e-9);
    assert!((c.display_operator_min_height - 2.5).abs() <= 1e-9);
    let list = records(c);
    assert_eq!(list.len(), 51);
    for (index, (name, value)) in list.iter().enumerate() {
        let expected = if index == 50 { -0.556 } else { (index + 1) as f64 / 100.0 };
        assert!((value - expected).abs() <= 1e-9, "{name}");
    }
    assert_eq!(c.radical_degree_bottom_raise_percent, 65.0);
    // Design units scale by the font's units per em.
    let fine = read(&table(), 2048.0);
    assert!((fine.constants().axis_height - 20.0 / 2048.0).abs() <= 1e-9);
    assert_eq!(fine.units_per_em(), 2048.0);
    assert_eq!(read(&table(), 0.0).units_per_em(), 1000.0, "a font without units per em is read as 1000");
}

#[test]
fn implausible_script_percentages_fall_back() {
    for (given, expected) in [(0, 70), (-20, 70), (101, 70), (32767, 70), (100, 100), (1, 1)] {
        assert_eq!(read(&table_with(given, 60, 1), 1000.0).constants().script_percent_scale_down, expected as f64, "{given}");
    }
    for (given, expected) in [(0, 50), (-1, 50), (500, 50), (55, 55)] {
        assert_eq!(
            read(&table_with(80, given, 1), 1000.0).constants().script_script_percent_scale_down,
            expected as f64,
            "{given}"
        );
    }
}

#[test]
fn glyph_values_are_found_through_both_coverage_formats() {
    let parsed = read(&table(), 1000.0);
    assert_eq!(parsed.italics_correction(5, None), Some(50.0));
    assert_eq!(parsed.italics_correction(9, None), Some(-30.0));
    assert_eq!(parsed.italics_correction(20, None), Some(120.0));
    for glyph in [0, 4, 6, 8, 10, 19, 21, 100, 65535] {
        assert_eq!(parsed.italics_correction(glyph, None), None, "glyph {glyph}");
    }
    for (glyph, value) in [(10, 100.0), (11, 200.0), (12, 300.0), (30, 400.0)] {
        assert_eq!(parsed.top_accent_attachment(glyph, None), Some(value));
    }
    for glyph in [0, 9, 13, 29, 31, 65535] {
        assert_eq!(parsed.top_accent_attachment(glyph, None), None, "glyph {glyph}");
    }
}

#[test]
fn constructions_are_read_for_each_axis() {
    let parsed = read(&table(), 1000.0);
    assert_eq!(parsed.min_connector_overlap(), 40.0);
    let seven = parsed.construction(7, true, None).unwrap();
    assert_eq!(seven.variants.iter().map(|v| v.glyph).collect::<Vec<_>>(), [70, 71]);
    assert_eq!(seven.variants.iter().map(|v| v.advance).collect::<Vec<_>>(), [1200.0, 1800.0]);
    assert_eq!(seven.assembly_italics_correction, 25.0);
    assert_eq!(seven.parts.iter().map(|p| p.glyph).collect::<Vec<_>>(), [80, 81, 82]);
    assert_eq!(seven.parts.iter().map(|p| p.is_extender).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(seven.parts.iter().map(|p| p.start_connector).collect::<Vec<_>>(), [0.0, 100.0, 100.0]);
    assert_eq!(seven.parts.iter().map(|p| p.end_connector).collect::<Vec<_>>(), [100.0, 100.0, 0.0]);
    assert_eq!(seven.parts.iter().map(|p| p.full_advance).collect::<Vec<_>>(), [500.0, 400.0, 500.0]);
    let eight = parsed.construction(8, true, None).unwrap();
    assert_eq!(eight.variants.iter().map(|v| v.glyph).collect::<Vec<_>>(), [72]);
    assert!(eight.parts.is_empty());
    let forty = parsed.construction(40, false, None).unwrap();
    assert!(forty.variants.is_empty());
    assert_eq!(forty.parts.iter().map(|p| p.glyph).collect::<Vec<_>>(), [90, 91]);
    assert_eq!(forty.parts.iter().map(|p| p.is_extender).collect::<Vec<_>>(), [false, true]);
    // Each axis has its own coverage.
    assert!(parsed.construction(7, false, None).is_none());
    assert!(parsed.construction(8, false, None).is_none());
    assert!(parsed.construction(40, true, None).is_none());
    for glyph in [0, 6, 9, 39, 41, 65535] {
        assert!(parsed.construction(glyph, true, None).is_none());
        assert!(parsed.construction(glyph, false, None).is_none());
    }
}

#[test]
fn only_version_one_is_read() {
    assert!(MathTable::new(&table(), 1000.0, None, None).is_some());
    assert!(MathTable::new(&table_with(80, 60, 0), 1000.0, None, None).is_none());
    assert!(MathTable::new(&table_with(80, 60, 2), 1000.0, None, None).is_none());
    assert!(MathTable::new(&[], 1000.0, None, None).is_none());
    assert!(MathTable::new(&[0, 1, 0, 0], 1000.0, None, None).is_none());
    assert!(MathTable::new(&table()[..100], 1000.0, None, None).is_none(), "constants cut short");
}

/// Every query the engine makes of a table, for a spread of glyphs.
fn exercise(data: &[u8], glyphs: &[u16]) {
    let Some(table) = MathTable::new(data, 1000.0, None, None) else { return };
    assert!(table.constants().axis_height.is_finite());
    let _ = table.min_connector_overlap();
    for &glyph in glyphs {
        let _ = table.italics_correction(glyph, None);
        let _ = table.top_accent_attachment(glyph, None);
        let _ = table.is_extended_shape(glyph);
        for vertical in [true, false] {
            if let Some(construction) = table.construction(glyph, vertical, None) {
                assert!(construction.variants.len() <= 64);
                assert!(construction.parts.len() <= 32);
            }
        }
    }
}

fn glyphs() -> Vec<u16> {
    (0..=100).chain([65535]).collect()
}

#[test]
fn truncated_tables_are_read_without_crashing() {
    let whole = table();
    for length in 0..=whole.len() {
        exercise(&whole[..length], &glyphs());
    }
    // Missing glyph data is missing, not wrong: with only the constants, nothing else is found.
    let constants_only = MathTable::new(&whole[..10 + 8 + 51 * 4 + 2], 1000.0, None, None).unwrap();
    assert_eq!(constants_only.constants().axis_height, 0.02);
    assert_eq!(constants_only.italics_correction(5, None), None);
    assert!(constants_only.construction(7, true, None).is_none());
}

#[test]
fn corrupted_tables_are_read_without_crashing() {
    let whole = table();
    let glyphs = glyphs();
    // Each byte in turn set to each extreme: every offset and count pointing somewhere wrong.
    for position in 0..whole.len() {
        for value in [0x00u8, 0x7F, 0x80, 0xFF] {
            if whole[position] == value {
                continue;
            }
            let mut corrupt = whole.clone();
            corrupt[position] = value;
            exercise(&corrupt, &glyphs);
        }
    }
}

#[test]
fn cambria_swapped_min_heights_are_swapped_back() {
    // read-fonts recognizes the Cambria builds by table length and the two values.
    let mut data = table();
    data[14..16].copy_from_slice(&3000u16.to_be_bytes());
    data[16..18].copy_from_slice(&2500u16.to_be_bytes());
    let ordinary = read(&data, 1000.0);
    assert_eq!(ordinary.constants().delimited_sub_formula_min_height, 3.0);
    assert_eq!(ordinary.constants().display_operator_min_height, 2.5);
    data.resize(25722, 0);
    let cambria = read(&data, 1000.0);
    assert_eq!(cambria.constants().delimited_sub_formula_min_height, 2.5);
    assert_eq!(cambria.constants().display_operator_min_height, 3.0);
}
