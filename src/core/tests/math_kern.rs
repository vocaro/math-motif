//! MathKernInfo: synthetic design-unit data. Ported from the table-level tests of
//! `MathKernTests.swift`; the placement tests move with the layout engine.

use math_motif::internals::font::{MathKernCorner, MathTable};
use MathKernCorner::*;

const GLYPH_INFO: usize = 224;
const KERN_INFO: usize = 232;
const COVERAGE: usize = 252;
const FIRST_KERN: usize = 260;

fn bytes(range_coverage: bool) -> Vec<u8> {
    let mut data = Vec::new();
    let mut u16 = |values: &[i32]| {
        for &value in values {
            data.push((value >> 8) as u8);
            data.push(value as u8);
        }
    };
    u16(&[1, 0, 10, GLYPH_INFO as i32, 0]);
    u16(&[70, 50, 1300, 1300]);
    for index in 0..51 {
        let value = match index {
            4 => 200,
            5 => 1000,
            7 | 8 => 300,
            10 => 1000,
            13 => 50,
            _ => 0,
        };
        u16(&[value, 0]);
    }
    u16(&[60]);
    u16(&[0, 0, 0, 8]); // GlyphInfo, kern offset from GlyphInfo.
    let coverage_size = if range_coverage { 16 } else { 8 };
    let start = 20 + coverage_size;
    // Two records: base 5, script 9. All offsets relative to KernInfo.
    u16(&[20, 2, start, start + 14, start + 20, start + 34, start + 40, start + 46, start + 60, start + 66]);
    if range_coverage {
        u16(&[2, 2, 5, 5, 0, 9, 9, 1]);
    } else {
        u16(&[1, 2, 5, 9]);
    }
    // Each MathValueRecord has a value and a device offset. No device corrections applied.
    u16(&[1, 300, 0, 50, 0, 150, 0]); // base TR
    u16(&[0, -100, 0]); // base TL
    u16(&[1, -50, 0, -100, 0, 200, 0]); // base BR
    u16(&[0, 250, 0]); // base BL
    u16(&[0, -200, 0]); // script TR
    u16(&[1, 300, 0, 300, 0, -100, 0]); // script TL
    u16(&[0, 50, 0]); // script BR
    u16(&[1, 0, 0, -200, 0, 100, 0]); // script BL
    data
}

fn set(data: &mut [u8], offset: usize, value: i32) {
    data[offset] = (value >> 8) as u8;
    data[offset + 1] = value as u8;
}

fn read(data: &[u8]) -> MathTable {
    MathTable::new(data, 1000.0, None, None).expect("table reads")
}

#[test]
fn corner_offsets_coverage_formats_and_boundary_heights() {
    for ranges in [false, true] {
        let table = read(&bytes(ranges));
        assert_eq!(table.kern(5, TopRight, 299.99, None), 50.0);
        assert_eq!(table.kern(5, TopRight, 300.0, None), 150.0);
        assert_eq!(table.kern(5, TopRight, 100000.0, None), 150.0);
        assert_eq!(table.kern(5, TopLeft, -100000.0, None), -100.0);
        assert_eq!(table.kern(5, BottomRight, -51.0, None), -100.0);
        assert_eq!(table.kern(5, BottomRight, -50.0, None), 200.0);
        assert_eq!(table.kern(5, BottomLeft, 0.0, None), 250.0);
        assert_eq!(table.kern(9, BottomLeft, -0.01, None), -200.0);
        assert_eq!(table.kern(9, BottomLeft, 0.0, None), 100.0);
        for glyph in [0, 4, 6, 8, 10, 65535] {
            for corner in MathKernCorner::ALL {
                assert_eq!(table.kern(glyph, corner, 0.0, None), 0.0);
            }
        }
        assert_eq!(table.kern(5, TopRight, f64::NAN, None), 0.0);
    }
}

#[test]
fn missing_malformed_and_truncated_data_falls_back_to_zero() {
    // Coverage/count mismatch, unsupported format, unordered glyphs, invalid offsets,
    // truncated height/value arrays and unordered correction heights.
    for (offset, value) in [
        (GLYPH_INFO + 6, 0), (GLYPH_INFO + 6, 65535),
        (KERN_INFO, 0), (KERN_INFO, 65535), (KERN_INFO + 2, 65535),
        (COVERAGE, 3), (COVERAGE + 2, 3), (COVERAGE + 6, 4),
        (KERN_INFO + 4, 0), (KERN_INFO + 4, 65535), (FIRST_KERN, 65535),
    ] {
        let mut data = bytes(false);
        set(&mut data, offset, value);
        assert_eq!(read(&data).kern(5, TopRight, 300.0, None), 0.0, "offset {offset}, value {value}");
    }
    let mut unordered = bytes(false);
    // Make TR a two-height table with equal transition heights.
    set(&mut unordered, FIRST_KERN, 2);
    set(&mut unordered, FIRST_KERN + 6, 300);
    assert_eq!(read(&unordered).kern(5, TopRight, 300.0, None), 0.0);
    let whole = bytes(false);
    for length in 0..FIRST_KERN + 14 {
        let table = MathTable::new(&whole[..length], 1000.0, None, None);
        assert_eq!(table.map_or(0.0, |t| t.kern(5, TopRight, 300.0, None)), 0.0, "length {length}");
    }
    for (offset, value) in [(COVERAGE + 8, 4), (COVERAGE + 14, 0), (COVERAGE + 10, 4)] {
        let mut data = bytes(true);
        set(&mut data, offset, value);
        assert_eq!(read(&data).kern(5, TopRight, 300.0, None), 0.0);
    }
}

#[test]
fn shared_tables_and_multiple_height_intervals() {
    let mut data = bytes(false);
    // Two corners may share a table without reparsing or discarding it.
    set(&mut data, KERN_INFO + 6, (FIRST_KERN - KERN_INFO) as i32);
    let shared = read(&data);
    assert_eq!(shared.kern(5, TopLeft, 300.0, None), 150.0);
    // Append a distinct table with negative and positive transition heights.
    let table_offset = data.len() - KERN_INFO;
    set(&mut data, KERN_INFO + 4, table_offset as i32);
    for value in [2, -100, 0, 200, 0, -40, 0, 20, 0, 70, 0] {
        data.push((value >> 8) as u8);
        data.push(value as u8);
    }
    let table = read(&data);
    for (height, expected) in [(-101, -40), (-100, 20), (0, 20), (199, 20), (200, 70), (201, 70)] {
        assert_eq!(table.kern(5, TopRight, height as f64, None), expected as f64);
    }
}
