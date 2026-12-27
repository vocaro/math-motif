//! Device and VariationIndex adjustments of MathValueRecords. Records are built from the
//! OpenType formats; expectations are arithmetic. Ported from the table-level tests of
//! `MathAdjustmentTests.swift`, and one of layout with the host's device scale.

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;

mod common;

use math_motif::font::{Face, FontStack};
use math_motif::internals::font::{MathKernCorner::TopRight, MathTable, VariationStore};
use math_motif::layout::{Style, lines};
use math_motif::mathml::parse;

#[derive(Clone, Default)]
struct Fixture {
    bytes: Vec<u8>,
    records: HashMap<String, (usize, usize)>,
}

impl Fixture {
    fn u16(&mut self, values: &[i32]) {
        for &value in values {
            self.bytes.push((value >> 8) as u8);
            self.bytes.push(value as u8);
        }
    }
    fn set(&mut self, offset: usize, value: i32) {
        self.bytes[offset] = (value >> 8) as u8;
        self.bytes[offset + 1] = value as u8;
    }
    fn record(&mut self, name: &str, value: i32, parent: usize) {
        self.records.insert(name.to_string(), (self.bytes.len(), parent));
        self.u16(&[value, 0]);
    }
    fn get(&self, name: &str) -> (usize, usize) {
        self.records[name]
    }
    fn device(&mut self, name: &str, start: i32, values: &[i32], format: i32) {
        let (record, parent) = self.get(name);
        let offset = (self.bytes.len() - parent) as i32;
        self.set(record + 2, offset);
        self.u16(&[start, start + values.len() as i32 - 1, format]);
        let bits = 1 << format;
        let per_word = 16 / bits;
        let mask = (1 << bits) - 1;
        for first in (0..values.len()).step_by(per_word as usize) {
            let mut word = 0;
            for index in 0..per_word as usize {
                if let Some(value) = values.get(first + index) {
                    word |= (value & mask) << (16 - (index as i32 + 1) * bits);
                }
            }
            self.u16(&[word]);
        }
    }
}

fn fixture() -> Fixture {
    let mut f = Fixture::default();
    f.u16(&[1, 0, 10, 224, 0]);
    f.u16(&[70, 50, 1300, 1300]);
    for index in 0..51 {
        let value = match index {
            1 => 250,
            4 => 200,
            5 => 1000,
            7 | 8 => 300,
            10 => 1000,
            13 => 50,
            _ => 0,
        };
        f.record(&format!("constant{index}"), value, 10);
    }
    f.u16(&[60]);
    f.u16(&[8, 28, 0, 48]); // MathGlyphInfo.
    for kind in ["italic", "accent"] {
        let parent = f.bytes.len();
        f.u16(&[12, 2]);
        f.record(&format!("{kind}5"), 0, parent);
        f.record(&format!("{kind}9"), 0, parent);
        f.u16(&[1, 2, 5, 9]);
    }
    let kern_info = f.bytes.len();
    f.u16(&[20, 2]);
    for index in 0..8 {
        f.u16(&[28 + index * 14]);
    }
    f.u16(&[1, 2, 5, 9]);
    for index in 0..8 {
        let parent = f.bytes.len();
        f.u16(&[1]);
        f.record(&format!("height{index}"), 300, parent);
        f.record(&format!("kern{index}a"), 0, parent);
        f.record(&format!("kern{index}b"), 0, parent);
    }
    assert_eq!(kern_info, 272);
    let variants = f.bytes.len() as i32;
    f.set(8, variants);
    f.u16(&[0, 12, 0, 1, 0, 18]); // Variants header, one construction offset.
    f.u16(&[1, 1, 5]); // Coverage.
    f.u16(&[4, 0]); // Construction, assembly offset.
    let assembly = f.bytes.len();
    f.record("assembly", 0, assembly);
    f.u16(&[1, 5, 0, 0, 1000, 1]);
    f
}

fn table(f: &Fixture, scale: Option<f64>) -> MathTable {
    MathTable::new(&f.bytes, 1000.0, None, scale).expect("table reads")
}

