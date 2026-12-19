//! GDEF variation deltas and fvar/avar coordinates for MATH values. Ported from the synthetic
//! tests of `MathVariationTests.swift`; the CoreText instance test stays with the Swift wrapper.

use mathml_motif::font::{VariationStore, normalized_coordinates};
use read_fonts::types::Tag;

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u16(&mut self, value: i64) {
        self.0.push((value >> 8) as u8);
        self.0.push(value as u8);
    }
    fn u32(&mut self, value: i64) {
        self.u16(value >> 16);
        self.u16(value);
    }
    fn fixed(&mut self, value: i64) {
        self.u32(value * 65_536);
    }
}

/// One data subtable: first columns use int16; the remainder use int8.
fn gdef(regions: &[&[(i64, i64, i64)]], rows: &[&[i64]], word_count: i64, indices: Option<&[i64]>) -> Vec<u8> {
    let all: Vec<i64> = (0..regions.len() as i64).collect();
    let columns = indices.unwrap_or(&all);
    let mut region_data = Bytes::default();
    region_data.u16(regions.first().map_or(1, |r| r.len() as i64));
    region_data.u16(regions.len() as i64);
    for region in regions {
        for &(start, peak, end) in *region {
            region_data.u16(start);
            region_data.u16(peak);
            region_data.u16(end);
        }
    }
    let mut item_data = Bytes::default();
    item_data.u16(rows.len() as i64);
    item_data.u16(word_count);
    item_data.u16(columns.len() as i64);
    for &index in columns {
        item_data.u16(index);
    }
    for row in rows {
        for (column, &delta) in row.iter().enumerate() {
            if (column as i64) < word_count {
                item_data.u16(delta);
            } else {
                item_data.0.push(delta as u8);
            }
        }
    }
    let mut data = Bytes::default();
    data.u16(1);
    data.u16(3);
    for _ in 0..5 {
        data.u16(0);
    }
    data.u32(18);
    data.u16(1);
    data.u32(12);
    data.u16(1);
    data.u32(12 + region_data.0.len() as i64);
    data.0.extend(region_data.0);
    data.0.extend(item_data.0);
    data.0
}

fn overwrite(bytes: &[u8], offset: usize, value: i64) -> Vec<u8> {
    let mut result = bytes.to_vec();
    result[offset] = (value >> 8) as u8;
    result[offset + 1] = value as u8;
    result
}

fn close(value: Option<f64>, expected: f64) -> bool {
    value.is_some_and(|v| (v - expected).abs() <= 0.000_001)
}

#[test]
fn signed_deltas_multiple_regions_and_rows() {
    let data = gdef(
        &[&[(0, 16_384, 16_384)], &[(-16_384, -16_384, 0)], &[(0, 0, 0)]],
        &[&[300, -120, -8], &[-240, 110, 12]],
        1,
        None,
    );
    let positive = VariationStore::new(&data, &[0.5]).unwrap();
    assert!(close(positive.delta(0, 0), 142.0));
    assert!(close(positive.delta(0, 1), -108.0));
    let negative = VariationStore::new(&data, &[-0.5]).unwrap();
    assert!(close(negative.delta(0, 0), -68.0));
    let default_instance = VariationStore::new(&data, &[0.0]).unwrap();
    assert_eq!(default_instance.delta(0, 0), Some(-8.0));
    assert_eq!(positive.delta(0xFFFF, 0xFFFF), Some(0.0));
    for (outer, inner) in [(usize::MAX, 0), (1, 0), (0, usize::MAX), (0, 2), (usize::MAX, usize::MAX)] {
        assert_eq!(positive.delta(outer, inner), None);
    }
}

#[test]
fn intermediate_region_multiplies_axis_scalars_and_honors_column_indices() {
    let data = gdef(
        &[&[(0, 8192, 16_384), (-16_384, -8192, 0)], &[(0, 0, 0), (0, 0, 0)]],
        &[&[-10, 400]],
        2,
        Some(&[1, 0]),
    );
    for coordinates in [[0.25, -0.25], [0.75, -0.75]] {
        let store = VariationStore::new(&data, &coordinates).unwrap();
        assert!(close(store.delta(0, 0), 90.0));
    }
    let outside = VariationStore::new(&data, &[0.5, 0.5]).unwrap();
    assert_eq!(outside.delta(0, 0), Some(-10.0));
}

#[test]
fn invalid_axis_regions_are_ignored_as_specified() {
    for region in [[(8192, 4096, 16_384)], [(-16_384, 8192, 16_384)], [(-16_384, 0, 16_384)]] {
        let data = gdef(&[&region], &[&[123]], 1, None);
        let store = VariationStore::new(&data, &[-0.5]).unwrap();
        assert_eq!(store.delta(0, 0), Some(123.0));
    }
}

