//! The OpenType `MATH` table, read with read-fonts and the engine's adjustment policy.
//!
//! read-fonts parses the table. This module adds what the layout engine needs on top:
//!
//! - Values in ems or design units as `f64`, with `MathConstants::FALLBACK` for fonts without
//!   a usable table.
//! - Device corrections only when the caller opts in with a device scale (output pixels per
//!   point). Pixels convert back to design units at the actual size; ppem rounds half up.
//! - `VariationIndex` deltas from the GDEF store, which read-fonts leaves to the caller.
//! - MathKernInfo validation and height ordering, and caps on variants and parts, so a
//!   malformed or hostile table yields missing data, not wrong data or unbounded work.
//! - Cambria Math's swapped minimum heights are swapped back, as HarfBuzz does.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use read_fonts::tables::layout::{CoverageTable, DeltaFormat, DeviceOrVariationIndex};
use read_fonts::tables::math::{
    GlyphAssembly, Math, MathConstants as RawConstants, MathGlyphInfo, MathKern as RawKern,
    MathValueRecord, PartFlags, StretchAxis,
};
use read_fonts::types::GlyphId;
use read_fonts::{FontData, FontRead, Offset};

use super::constants::MathConstants;
use super::variation::VariationStore;

/// A glyph's corner, in the order of the offsets in a MathKernInfoRecord.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MathKernCorner {
    /// The top right corner, where a superscript goes.
    TopRight = 0,
    /// The top left corner, where a prescript above the base goes.
    TopLeft = 1,
    /// The bottom right corner, where a subscript goes.
    BottomRight = 2,
    /// The bottom left corner, where a prescript below the base goes.
    BottomLeft = 3,
}

#[cfg(feature = "internals")]
impl MathKernCorner {
    /// The four corners, in that order.
    pub const ALL: [MathKernCorner; 4] =
        [Self::TopRight, Self::TopLeft, Self::BottomRight, Self::BottomLeft];
}

/// One piece of a glyph assembly, in design units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    /// The glyph that draws the piece.
    pub glyph: u16,
    /// How much of the piece's start, its bottom or left end, may overlap the piece before it.
    pub start_connector: f64,
    /// How much of the piece's end, its top or right end, may overlap the piece after it.
    pub end_connector: f64,
    /// The piece's whole size along the stretch axis.
    pub full_advance: f64,
    /// Whether the piece may be repeated, or left out, to reach a size.
    pub is_extender: bool,
}

/// A pre-made size variant: its size along the stretch axis, in design units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Variant {
    /// The glyph of this size.
    pub glyph: u16,
    /// The glyph's size along the stretch axis.
    pub advance: f64,
}

/// How a glyph stretches along one axis.
#[derive(Clone, PartialEq, Debug)]
pub struct GlyphConstruction {
    /// Smallest first.
    pub variants: Vec<Variant>,
    /// Bottom to top or left to right; empty when there is no assembly.
    pub parts: Vec<Part>,
    /// The italics correction of the assembled glyph, in design units.
    pub assembly_italics_correction: f64,
}

/// The most variants read from one construction.
const MAX_VARIANTS: usize = 64;
/// The most parts read from one construction.
const MAX_PARTS: usize = 32;
/// Corner tables with more heights keep only their variation corrections, without
/// per-size device decoding.
const MAX_DEVICE_KERN_HEIGHTS: usize = 1024;
/// Per-size device decodings retained for one corner table.
const KERN_SIZE_CACHE: usize = 4;

/// Whether Device corrections apply at `scale` output pixels per point.
pub(crate) fn is_device_scale(scale: f64) -> bool {
    (1.0 / 64.0..=64.0).contains(&scale)
}

/// A MATH table read from its bytes. Every read is checked, so a malformed table yields
/// missing data rather than a crash.
pub struct MathTable {
    bytes: Vec<u8>,
    units_per_em: f64,
    constants: MathConstants,
    swapped_min_heights: bool,
    kerns: HashMap<u16, [Option<usize>; 4]>,
    kern_tables: HashMap<usize, KernTable>,
    variation: Option<VariationStore>,
    device_scale: Option<f64>,
}