#[test]
fn packed_device_signed_values_boundaries_and_opt_in() {
    for (format, values) in [
        (1, vec![-2, -1, 0, 1, -2, 1, 0, -1, 1]),
        (2, vec![-8, -1, 0, 7, -7]),
        (3, vec![-128, -1, 0, 127, -127]),
    ] {
        let mut f = fixture();
        f.device("constant1", 11, &values, format);
        let t = table(&f, Some(2.0));
        for (index, &pixels) in values.iter().enumerate() {
            let size = (11 + index) as f64 / 2.0;
            let points = t.constants_at(size).axis_height * size;
            assert!((points - (size / 4.0 + pixels as f64 / 2.0)).abs() <= 1e-10, "format {format} index {index}");
        }
        for size in [5.0, (11 + values.len()) as f64 / 2.0] {
            assert!((t.constants_at(size).axis_height - 0.25).abs() <= 1e-10);
        }
        assert_eq!(table(&f, None).constants_at(6.0).axis_height, 0.25);
    }
    let mut f = fixture();
    f.device("constant1", 20, &[2], 3);
    let t = table(&f, Some(1.0));
    assert_eq!(t.constants_at(19.49).axis_height, 0.25);
    assert!((t.constants_at(19.5).axis_height * 19.5 - (19.5 / 4.0 + 2.0)).abs() <= 1e-10);
    assert!((t.constants_at(20.49).axis_height * 20.49 - (20.49 / 4.0 + 2.0)).abs() <= 1e-10);
    assert_eq!(t.constants_at(20.5).axis_height, 0.25);
}

#[test]
fn every_relevant_record_uses_its_own_parent_and_font_size() {
    let mut f = fixture();
    for name in ["constant1", "italic5", "accent5", "height0", "kern0a", "kern0b", "assembly"] {
        f.device(name, 20, &[-2], 3);
    }
    let t = table(&f, Some(2.0));
    // 20 PPEM = 10 points at 2x; -2 pixels = -1 point = -100 design units.
    assert!((t.constants_at(10.0).axis_height - 0.15).abs() <= 1e-10);
    assert_eq!(t.italics_correction(5, Some(10.0)), Some(-100.0));
    assert_eq!(t.top_accent_attachment(5, Some(10.0)), Some(-100.0));
    assert_eq!(t.kern(5, TopRight, 199.0, Some(10.0)), -100.0);
    assert_eq!(t.kern(5, TopRight, 200.0, Some(10.0)), -100.0);
    assert_eq!(t.construction(5, true, Some(10.0)).unwrap().assembly_italics_correction, -100.0);
    assert_eq!(t.italics_correction(5, Some(20.0)), Some(0.0));
    assert_eq!(t.italics_correction(7, Some(10.0)), None);
    assert_eq!(t.kern(7, TopRight, 0.0, Some(10.0)), 0.0);
    // Distinct values prove the corrected boundary, independently of the two kern deltas.
    let record = f.get("kern0b").0;
    f.set(record, 100);
    let boundary = table(&f, Some(2.0));
    assert_eq!(boundary.kern(5, TopRight, 199.99, Some(10.0)), -100.0);
    assert_eq!(boundary.kern(5, TopRight, 200.0, Some(10.0)), 0.0);
}

/// GDEF 1.3, a format 1 store, one positive region and delta rows.
fn gdef(rows: &[i32]) -> Vec<u8> {
    let mut g = Fixture::default();
    g.u16(&[1, 3, 0, 0, 0, 0, 0, 0, 18]);
    g.u16(&[1, 0, 12, 1, 0, 22]);
    g.u16(&[1, 1, 0, 16384, 16384]);
    g.u16(&[rows.len() as i32, 1, 1, 0]);
    g.u16(rows);
    g.bytes
}

