//! Variation deltas for `MATH` values, which read-fonts does not apply itself.
//!
//! A `MathValueRecord` may name a `VariationIndex` instead of a device table. The deltas it
//! names live in the GDEF 1.3 item variation store. read-fonts parses that store and computes
//! deltas; this module adds the limits that bound work on untrusted fonts and the policy that
//! a malformed store is ignored as a whole, so consumers keep unadjusted `MATH` metrics.
//!
//! Instance coordinates come from `fvar` and `avar` 1.0. An `avar` 2 table is refused rather
//! than read with 1.0 semantics.

use read_fonts::tables::avar::Avar;
use read_fonts::tables::fvar::Fvar;
use read_fonts::tables::gdef::Gdef;
use read_fonts::tables::variations::{DeltaSetIndex, ItemVariationStore};
use read_fonts::types::{F2Dot14, Fixed, MajorMinor, Tag};
use read_fonts::{FontData, FontRead};

/// The most axes an instance may have.
pub const MAX_AXES: usize = 64;
/// The most variation regions, and the most item variation data subtables, in a store.
pub const MAX_REGIONS: usize = 4096;
/// The most region indices across all item variation data subtables.
pub const MAX_REGION_INDICES: usize = 65_536;
/// The most delta rows, and the most delta cells, across all subtables.
pub const MAX_ROWS: usize = 1_000_000;
/// The most delta cells across all subtables.
pub const MAX_CELLS: usize = 1_000_000;
/// The most `avar` segment-map pairs across all axes.
pub const MAX_AVAR_PAIRS: usize = 65_536;

/// GDEF variation deltas in design units, for one font instance.
///
/// Region scalars are computed once, so each delta costs at most one pass over its row.
pub struct VariationStore {
    gdef: Vec<u8>,
    coordinates: Vec<F2Dot14>,
    scalars: Vec<Fixed>,
    /// Row count of each item variation data subtable, or `None` for a null offset.
    rows: Vec<Option<u16>>,
}

impl VariationStore {
    /// Reads the store of a GDEF 1.3 table at normalized coordinates in `fvar` axis order.
    ///
    /// Returns `None` for a malformed or oversized store, or coordinates that are empty, too
    /// many, not finite, outside -1...1, or not one per region axis.
    pub fn new(gdef: &[u8], normalized_coordinates: &[f64]) -> Option<Self> {
        if normalized_coordinates.is_empty()
            || normalized_coordinates.len() > MAX_AXES
            || !normalized_coordinates.iter().all(|c| c.is_finite() && (-1.0..=1.0).contains(c))
        {
            return None;
        }
        let table = Gdef::read(FontData::new(gdef)).ok()?;
        if table.version() != MajorMinor::VERSION_1_3 {
            return None;
        }
        let store = table.item_var_store()?.ok()?;
        let rows = validate(&store, normalized_coordinates.len())?;
        let coordinates: Vec<F2Dot14> =
            normalized_coordinates.iter().map(|&c| F2Dot14::from_f32(c as f32)).collect();
        let region_count = store.variation_region_list().ok()?.region_count() as usize;
        let mut scalars = vec![Fixed::ZERO; region_count];
        if store.compute_scalars(&coordinates, &mut scalars) != region_count {
            return None;
        }
        Some(Self { gdef: gdef.to_vec(), coordinates, scalars, rows })
    }

    /// The delta named by a `VariationIndex`, in design units; `None` when it names a missing
    /// subtable or row. `(0xFFFF, 0xFFFF)` means no variation, which is zero.
    pub fn delta(&self, outer: usize, inner: usize) -> Option<f64> {
        if outer == 0xFFFF && inner == 0xFFFF {
            return Some(0.0);
        }
        let rows = (*self.rows.get(outer)?)?;
        if inner >= rows as usize {
            return None;
        }
        let gdef = Gdef::read(FontData::new(&self.gdef)).ok()?;
        let store = gdef.item_var_store()?.ok()?;
        let index = DeltaSetIndex { outer: outer as u16, inner: inner as u16 };
        let delta = store.compute_delta_with_scalars(index, &self.coordinates, &self.scalars)?;
        Some(delta.to_f64())
    }
}