impl MathTable {
    /// Reads a MATH table. `units_per_em` that is not finite and positive is read as 1000.
    /// `device_scale`, output pixels per point from 1/64 through 64, opts into Device
    /// corrections; other values are ignored. Returns `None` unless the table is version 1
    /// with a complete MathConstants subtable.
    pub fn new(
        data: &[u8],
        units_per_em: f64,
        variation: Option<VariationStore>,
        device_scale: Option<f64>,
    ) -> Option<Self> {
        let units_per_em =
            if units_per_em.is_finite() && units_per_em > 0.0 { units_per_em } else { 1000.0 };
        let device_scale = device_scale.filter(|&scale| is_device_scale(scale));
        let math = Math::read(FontData::new(data)).ok()?;
        if math.version().major != 1 {
            return None;
        }
        let raw = math.math_constants().ok()?;
        let mut table = Self {
            bytes: data.to_vec(),
            units_per_em,
            constants: MathConstants::FALLBACK,
            swapped_min_heights: math.has_swapped_min_heights(),
            kerns: HashMap::new(),
            kern_tables: HashMap::new(),
            variation,
            device_scale,
        };
        table.constants = table.read_constants(&raw, None);
        if let Some(kern_info) = table.kern_info_offset(&math) {
            table.read_kerns(kern_info);
        }
        Some(table)
    }

    /// The design units in an em that the table was read with.
    #[cfg(feature = "internals")]
    pub fn units_per_em(&self) -> f64 {
        self.units_per_em
    }

    /// The output pixels per point that Device corrections apply at, or `None` when they are
    /// ignored.
    #[cfg(any(test, feature = "internals"))]
    pub fn device_scale(&self) -> Option<f64> {
        self.device_scale
    }

    /// The constants with variation corrections and no device corrections.
    pub fn constants(&self) -> &MathConstants {
        &self.constants
    }

    /// The constants at a font size in points, with device corrections when opted in.
    pub fn constants_at(&self, size: f64) -> MathConstants {
        // Without a device scale no value depends on the size, and layout asks for them many times an element.
        if self.device_scale.is_none() {
            return self.constants;
        }
        let Ok(math) = self.math() else { return self.constants };
        match math.math_constants() {
            Ok(raw) => self.read_constants(&raw, Some(size)),
            Err(_) => self.constants,
        }
    }