#[test]
fn variation_index_applies_to_all_records_at_default_and_selected_coordinates() {
    for coordinate in [0.0, 0.5, 1.0] {
        let store = || VariationStore::new(&gdef(&[100, -50]), &[coordinate]).unwrap();
        let mut f = fixture();
        for name in ["constant1", "italic5", "accent5", "height0", "kern0a", "kern0b", "assembly"] {
            let (record, parent) = f.get(name);
            let offset = (f.bytes.len() - parent) as i32;
            f.set(record + 2, offset);
            f.u16(&[0, if name == "italic5" { 1 } else { 0 }, 0x8000]);
        }
        let record = f.get("kern0b").0;
        f.set(record, 100);
        let t = MathTable::new(&f.bytes, 1000.0, Some(store()), Some(2.0)).unwrap();
        let delta = coordinate * 100.0;
        assert!((t.constants().axis_height - (250.0 + delta) / 1000.0).abs() <= 1e-10);
        assert!((t.constants_at(10.0).axis_height - (250.0 + delta) / 1000.0).abs() <= 1e-10);
        assert_eq!(t.italics_correction(5, Some(10.0)), Some(-coordinate * 50.0));
        assert_eq!(t.top_accent_attachment(5, Some(10.0)), Some(delta));
        assert_eq!(t.construction(5, true, Some(10.0)).unwrap().assembly_italics_correction, delta);
        assert_eq!(t.kern(5, TopRight, 300.0 + delta - 0.01, Some(10.0)), delta);
        assert_eq!(t.kern(5, TopRight, 300.0 + delta, Some(10.0)), 100.0 + delta);
        let mut invalid = f.clone();
        let (record, parent) = invalid.get("constant1");
        let adjustment = parent + u16::from_be_bytes([invalid.bytes[record + 2], invalid.bytes[record + 3]]) as usize;
        invalid.set(adjustment + 2, 2); // Missing inner delta row.
        let unadjusted = MathTable::new(&invalid.bytes, 1000.0, Some(store()), None).unwrap();
        assert_eq!(unadjusted.constants().axis_height, 0.25);
    }
}

#[test]
fn invalid_corrected_kern_height_order_retains_ordered_boundaries() {
    let mut f = fixture();
    let parent = f.bytes.len();
    f.set(272 + 4, (parent - 272) as i32); // Base top-right table now has two heights.
    f.u16(&[2]);
    f.record("newHeight0", 100, parent);
    f.record("newHeight1", 200, parent);
    f.u16(&[10, 0, 20, 0, 30, 0]);
    f.device("newHeight0", 20, &[8], 3); // +400 design units makes heights 500, 200.
    let t = table(&f, Some(1.0));
    assert_eq!(t.kern(5, TopRight, 99.0, Some(20.0)), 10.0);
    assert_eq!(t.kern(5, TopRight, 100.0, Some(20.0)), 20.0);
    assert_eq!(t.kern(5, TopRight, 200.0, Some(20.0)), 30.0);
}

#[test]
fn large_device_kern_table_retains_selected_variation_without_unbounded_size_decoding() {
    let store = VariationStore::new(&gdef(&[100]), &[1.0]).unwrap();
    let mut f = fixture();
    let parent = f.bytes.len();
    f.set(272 + 4, (parent - 272) as i32);
    f.u16(&[1025]);
    for height in 0..1025 {
        f.u16(&[height, 0]);
    }
    f.record("largeDeviceValue", 20, parent);
    f.record("largeVariationValue", 20, parent);
    for _ in 2..=1025 {
        f.u16(&[20, 0]);
    }
    f.device("largeDeviceValue", 20, &[-2], 3);
    let (record, _) = f.get("largeVariationValue");
    let offset = (f.bytes.len() - parent) as i32;
    f.set(record + 2, offset);
    f.u16(&[0, 0, 0x8000]);
    let t = MathTable::new(&f.bytes, 1000.0, Some(store), Some(1.0)).unwrap();
    // Oversized corner tables omit device -2px but retain variation +100 design units.
    for size in [20.0, 20.1, 20.2, 20.3, 20.4] {
        assert_eq!(t.kern(5, TopRight, -1.0, Some(size)), 20.0);
        assert_eq!(t.kern(5, TopRight, 0.0, Some(size)), 120.0);
    }
}

#[test]
fn malformed_adjustments_retain_unadjusted_values() {
    let mut f = fixture();
    f.device("constant1", 20, &[-2], 3);
    let adjustment = f.bytes.len() - 8;
    let record = f.get("constant1").0;
    for (offset, value) in [(adjustment, 21), (adjustment + 4, 4), (record + 2, 65535)] {
        let mut bad = f.clone();
        bad.set(offset, value);
        assert_eq!(table(&bad, Some(1.0)).constants_at(20.0).axis_height, 0.25, "offset {offset}");
    }
    for length in adjustment..f.bytes.len() {
        let t = MathTable::new(&f.bytes[..length], 1000.0, None, Some(1.0)).unwrap();
        assert_eq!(t.constants_at(20.0).axis_height, 0.25, "length {length}");
    }
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY, 1.0 / 128.0, 128.0] {
        let t = table(&f, Some(scale));
        assert_eq!(t.device_scale(), None);
        assert_eq!(t.constants_at(20.0).axis_height, 0.25);
    }
    assert_eq!(MathTable::new(&f.bytes, f64::INFINITY, None, None).unwrap().units_per_em(), 1000.0);
}