/// Checks the whole store once, so later lookups cannot meet malformed data, and returns the
/// row count of each subtable.
fn validate(store: &ItemVariationStore, axis_count: usize) -> Option<Vec<Option<u16>>> {
    if store.format() != 1 {
        return None;
    }
    let regions = store.variation_region_list().ok()?;
    let region_count = regions.region_count() as usize;
    if regions.axis_count() as usize != axis_count || region_count > MAX_REGIONS {
        return None;
    }
    for region in regions.variation_regions().iter() {
        let region = region.ok()?;
        for axis in region.region_axes() {
            let range = -1.0..=1.0;
            if !range.contains(&axis.start_coord().to_f32())
                || !range.contains(&axis.peak_coord().to_f32())
                || !range.contains(&axis.end_coord().to_f32())
            {
                return None;
            }
        }
    }
    let data = store.item_variation_data();
    if data.len() > MAX_REGIONS {
        return None;
    }
    let (mut indices, mut cells, mut total_rows) = (0usize, 0usize, 0usize);
    let mut rows = Vec::with_capacity(data.len());
    for item in data.iter() {
        let Some(item) = item else {
            rows.push(None);
            continue;
        };
        let item = item.ok()?;
        let word_delta_count = item.word_delta_count();
        let index_count = item.region_index_count() as usize;
        // LONG_WORDS applies to 32-bit values in COLR, not GDEF.
        if word_delta_count & 0x8000 != 0
            || word_delta_count as usize > index_count
            || index_count > region_count
        {
            return None;
        }
        let count = item.item_count() as usize;
        indices += index_count;
        cells += count * index_count;
        total_rows += count;
        if indices > MAX_REGION_INDICES || cells > MAX_CELLS || total_rows > MAX_ROWS {
            return None;
        }
        if item.region_indexes().iter().any(|i| i.get() as usize >= region_count) {
            return None;
        }
        let row_bytes = word_delta_count as usize * 2 + (index_count - word_delta_count as usize);
        if item.delta_sets().len() < count * row_bytes {
            return None;
        }
        rows.push(Some(item.item_count()));
    }
    Some(rows)
}

/// Normalized coordinates of an instance, in `fvar` axis order, with `avar` 1.0 mappings.
///
/// `coordinates` gives user values by axis tag; a missing axis is at its default, and values
/// are clamped to the axis range. Returns `None` for malformed or unsupported tables, more
/// than 64 axes, or a value that is not finite.
pub fn normalized_coordinates(fvar: &[u8], avar: Option<&[u8]>, coordinates: &[(Tag, f64)]) -> Option<Vec<f64>> {
    let axes_table = Fvar::read(FontData::new(fvar)).ok()?;
    let count = axes_table.axis_count() as usize;
    if axes_table.version() != MajorMinor::VERSION_1_0
        || axes_table.axis_instance_arrays_offset().to_u32() < 16
        || count == 0
        || count > MAX_AXES
        || axes_table.axis_size() != 20
    {
        return None;
    }
    let axes = axes_table.axes().ok()?;
    if axes.len() != count {
        return None;
    }
    let mut normalized = Vec::with_capacity(count);
    for (index, axis) in axes.iter().enumerate() {
        let tag = axis.axis_tag();
        if axes[..index].iter().any(|other| other.axis_tag() == tag) {
            return None;
        }
        if axis.min_value() > axis.default_value() || axis.default_value() > axis.max_value() {
            return None;
        }
        let requested = match coordinates.iter().rev().find(|(t, _)| *t == tag) {
            Some(&(_, value)) if !value.is_finite() => return None,
            Some(&(_, value)) => Fixed::from_f64(value),
            None => axis.default_value(),
        };
        normalized.push(axis.normalize(requested));
    }
    if let Some(avar) = avar {
        let maps = Avar::read(FontData::new(avar)).ok()?;
        // avar 2 needs its own variation store; do not apply it with 1.0 semantics.
        if maps.version() != MajorMinor::VERSION_1_0 || maps.axis_count() as usize != count {
            return None;
        }
        let mut pairs = 0usize;
        let mut segments = 0usize;
        for (axis, segment) in maps.axis_segment_maps().iter().enumerate() {
            let segment = segment.ok()?;
            segments += 1;
            let values = segment.axis_value_maps();
            pairs += values.len();
            if pairs > MAX_AVAR_PAIRS {
                return None;
            }
            if values.is_empty() {
                continue;
            }
            let mut previous: Option<(f32, f32)> = None;
            let (mut low, mut zero, mut high) = (false, false, false);
            for map in values {
                let (from, to) = (map.from_coordinate().to_f32(), map.to_coordinate().to_f32());
                if !(-1.0..=1.0).contains(&from) || !(-1.0..=1.0).contains(&to) {
                    return None;
                }
                if let Some((last_from, last_to)) = previous {
                    if from <= last_from || to < last_to {
                        return None;
                    }
                }
                previous = Some((from, to));
                low |= from == -1.0 && to == -1.0;
                zero |= from == 0.0 && to == 0.0;
                high |= from == 1.0 && to == 1.0;
            }
            // Reject malformed maps so consumers retain unadjusted MATH metrics.
            if !(low && zero && high) {
                return None;
            }
            normalized[axis] = segment.apply(normalized[axis]);
        }
        // A map cut short by the end of the table ends the iteration early.
        if segments != count {
            return None;
        }
    }
    Some(normalized.into_iter().map(Fixed::to_f64).collect())
}