    fn math(&self) -> Result<Math<'_>, read_fonts::ReadError> {
        Math::read(FontData::new(&self.bytes))
    }

    fn read_constants(&self, raw: &RawConstants, size: Option<f64>) -> MathConstants {
        let units = self.units_per_em;
        let data = raw.offset_data();
        let value = |record: &MathValueRecord| self.resolve(record, data, size) / units;
        let mut c = MathConstants::FALLBACK;
        c.script_percent_scale_down = raw.script_percent_scale_down() as f64;
        c.script_script_percent_scale_down = raw.script_script_percent_scale_down() as f64;
        let (delimited, display) = (
            raw.delimited_sub_formula_min_height().to_u16() as f64 / units,
            raw.display_operator_min_height().to_u16() as f64 / units,
        );
        (c.delimited_sub_formula_min_height, c.display_operator_min_height) =
            if self.swapped_min_heights { (display, delimited) } else { (delimited, display) };
        c.math_leading = value(raw.math_leading());
        c.axis_height = value(raw.axis_height());
        c.accent_base_height = value(raw.accent_base_height());
        c.flattened_accent_base_height = value(raw.flattened_accent_base_height());
        c.subscript_shift_down = value(raw.subscript_shift_down());
        c.subscript_top_max = value(raw.subscript_top_max());
        c.subscript_baseline_drop_min = value(raw.subscript_baseline_drop_min());
        c.superscript_shift_up = value(raw.superscript_shift_up());
        c.superscript_shift_up_cramped = value(raw.superscript_shift_up_cramped());
        c.superscript_bottom_min = value(raw.superscript_bottom_min());
        c.superscript_baseline_drop_max = value(raw.superscript_baseline_drop_max());
        c.sub_superscript_gap_min = value(raw.sub_superscript_gap_min());
        c.superscript_bottom_max_with_subscript = value(raw.superscript_bottom_max_with_subscript());
        c.space_after_script = value(raw.space_after_script());
        c.upper_limit_gap_min = value(raw.upper_limit_gap_min());
        c.upper_limit_baseline_rise_min = value(raw.upper_limit_baseline_rise_min());
        c.lower_limit_gap_min = value(raw.lower_limit_gap_min());
        c.lower_limit_baseline_drop_min = value(raw.lower_limit_baseline_drop_min());
        c.stack_top_shift_up = value(raw.stack_top_shift_up());
        c.stack_top_display_style_shift_up = value(raw.stack_top_display_style_shift_up());
        c.stack_bottom_shift_down = value(raw.stack_bottom_shift_down());
        c.stack_bottom_display_style_shift_down = value(raw.stack_bottom_display_style_shift_down());
        c.stack_gap_min = value(raw.stack_gap_min());
        c.stack_display_style_gap_min = value(raw.stack_display_style_gap_min());
        c.stretch_stack_top_shift_up = value(raw.stretch_stack_top_shift_up());
        c.stretch_stack_bottom_shift_down = value(raw.stretch_stack_bottom_shift_down());
        c.stretch_stack_gap_above_min = value(raw.stretch_stack_gap_above_min());
        c.stretch_stack_gap_below_min = value(raw.stretch_stack_gap_below_min());
        c.fraction_numerator_shift_up = value(raw.fraction_numerator_shift_up());
        c.fraction_numerator_display_style_shift_up =
            value(raw.fraction_numerator_display_style_shift_up());
        c.fraction_denominator_shift_down = value(raw.fraction_denominator_shift_down());
        c.fraction_denominator_display_style_shift_down =
            value(raw.fraction_denominator_display_style_shift_down());
        c.fraction_numerator_gap_min = value(raw.fraction_numerator_gap_min());
        c.fraction_num_display_style_gap_min = value(raw.fraction_num_display_style_gap_min());
        c.fraction_rule_thickness = value(raw.fraction_rule_thickness());
        c.fraction_denominator_gap_min = value(raw.fraction_denominator_gap_min());
        c.fraction_denom_display_style_gap_min = value(raw.fraction_denom_display_style_gap_min());
        c.skewed_fraction_horizontal_gap = value(raw.skewed_fraction_horizontal_gap());
        c.skewed_fraction_vertical_gap = value(raw.skewed_fraction_vertical_gap());
        c.overbar_vertical_gap = value(raw.overbar_vertical_gap());
        c.overbar_rule_thickness = value(raw.overbar_rule_thickness());
        c.overbar_extra_ascender = value(raw.overbar_extra_ascender());
        c.underbar_vertical_gap = value(raw.underbar_vertical_gap());
        c.underbar_rule_thickness = value(raw.underbar_rule_thickness());
        c.underbar_extra_descender = value(raw.underbar_extra_descender());
        c.radical_vertical_gap = value(raw.radical_vertical_gap());
        c.radical_display_style_vertical_gap = value(raw.radical_display_style_vertical_gap());
        c.radical_rule_thickness = value(raw.radical_rule_thickness());
        c.radical_extra_ascender = value(raw.radical_extra_ascender());
        c.radical_kern_before_degree = value(raw.radical_kern_before_degree());
        c.radical_kern_after_degree = value(raw.radical_kern_after_degree());
        c.radical_degree_bottom_raise_percent = raw.radical_degree_bottom_raise_percent() as f64;
        if c.script_percent_scale_down <= 0.0 || c.script_percent_scale_down > 100.0 {
            c.script_percent_scale_down = 70.0;
        }
        if c.script_script_percent_scale_down <= 0.0 || c.script_script_percent_scale_down > 100.0 {
            c.script_script_percent_scale_down = 50.0;
        }
        c
    }

    /// A MathValueRecord in design units. `parent` is the data of the table the record was
    /// read from, since its device offset is measured from there.
    ///
    /// A VariationIndex adds its GDEF delta. A Device table applies only with a device scale
    /// and a size: its whole pixels convert back to design units at that size.
    fn resolve(&self, record: &MathValueRecord, parent: FontData, size: Option<f64>) -> f64 {
        let base = record.value().to_i16() as f64;
        let Some(Ok(adjustment)) = record.device(parent) else { return base };
        match adjustment {
            DeviceOrVariationIndex::VariationIndex(index) => {
                let delta = self.variation.as_ref().and_then(|store| {
                    store.delta(
                        index.delta_set_outer_index() as usize,
                        index.delta_set_inner_index() as usize,
                    )
                });
                base + delta.unwrap_or(0.0)
            }
            DeviceOrVariationIndex::Device(device) => {
                let (Some(scale), Some(size)) = (self.device_scale, size) else { return base };
                if !size.is_finite() || size <= 0.0 {
                    return base;
                }
                if !matches!(
                    device.delta_format(),
                    DeltaFormat::Local2BitDeltas | DeltaFormat::Local4BitDeltas | DeltaFormat::Local8BitDeltas
                ) || device.start_size() > device.end_size()
                {
                    return base;
                }
                // Rounds half away from zero, which is half up for a positive size.
                let ppem = (size * scale).round();
                if !(1.0..=65535.0).contains(&ppem) {
                    return base;
                }
                let pixels = device.delta_for_ppem(ppem as u16) as f64;
                let adjusted = base + pixels * self.units_per_em / (size * scale);
                if adjusted.is_finite() { adjusted } else { base }
            }
        }
    }

    fn glyph_info(&self) -> Option<MathGlyphInfo<'_>> {
        self.math().ok()?.math_glyph_info().ok()
    }

    fn glyph_value(
        &self,
        coverage: Result<CoverageTable, read_fonts::ReadError>,
        records: &[MathValueRecord],
        parent: FontData,
        glyph: u16,
        size: Option<f64>,
    ) -> Option<f64> {
        let index = coverage.ok()?.get(GlyphId::new(glyph as u32))? as usize;
        Some(self.resolve(records.get(index)?, parent, size))
    }

    /// The italics correction of a glyph in design units, if the font gives one.
    pub fn italics_correction(&self, glyph: u16, size: Option<f64>) -> Option<f64> {
        let info = self.glyph_info()?.math_italics_correction_info()?.ok()?;
        self.glyph_value(info.coverage(), info.italics_correction(), info.offset_data(), glyph, size)
    }

    /// The top accent attachment of a glyph in design units, if the font gives one.
    pub fn top_accent_attachment(&self, glyph: u16, size: Option<f64>) -> Option<f64> {
        let info = self.glyph_info()?.math_top_accent_attachment()?.ok()?;
        self.glyph_value(info.top_accent_coverage(), info.top_accent_attachment(), info.offset_data(), glyph, size)
    }

    /// Whether the font marks a glyph as an extended shape.
    #[cfg(feature = "internals")]
    pub fn is_extended_shape(&self, glyph: u16) -> bool {
        self.glyph_info()
            .and_then(|info| info.extended_shape_coverage()?.ok())
            .is_some_and(|coverage| coverage.get(GlyphId::new(glyph as u32)).is_some())
    }

    /// The minimum overlap of connecting parts in design units; zero without MathVariants.
    pub fn min_connector_overlap(&self) -> f64 {
        self.math()
            .ok()
            .and_then(|math| math.math_variants().ok())
            .map_or(0.0, |variants| variants.min_connector_overlap().to_u16() as f64)
    }

    /// The vertical or horizontal construction of a glyph, if the font has one.
    pub fn construction(&self, glyph: u16, vertical: bool, size: Option<f64>) -> Option<GlyphConstruction> {
        let variants = self.math().ok()?.math_variants().ok()?;
        let axis = if vertical { StretchAxis::Vertical } else { StretchAxis::Horizontal };
        let construction = variants.glyph_construction(GlyphId::new(glyph as u32), axis)?;
        let mut result = GlyphConstruction {
            variants: construction
                .math_glyph_variant_records()
                .iter()
                .take(MAX_VARIANTS)
                .map(|record| Variant {
                    glyph: record.variant_glyph().to_u16(),
                    advance: record.advance_measurement().to_u16() as f64,
                })
                .collect(),
            parts: Vec::new(),
            assembly_italics_correction: 0.0,
        };
        if let Some(Ok(assembly)) = construction.glyph_assembly() {
            result.assembly_italics_correction = self.assembly_italics(&assembly, size);
            result.parts = assembly
                .part_records()
                .iter()
                .take(MAX_PARTS)
                .map(|part| Part {
                    glyph: part.glyph_id().to_u16(),
                    start_connector: part.start_connector_length().to_u16() as f64,
                    end_connector: part.end_connector_length().to_u16() as f64,
                    full_advance: part.full_advance().to_u16() as f64,
                    is_extender: part.part_flags().contains(PartFlags::EXTENDER_FLAG),
                })
                .collect();
        }
        (!result.variants.is_empty() || !result.parts.is_empty()).then_some(result)
    }

    fn assembly_italics(&self, assembly: &GlyphAssembly, size: Option<f64>) -> f64 {
        self.resolve(assembly.italics_correction(), assembly.offset_data(), size)
    }

    /// The height-dependent kern at one corner of a glyph, in design units. Missing or
    /// malformed data is zero, as is a height that is not finite.
    pub fn kern(&self, glyph: u16, corner: MathKernCorner, height: f64, size: Option<f64>) -> f64 {
        if !height.is_finite() {
            return 0.0;
        }
        let Some(offset) = self.kerns.get(&glyph).and_then(|corners| corners[corner as usize]) else {
            return 0.0;
        };
        let Some(table) = self.kern_tables.get(&offset) else { return 0.0 };
        match size {
            Some(size) if size.is_finite() && size > 0.0 && self.device_scale.is_some() => {
                table.adjusted_value(height, size, |at| self.kern_records(offset, Some(at)))
            }
            _ => table.value(height),
        }
    }

    /// The absolute offset of MathKernInfo, if the table has one.
    fn kern_info_offset(&self, math: &Math) -> Option<usize> {
        let glyph_info = math.math_glyph_info_offset().to_usize();
        let info = math.math_glyph_info().ok()?;
        let relative = info.math_kern_info_offset().offset().to_usize();
        (glyph_info > 0 && relative > 0).then_some(glyph_info + relative)
    }

    /// Validates MathKernInfo and reads each distinct corner table once.
    ///
    /// The coverage must list exactly one glyph per record, in increasing order. Corner tables
    /// must lie after the records, apart from the coverage and from each other, with strictly
    /// increasing raw heights. Anything else drops the whole subtable or that corner table.
    fn read_kerns(&mut self, kern_info: usize) {
        let Some(data) = self.bytes.get(kern_info..) else { return };
        let Ok(info) = read_fonts::tables::math::MathKernInfo::read(FontData::new(data)) else { return };
        let records = info.math_kern_info_records();
        let count = records.len();
        let records_end = 4 + count * 8;
        let coverage = info.math_kern_coverage_offset().to_usize();
        if coverage < records_end {
            return;
        }
        let Some(glyphs) = coverage_glyphs(data, coverage, count) else { return };
        let coverage_end = coverage_end(data, coverage);
        let offsets: Vec<[usize; 4]> = records
            .iter()
            .map(|record| {
                [
                    record.top_right_math_kern_offset().offset().to_usize(),
                    record.top_left_math_kern_offset().offset().to_usize(),
                    record.bottom_right_math_kern_offset().offset().to_usize(),
                    record.bottom_left_math_kern_offset().offset().to_usize(),
                ]
            })
            .collect();
        let distinct: Vec<usize> = offsets
            .iter()
            .flatten()
            .copied()
            .filter(|&offset| offset >= records_end)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for (index, &table) in distinct.iter().enumerate() {
            let Some(height_count) = data.get(table..table + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
            else {
                continue;
            };
            let end = table + 2 + (height_count * 2 + 1) * 4;
            let limit = distinct.get(index + 1).copied().unwrap_or(data.len());
            if end > data.len() || end > limit || !(end <= coverage || table >= coverage_end) {
                continue;
            }
            let absolute = kern_info + table;
            let Some((raw_heights, _)) = self.kern_raw(absolute) else { continue };
            if !raw_heights.windows(2).all(|pair| pair[0] < pair[1]) {
                continue;
            }
            let Some((heights, values)) = self.kern_records(absolute, None) else { continue };
            let heights = if heights.windows(2).all(|pair| pair[0] < pair[1]) { heights } else { raw_heights };
            self.kern_tables.insert(absolute, KernTable::new(heights, values));
        }
        for (glyph, corners) in glyphs.into_iter().zip(offsets) {
            let corners = corners.map(|offset| {
                (offset >= records_end && self.kern_tables.contains_key(&(kern_info + offset)))
                    .then_some(kern_info + offset)
            });
            self.kerns.insert(glyph, corners);
        }
    }

    fn kern_table(&self, absolute: usize) -> Option<RawKern<'_>> {
        RawKern::read(FontData::new(self.bytes.get(absolute..)?)).ok()
    }

    /// Unadjusted heights and values of a corner table.
    fn kern_raw(&self, absolute: usize) -> Option<(Vec<f64>, Vec<f64>)> {
        let kern = self.kern_table(absolute)?;
        let read = |records: &[MathValueRecord]| records.iter().map(|r| r.value().to_i16() as f64).collect();
        Some((read(kern.correction_height()), read(kern.kern_values())))
    }

    /// Heights and values of a corner table with corrections at `size`.
    fn kern_records(&self, absolute: usize, size: Option<f64>) -> Option<(Vec<f64>, Vec<f64>)> {
        let kern = self.kern_table(absolute)?;
        let data = kern.offset_data();
        let read = |records: &[MathValueRecord]| records.iter().map(|r| self.resolve(r, data, size)).collect();
        Some((read(kern.correction_height()), read(kern.kern_values())))
    }
}