#[test]
fn malformed_stores_and_every_truncation_are_safe() {
    let data = gdef(&[&[(0, 16_384, 16_384)]], &[&[200]], 1, None);
    for length in 0..data.len() {
        assert!(VariationStore::new(&data[..length], &[0.5]).is_none(), "length {length}");
    }
    let too_many = vec![0.0; 65];
    for coordinates in [&[][..], &[0.0, 0.0], &[f64::NAN], &[f64::INFINITY], &[1.1], &too_many] {
        assert!(VariationStore::new(&data, coordinates).is_none());
    }
    // GDEF version, variation format, region count/coordinates, word count and region index.
    for (offset, value) in [(2, 2), (18, 2), (32, 4097), (36, 16_385), (42, 0x8001), (42, 2), (46, 1)] {
        assert!(VariationStore::new(&overwrite(&data, offset, value), &[0.5]).is_none(), "offset {offset}");
    }
    let mut no_data = data.clone();
    no_data[26..30].fill(0);
    let store = VariationStore::new(&no_data, &[0.5]).expect("a null data offset is allowed");
    assert_eq!(store.delta(0, 0), None);
}

const WEIGHT: Tag = Tag::new(b"wght");
const WIDTH: Tag = Tag::new(b"wdth");

fn fvar() -> Vec<u8> {
    let mut data = Bytes::default();
    for value in [1, 0, 16, 2, 2, 20, 0, 12] {
        data.u16(value);
    }
    for (tag, minimum, default, maximum) in [(WIDTH, 50, 100, 200), (WEIGHT, 100, 400, 900)] {
        data.u32(u32::from_be_bytes(tag.to_be_bytes()) as i64);
        data.fixed(minimum);
        data.fixed(default);
        data.fixed(maximum);
        data.u16(0);
        data.u16(256);
    }
    data.0
}

fn avar() -> Vec<u8> {
    let mut data = Bytes::default();
    for value in [1, 0, 0, 2] {
        data.u16(value);
    }
    let maps: [&[(i64, i64)]; 2] = [
        &[(-16_384, -16_384), (0, 0), (8192, 12_288), (16_384, 16_384)],
        &[(-16_384, -16_384), (0, 0), (16_384, 16_384)],
    ];
    for pairs in maps {
        data.u16(pairs.len() as i64);
        for &(from, to) in pairs {
            data.u16(from);
            data.u16(to);
        }
    }
    data.0
}

#[test]
fn coordinates_use_fvar_order_and_selected_instance_and_clamp() {
    let parsed = normalized_coordinates(&fvar(), None, &[(WEIGHT, 650.0), (WIDTH, 75.0)]).unwrap();
    assert_eq!(parsed, [-0.5, 0.5]);
    assert_eq!(normalized_coordinates(&fvar(), None, &[]).unwrap(), [0.0, 0.0]);
    assert_eq!(normalized_coordinates(&fvar(), None, &[(WEIGHT, 10_000.0), (WIDTH, -100.0)]).unwrap(), [-1.0, 1.0]);
    assert!(normalized_coordinates(&fvar(), None, &[(WEIGHT, f64::NAN)]).is_none());
}

#[test]
fn avar_piecewise_interpolation_and_missing_anchors() {
    let mapped = normalized_coordinates(&fvar(), Some(&avar()), &[(WIDTH, 125.0), (WEIGHT, 650.0)]).unwrap();
    assert_eq!(mapped, [0.375, 0.5]);
    let missing_anchor = overwrite(&avar(), 22, 15_000);
    assert!(normalized_coordinates(&fvar(), Some(&missing_anchor), &[(WIDTH, 125.0)]).is_none());
}

#[test]
fn malformed_coordinate_tables_and_every_truncation_are_safe() {
    let axes = fvar();
    for length in 0..axes.len() {
        assert!(normalized_coordinates(&axes[..length], None, &[]).is_none(), "fvar length {length}");
    }
    let mapping = avar();
    for length in 0..mapping.len() {
        assert!(normalized_coordinates(&axes, Some(&mapping[..length]), &[]).is_none(), "avar length {length}");
    }
    assert!(normalized_coordinates(&axes, Some(&overwrite(&mapping, 0, 2)), &[]).is_none());
    assert!(normalized_coordinates(&axes, Some(&overwrite(&mapping, 6, 1)), &[]).is_none());
    assert!(normalized_coordinates(&overwrite(&axes, 8, 65), None, &[]).is_none());
}