#[test]
fn sizes_across_a_ppem_boundary_stay_distinct() {
    let mut f = fixture();
    f.device("constant1", 21, &[1], 3);
    let t = table(&f, Some(1.0));
    assert!((t.constants_at(20.499).axis_height * 20.499 - 20.499 / 4.0).abs() <= 1e-10);
    assert!((t.constants_at(20.501).axis_height * 20.501 - (20.501 / 4.0 + 1.0)).abs() <= 1e-10);
}

#[test]
fn concurrent_size_caches_and_corner_queries_stay_deterministic() {
    let mut f = fixture();
    f.device("constant1", 10, &[1; 11], 3);
    f.device("kern0a", 10, &[-1; 11], 3);
    f.device("kern0b", 10, &[-1; 11], 3);
    let t = Arc::new(table(&f, Some(2.0)));
    let workers: Vec<_> = (0..256)
        .map(|index| {
            let t = Arc::clone(&t);
            thread::spawn(move || {
                let size = (10 + index % 11) as f64 / 2.0;
                (size, t.constants_at(size).axis_height, t.kern(5, TopRight, 200.0, Some(size)))
            })
        })
        .collect();
    for worker in workers {
        let (size, axis, kern) = worker.join().unwrap();
        assert!((axis * size - (size / 4.0 + 0.5)).abs() <= 1e-10);
        assert!((kern * size / 1000.0 - (-0.5)).abs() <= 1e-10);
    }
}

/// The bidirectional test font with `math` for its MATH table.
fn font_with(math: &[u8]) -> Arc<Face> {
    let path = common::repository().join("tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf");
    let source = std::fs::read(path).unwrap();
    let long = |at: usize| u32::from_be_bytes(source[at..at + 4].try_into().unwrap()) as usize;
    let count = u16::from_be_bytes([source[4], source[5]]) as usize;
    let mut tables: Vec<(&[u8], &[u8])> =
        (0..count).map(|index| 12 + index * 16).map(|at| (&source[at..at + 4], &source[long(at + 8)..long(at + 8) + long(at + 12)])).filter(|table| table.0 != b"MATH").collect();
    tables.push((b"MATH", math));
    tables.sort();
    let mut font = source[..4].to_vec();
    font.extend((tables.len() as u16).to_be_bytes());
    font.extend([0; 6]);
    let mut offset = 12 + tables.len() * 16;
    for (tag, data) in &tables {
        font.extend(*tag);
        font.extend([0; 4]);
        font.extend((offset as u32).to_be_bytes());
        font.extend((data.len() as u32).to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        font.extend(*data);
        font.resize(font.len().next_multiple_of(4), 0);
    }
    Arc::new(Face::new(font.into(), 0, &[]).expect("font reads"))
}

/// Layout corrects the axis, a quarter of an em, by two pixels at 40 per em and no other size.
#[test]
fn layout_takes_the_hosts_device_scale() {
    let mut f = fixture();
    f.device("constant1", 40, &[2], 3);
    let fonts = FontStack::new(font_with(&f.bytes));
    let node = parse(b"<math><mfrac><mi>A</mi><mi>B</mi></mfrac></math>").unwrap();
    let axis = |size: f64, device_scale: Option<f64>| {
        let mut style = Style::new(size);
        style.device_scale = device_scale;
        lines(&node, &fonts, &style, f64::INFINITY, None).unwrap().axis_height
    };
    assert_eq!(axis(20.0, None), 5.0);
    assert!((axis(20.0, Some(2.0)) - 6.0).abs() < 1e-9, "two pixels are a point");
    assert!((axis(40.0, Some(1.0)) - 12.0).abs() < 1e-9);
    for scale in [1.0, 0.0, -2.0, 65.0, f64::NAN, f64::INFINITY] {
        assert_eq!(axis(20.0, Some(scale)), 5.0, "{scale}");
    }
}