/// The glyphs of a MathKernInfo coverage, in coverage order, if it lists exactly `count`
/// glyphs in strictly increasing order with consistent range indices.
fn coverage_glyphs(data: &[u8], coverage: usize, count: usize) -> Option<Vec<u16>> {
    let table = CoverageTable::read(FontData::new(data.get(coverage..)?)).ok()?;
    let mut glyphs: Vec<u16> = Vec::with_capacity(count);
    match table {
        CoverageTable::Format1(format) => {
            let array = format.glyph_array();
            if array.len() != count {
                return None;
            }
            for glyph in array {
                let glyph = glyph.get().to_u16();
                if glyphs.last().is_some_and(|&last| last >= glyph) {
                    return None;
                }
                glyphs.push(glyph);
            }
        }
        CoverageTable::Format2(format) => {
            for range in format.range_records() {
                let (start, end) = (range.start_glyph_id().to_u16(), range.end_glyph_id().to_u16());
                if start > end
                    || range.start_coverage_index() as usize != glyphs.len()
                    || glyphs.last().is_some_and(|&last| last >= start)
                    || glyphs.len() + (end - start) as usize + 1 > count
                {
                    return None;
                }
                glyphs.extend(start..=end);
            }
            if glyphs.len() != count {
                return None;
            }
        }
        _ => return None,
    }
    Some(glyphs)
}

/// The offset just past a coverage table that `coverage_glyphs` accepted.
fn coverage_end(data: &[u8], coverage: usize) -> usize {
    let word = |at: usize| data.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let size = if word(coverage) == 1 { 2 } else { 6 };
    coverage + 4 + word(coverage + 2) * size
}

/// A corner table's bands. Per-size device decodings are bounded and shared between threads.
struct KernTable {
    heights: Vec<f64>,
    values: Vec<f64>,
    adjusted: Mutex<Vec<(u64, Vec<f64>, Vec<f64>)>>,
}

impl KernTable {
    fn new(heights: Vec<f64>, values: Vec<f64>) -> Self {
        Self { heights, values, adjusted: Mutex::new(Vec::new()) }
    }

    fn value(&self, height: f64) -> f64 {
        band(height, &self.heights, &self.values)
    }

    /// The value at `size`, keeping the selected ordering of boundaries when device
    /// corrections would disorder them.
    fn adjusted_value(
        &self,
        height: f64,
        size: f64,
        resolve: impl FnOnce(f64) -> Option<(Vec<f64>, Vec<f64>)>,
    ) -> f64 {
        if self.heights.len() > MAX_DEVICE_KERN_HEIGHTS {
            return self.value(height);
        }
        let key = size.to_bits();
        let mut cache = self.adjusted.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((_, heights, values)) = cache.iter().find(|entry| entry.0 == key) {
            return band(height, heights, values);
        }
        let Some((corrected, values)) = resolve(size) else { return self.value(height) };
        let heights = if corrected.windows(2).all(|pair| pair[0] < pair[1]) { corrected } else { self.heights.clone() };
        let result = band(height, &heights, &values);
        if cache.len() >= KERN_SIZE_CACHE {
            cache.clear();
        }
        cache.push((key, heights, values));
        result
    }
}

/// The value of the band `height` falls in: the band whose lower bound is the last height at
/// or below it.
fn band(height: f64, heights: &[f64], values: &[f64]) -> f64 {
    let index = heights.partition_point(|&boundary| boundary <= height);
    values.get(index).copied().unwrap_or(0.0)
}
