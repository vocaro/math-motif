//! A font face loaded from its bytes: glyph lookup, metrics, ink bounds and its MATH table.
//!
//! skrifa reads the cmap, metrics and outlines, applying the instance's variations. The host
//! supplies the bytes: a face reads no file and asks the system for no font.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use harfrust::{Direction, Feature, Script, ShapePlan, ShapePlanKey};
use read_fonts::types::F2Dot14;
use read_fonts::{FontRef, TableProvider};
use skrifa::instance::{LocationRef, Size};
#[cfg(feature = "outline-ink")]
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::charmap::MappingIndex;
use skrifa::string::StringId;
use skrifa::{GlyphId, MetadataProvider};

use crate::Error;
use crate::geometry::Path;
use crate::limits;
#[cfg(feature = "outline-ink")]
use crate::geometry::{Extent, Point};

use super::Tag;
use super::named::is_same_name;
use super::table::{MathTable, is_device_scale};
use super::variation::{VariationStore, normalized_coordinates};

/// A rectangle in design units, y up.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bounds {
    /// The left edge.
    pub x: f64,
    /// The bottom edge.
    pub y: f64,
    /// The extent to the right of `x`.
    pub width: f64,
    /// The extent above `y`.
    pub height: f64,
}

/// A font file's bytes, shared without copying: a `Vec`, an `Arc<[u8]>`, or a mapped file.
pub type FontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// Measures a glyph's ink with a host font service. The face holds none of its locks while it calls, so
/// several threads may call at once, also for one glyph, and the measurer may itself use the face.
pub type MeasureInk = Box<dyn Fn(u16) -> Option<Bounds> + Send + Sync>;

/// A host's outline of a glyph, in design units with y up. It is called as a [`MeasureInk`] is.
pub type ReadOutline = Box<dyn Fn(u16) -> Option<Path> + Send + Sync>;

/// One instance of a font: its bytes, face index and variation settings.
///
/// Faces are immutable and can be shared between threads.
pub struct Face {
    data: FontBytes,
    index: u32,
    /// The same instance for harfrust, which keeps its shaping caches with it.
    shaping: harfrust::Font,
    variations: Vec<(Tag, f64)>,
    units_per_em: f64,
    /// Which of the font's character maps to read.
    mapping: MappingIndex,
    /// skrifa's location, with avar 1 and 2, for outlines and metrics.
    location: Vec<F2Dot14>,
    /// Our `fvar`/`avar` 1.0 coordinates for the MATH variation store; `None` without variations
    /// or with tables the store does not support.
    math_coordinates: Option<Vec<f64>>,
    /// Ink already measured: shaping asks for the same glyphs again and again.
    inks: Mutex<HashMap<u16, Option<Bounds>>>,
    /// Outlines already read: a formula's roots ask for the same few signs.
    outlines: Mutex<HashMap<u16, Option<Arc<Path>>>>,
    /// How to shape with each script, direction and feature seen: reading that from the font's tables
    /// takes longer than shaping a word does.
    plans: Mutex<Vec<Arc<ShapePlan>>>,
    /// The MATH table without Device corrections, once a layout has asked for it.
    math_table: OnceLock<Option<Arc<MathTable>>>,
    /// Whether the font has forms that join Arabic letters, once a word has asked for it.
    joins_arabic: OnceLock<bool>,
    host_ink: Option<MeasureInk>,
    host_outline: Option<ReadOutline>,
}

/// The most glyphs whose ink a face remembers.
const REMEMBERED_INKS: usize = 16_384;
/// The most glyphs whose outlines a face remembers.
const REMEMBERED_OUTLINES: usize = 64;
/// The most shaping plans a face remembers.
const REMEMBERED_PLANS: usize = 16;

/// A font's names of one kind, in each language that it has them in. None for bytes that are no font.
#[cfg(feature = "system-fonts")]
pub(super) fn names(data: &[u8], index: u32, id: StringId) -> Vec<String> {
    let Ok(font) = FontRef::from_index(data, index) else { return Vec::new() };
    font.localized_strings(id).map(|name| name.chars().collect()).collect()
}

impl Face {
    /// Loads face `index` of a font file or collection. Settings with values that are not
    /// finite are dropped, as are settings past the 64th; axes the font lacks have no effect.
    ///
    /// # Errors
    /// [`Error::FontUnavailable`] for bytes that are no font, for a collection without a face at
    /// `index`, and for a font whose `head` table has 0 units per em, which nothing can be scaled by.
    pub fn new(data: Arc<[u8]>, index: u32, variations: &[(Tag, f64)]) -> Result<Self, Error> {
        Self::from_bytes(Arc::new(data), index, variations)
    }

    /// [`Face::new`] for bytes held some other way, such as a font the system mapped.
    pub fn from_bytes(data: FontBytes, index: u32, variations: &[(Tag, f64)]) -> Result<Self, Error> {
        Self::from_bytes_with_ink(data, index, variations, None)
    }

    /// Loads a face with a host-provided ink measurer, required in a build without `outline-ink`:
    /// there a face without one is [`Error::FontUnavailable`] too.
    pub fn from_bytes_with_ink(data: FontBytes, index: u32, variations: &[(Tag, f64)], host_ink: Option<MeasureInk>) -> Result<Self, Error> {
        if !cfg!(feature = "outline-ink") && host_ink.is_none() { return Err(Error::FontUnavailable); }
        let font = FontRef::from_index((*data).as_ref(), index).map_err(|_| Error::FontUnavailable)?;
        let variations: Vec<(Tag, f64)> =
            variations.iter().filter(|(_, value)| value.is_finite()).take(limits::VARIATIONS).copied().collect();
        let axes = font.axes();
        let location = if axes.is_empty() {
            Vec::new()
        } else {
            axes.location(variations.iter().map(|&(tag, value)| (tag.for_tables(), value as f32))).coords().to_vec()
        };
        let math_coordinates = font.fvar().ok().and_then(|_| {
            let fvar = font.table_data(Tag::new(b"fvar").for_tables())?;
            let avar = font.table_data(Tag::new(b"avar").for_tables());
            normalized_coordinates(fvar.as_bytes(), avar.as_ref().map(|a| a.as_bytes()), &variations)
        });
        let shaping = match without_tracking(&font, (*data).as_ref().len())? {
            Some(untracked) => harfrust::Font::new(harfrust::font::Blob::from(Arc::new(untracked) as FontBytes), 0),
            None => harfrust::Font::new(harfrust::font::Blob::from(data.clone()), index),
        };
        let shaping = shaping.ok_or(Error::FontUnavailable)?;
        let shaping = shaping
            .instance_builder()
            .normalized_coords(location.iter().copied())
            .build();
        let units_per_em = font.head().map_or(1000.0, |head| head.units_per_em() as f64);
        if units_per_em == 0.0 { return Err(Error::FontUnavailable); }
        let mapping = MappingIndex::new(&font);
        Ok(Self { data, index, shaping, variations, units_per_em, mapping, location, math_coordinates, inks: Mutex::new(HashMap::new()), outlines: Mutex::new(HashMap::new()), plans: Mutex::new(Vec::new()), math_table: OnceLock::new(), joins_arabic: OnceLock::new(), host_ink, host_outline: None })
    }

    /// The same face, with its glyphs' ink from `measure`: for pictures, and for outlines in a table that
    /// skrifa does not read, as PingFang's are in Apple's `hvgl`. Without it such glyphs have no ink, and
    /// nothing keeps room for what they draw outside their line's ascent and descent.
    pub fn with_ink(mut self, measure: MeasureInk) -> Self {
        self.host_ink = Some(measure);
        self
    }

    /// The same face, with its glyphs' outlines from `read`: a build without `outline-ink` reads none
    /// itself.
    pub fn with_outline(mut self, read: ReadOutline) -> Self {
        self.host_outline = Some(read);
        self
    }

    /// Where in a font file or collection the face with this PostScript name is.
    pub fn index_named(data: &[u8], name: &str) -> Option<u32> {
        let is_named = |font: &FontRef| font.localized_strings(StringId::POSTSCRIPT_NAME).any(|known| known.chars().eq(name.chars()));
        FontRef::fonts(data).position(|font| font.is_ok_and(|font| is_named(&font))).map(|index| index as u32)
    }

    fn font(&self) -> FontRef<'_> {
        FontRef::from_index((*self.data).as_ref(), self.index).expect("validated in Face::new")
    }

    fn location(&self) -> LocationRef<'_> {
        LocationRef::new(&self.location)
    }

    /// The font file's bytes, for drawing with exactly the face this was shaped with.
    pub fn data(&self) -> &[u8] {
        (*self.data).as_ref()
    }

    /// This instance as harfrust shapes with it.
    pub(crate) fn shaping_font(&self) -> &harfrust::Font {
        &self.shaping
    }

    pub(crate) fn shaping_plan(&self, script: Option<Script>, direction: Direction, features: &[Feature]) -> Arc<ShapePlan> {
        let key = ShapePlanKey::new(&self.shaping, script, direction).features(features);
        let mut plans = self.plans.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(known) = plans.iter().find(|plan| key.matches(plan)) {
            return known.clone();
        }
        let plan = Arc::new(ShapePlan::new(&self.shaping, direction, script, None, features));
        if plans.len() >= REMEMBERED_PLANS {
            plans.clear();
        }
        plans.push(plan.clone());
        plan
    }

    /// The face's index in its font file or collection.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// The variation settings the face was loaded with, in user coordinates.
    pub fn variations(&self) -> &[(Tag, f64)] {
        &self.variations
    }

    /// The font's PostScript name, in English where it has one; `None` when it has no such name.
    pub fn postscript_name(&self) -> Option<String> {
        let name = self.font().localized_strings(StringId::POSTSCRIPT_NAME).english_or_first()?;
        Some(name.chars().collect())
    }

    /// Whether `name` is the font's PostScript, full or family name, in upper or lower case, as CSS
    /// compares names.
    pub fn is_named(&self, name: &str) -> bool {
        let font = self.font();
        [StringId::POSTSCRIPT_NAME, StringId::FULL_NAME, StringId::FAMILY_NAME, StringId::TYPOGRAPHIC_FAMILY_NAME]
            .into_iter()
            .any(|id| font.localized_strings(id).any(|known| is_same_name(&known.to_string(), name)))
    }

    /// The design units to the em.
    pub fn units_per_em(&self) -> f64 {
        self.units_per_em
    }

    /// How many glyphs the font has; zero when its `maxp` table cannot be read.
    pub fn glyph_count(&self) -> u32 {
        self.font().maxp().map_or(0, |maxp| maxp.num_glyphs() as u32)
    }

    /// Ascent and descent in design units, descent positive below the baseline.
    pub fn vertical_metrics(&self) -> (f64, f64) {
        let metrics = self.font().metrics(Size::unscaled(), self.location());
        (metrics.ascent as f64, -metrics.descent as f64)
    }

    /// The x-height in design units, as CoreText reports it: the font's own when positive,
    /// else the top of the ink of its `x`, else two thirds of the ascent, truncated.
    pub fn x_height(&self) -> f64 {
        let metrics = self.font().metrics(Size::unscaled(), self.location());
        if let Some(height) = metrics.x_height.filter(|&height| height > 0.0) {
            return height as f64;
        }
        if let Some(ink) = self.glyph('x').and_then(|glyph| self.ink(glyph)) {
            return ink.y + ink.height;
        }
        (2.0 * (metrics.ascent as f64).round() / 3.0).trunc()
    }

    /// The font's glyph for a character, or `None` when the font lacks it.
    pub fn glyph(&self, character: char) -> Option<u16> {
        let glyph = self.mapping.charmap(&self.font()).map(character)?.to_u32();
        (glyph != 0).then_some(glyph as u16)
    }

    /// Whether the font can join Arabic letters: with OpenType's features for their forms, or with
    /// Apple's tables. Noto Sans Math has the letters, each in its isolated form alone.
    pub(crate) fn joins_arabic(&self) -> bool {
        *self.joins_arabic.get_or_init(|| {
            let font = self.font();
            let has_forms = font.gsub().and_then(|table| table.feature_list()).is_ok_and(|features| {
                features.feature_records().iter().any(|record| [b"init", b"medi", b"fina"].contains(&&record.feature_tag().to_be_bytes()))
            });
            has_forms || [b"morx", b"mort"].iter().any(|&tag| font.table_data(Tag::new(tag).for_tables()).is_some())
        })
    }

    /// The horizontal advance of a glyph in design units.
    pub fn advance(&self, glyph: u16) -> Option<f64> {
        let metrics = self.font().glyph_metrics(Size::unscaled(), self.location());
        metrics.advance_width(GlyphId::new(glyph as u32)).map(f64::from)
    }

    /// The tight bounds of a glyph's outline in design units, y up; zero-sized at the origin
    /// for an empty glyph and `None` for a missing one.
    pub fn ink(&self, glyph: u16) -> Option<Bounds> {
        let known = self.inks.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&glyph).copied();
        if let Some(known) = known {
            return known;
        }
        // Measured with the lock released: a host's measurer may take its time, or ask this face.
        let ink = self.measure_ink(glyph);
        let mut inks = self.inks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // Another caller may have measured it meanwhile. The first is everyone's.
        if let Some(known) = inks.get(&glyph) {
            return *known;
        }
        if inks.len() >= REMEMBERED_INKS {
            inks.clear();
        }
        inks.insert(glyph, ink);
        ink
    }

    fn measure_ink(&self, glyph: u16) -> Option<Bounds> {
        if let Some(measure) = &self.host_ink {
            return measure(glyph).filter(|ink| [ink.x, ink.y, ink.width, ink.height].iter().all(|value| value.is_finite()));
        }
        #[cfg(feature = "outline-ink")]
        {
            let font = self.font();
            let outlines = font.outline_glyphs();
            let outline = outlines.get(GlyphId::new(glyph as u32))?;
            let mut pen = BoundsPen::default();
            outline.draw(DrawSettings::unhinted(Size::unscaled(), self.location()), &mut pen).ok()?;
            Some(pen.bounds())
        }
        #[cfg(not(feature = "outline-ink"))]
        None
    }

    /// A glyph's outline in design units, y up; `None` for a glyph without one, and in a build
    /// without `outline-ink` for a face whose host gives none.
    pub fn outline(&self, glyph: u16) -> Option<Arc<Path>> {
        let known = self.outlines.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&glyph).cloned();
        if let Some(known) = known {
            return known;
        }
        let is_finite = |path: &Path| path.bounds().is_some_and(|b| [b.x, b.y, b.width, b.height].iter().all(|value| value.is_finite()));
        // Read with the lock released, and the first kept, as ink is measured.
        let outline = self.read_outline(glyph).filter(is_finite).map(Arc::new);
        let mut outlines = self.outlines.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(known) = outlines.get(&glyph) {
            return known.clone();
        }
        if outlines.len() >= REMEMBERED_OUTLINES {
            outlines.clear();
        }
        outlines.insert(glyph, outline.clone());
        outline
    }

    fn read_outline(&self, glyph: u16) -> Option<Path> {
        if let Some(read) = &self.host_outline {
            return read(glyph);
        }
        #[cfg(feature = "outline-ink")]
        {
            let font = self.font();
            let outline = font.outline_glyphs().get(GlyphId::new(glyph as u32))?;
            let mut pen = PathPen(Path::new());
            outline.draw(DrawSettings::unhinted(Size::unscaled(), self.location()), &mut pen).ok()?;
            Some(pen.0)
        }
        #[cfg(not(feature = "outline-ink"))]
        None
    }

    /// The face's MATH table at this instance, if it has a usable one. `device_scale` opts into
    /// Device corrections as for [`MathTable::new`].
    #[cfg(feature = "internals")]
    pub fn math_table(&self, device_scale: Option<f64>) -> Option<MathTable> {
        self.read_math_table(device_scale)
    }

    fn read_math_table(&self, device_scale: Option<f64>) -> Option<MathTable> {
        let font = self.font();
        let math = font.table_data(Tag::new(b"MATH").for_tables())?;
        let variation = self.math_coordinates.as_ref().and_then(|coordinates| {
            let gdef = font.table_data(Tag::new(b"GDEF").for_tables())?;
            VariationStore::new(gdef.as_bytes(), coordinates)
        });
        MathTable::new(math.as_bytes(), self.units_per_em(), variation, device_scale)
    }

    /// The face's MATH table at this instance, read once for all the layouts without a device scale.
    pub(crate) fn shared_math_table(&self, device_scale: Option<f64>) -> Option<Arc<MathTable>> {
        if device_scale.is_some_and(is_device_scale) {
            return self.read_math_table(device_scale).map(Arc::new);
        }
        self.math_table.get_or_init(|| self.read_math_table(None).map(Arc::new)).clone()
    }
}

/// The font to shape with, for one whose text harfrust would space by its `trak` table, as it does with
/// every font that has a `STAT` too, and has no switch for. CoreText leaves such text as it is. This is a
/// copy without that table, and without the outlines in `hvgl`, 50 MB of them in PingFang, which
/// harfrust does not read. Tables that are the same bytes of the file, `length` bytes long, stay so in
/// the copy. One whose tables would still take more than the file has overlapping tables, and is
/// [`Error::FontUnavailable`].
fn without_tracking(font: &FontRef, length: usize) -> Result<Option<Vec<u8>>, Error> {
    if [b"trak", b"STAT"].iter().any(|tag| font.table_data(Tag::new(tag).for_tables()).is_none()) { return Ok(None); }
    let tags = font.table_directory().table_records().iter().map(|record| record.tag());
    let tables: Vec<_> = tags.filter(|tag| ![b"trak", b"hvgl"].contains(&&tag.to_be_bytes())).filter_map(|tag| Some((tag, font.table_data(tag)?))).collect();
    let mut file = Vec::new();
    file.extend(font.table_directory().sfnt_version().to_be_bytes());
    file.extend((tables.len() as u16).to_be_bytes());
    file.extend([0; 6]);
    let mut end = 12 + 16 * tables.len();
    let mut offsets = HashMap::new();
    let mut distinct = Vec::new();
    let mut total = 0;
    for (tag, data) in &tables {
        let bytes = data.as_bytes();
        let offset = *offsets.entry((bytes.as_ptr(), bytes.len())).or_insert_with(|| {
            distinct.push(bytes);
            total += bytes.len();
            let offset = end;
            end += bytes.len().next_multiple_of(4);
            offset
        });
        if total > length { return Err(Error::FontUnavailable); }
        file.extend(tag.to_be_bytes());
        file.extend([0; 4]);
        file.extend((offset as u32).to_be_bytes());
        file.extend((data.len() as u32).to_be_bytes());
    }
    for bytes in distinct {
        file.extend(bytes);
        file.resize(file.len().next_multiple_of(4), 0);
    }
    Ok(Some(file))
}

/// Collects the exact extent of an outline: on-curve points and the extrema of each curve.
#[cfg(feature = "outline-ink")]
#[derive(Default)]
struct BoundsPen {
    current: Point,
    extent: Extent,
}

#[cfg(feature = "outline-ink")]
impl BoundsPen {
    fn bounds(&self) -> Bounds {
        self.extent.rect().map_or(Bounds::default(), |r| Bounds { x: r.x, y: r.y, width: r.width, height: r.height })
    }
}

#[cfg(feature = "outline-ink")]
fn point(x: f32, y: f32) -> Point {
    Point::new(x as f64, y as f64)
}

#[cfg(feature = "outline-ink")]
impl OutlinePen for BoundsPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.current = point(x, y);
        self.extent.include(self.current);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.current = point(x, y);
        self.extent.include(self.current);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let end = point(x, y);
        self.extent.quad(self.current, point(cx, cy), end);
        self.current = end;
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let end = point(x, y);
        self.extent.cubic(self.current, point(cx0, cy0), point(cx1, cy1), end);
        self.current = end;
    }

    fn close(&mut self) {}
}

/// Collects an outline as a path.
#[cfg(feature = "outline-ink")]
struct PathPen(Path);

#[cfg(feature = "outline-ink")]
impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(point(x, y));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to(point(cx, cy), point(x, y));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.curve_to(point(cx0, cy0), point(cx1, cy1), point(x, y));
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A face of a font made here, since the published crate has no fixtures: its one table is a MATH table
    /// whose constants are all zero.
    fn face() -> Face {
        // Version 1.0, the offset of the constants, and no glyph information or variants.
        let mut math: Vec<u8> = [1u16, 0, 10, 0, 0].into_iter().flat_map(u16::to_be_bytes).collect();
        math.resize(math.len() + 214, 0);
        // The table directory: one table, after the 12 bytes of the header and the 16 of its record.
        let mut font = b"OTTO\0\x01\0\0\0\0\0\0MATH\0\0\0\0".to_vec();
        font.extend(28u32.to_be_bytes());
        font.extend((math.len() as u32).to_be_bytes());
        font.extend(math);
        let ink: MeasureInk = Box::new(|_| None);
        Face::from_bytes_with_ink(Arc::new(font), 0, &[], Some(ink)).unwrap()
    }

    /// What comes of a font whose one table is a `head` table with this many units per em.
    fn with_units_per_em(units: u16) -> Result<Face, Error> {
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&units.to_be_bytes());
        let mut font = b"OTTO\0\x01\0\0\0\0\0\0head\0\0\0\0".to_vec();
        font.extend(28u32.to_be_bytes());
        font.extend((head.len() as u32).to_be_bytes());
        font.extend(head);
        let ink: MeasureInk = Box::new(|_| None);
        Face::from_bytes_with_ink(Arc::new(font), 0, &[], Some(ink))
    }

    /// A panic while a thread has a lock of the face's leaves the lock poisoned. What the face remembers is whole
    /// at every step, so it answers as before, on that thread and on others.
    #[test]
    fn a_face_is_used_after_a_panic_that_held_its_locks() {
        fn poison<T: Send>(lock: &Mutex<T>) {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _held = lock.lock().unwrap();
                std::panic::resume_unwind(Box::new("a panic with the lock held"));
            }));
            assert!(outcome.is_err() && lock.is_poisoned());
        }
        let measured = Arc::new(AtomicUsize::new(0));
        let mut face = face();
        let count = measured.clone();
        face.host_ink = Some(Box::new(move |glyph| {
            count.fetch_add(1, Ordering::Relaxed);
            Some(Bounds { x: 0.0, y: 0.0, width: f64::from(glyph), height: 1.0 })
        }));
        let width = |glyph| face.ink(glyph).map(|ink| ink.width);
        assert_eq!(width(3), Some(3.0));
        poison(&face.inks);
        poison(&face.outlines);
        poison(&face.plans);
        let uses = || {
            assert_eq!((width(3), width(4)), (Some(3.0), Some(4.0)));
            assert_eq!(face.outline(3), None);
            let plan = face.shaping_plan(None, Direction::LeftToRight, &[]);
            assert!(Arc::ptr_eq(&plan, &face.shaping_plan(None, Direction::LeftToRight, &[])));
        };
        uses();
        std::thread::scope(|scope| scope.spawn(uses).join().unwrap());
        assert_eq!(measured.load(Ordering::Relaxed), 2, "what was remembered is kept");
    }

    #[test]
    fn a_font_with_no_units_per_em_is_refused() {
        assert_eq!(with_units_per_em(1000).map(|face| face.units_per_em()), Ok(1000.0));
        assert_eq!(with_units_per_em(0).err(), Some(Error::FontUnavailable));
    }

    #[test]
    fn bytes_that_are_no_font_are_refused() {
        let ink = || -> Option<MeasureInk> { Some(Box::new(|_| None)) };
        assert_eq!(Face::from_bytes_with_ink(Arc::new(b"no font".to_vec()), 0, &[], ink()).err(), Some(Error::FontUnavailable));
        // The font of `face` has one face, at index 0.
        let font = face().data.clone();
        assert_eq!(Face::from_bytes_with_ink(font, 1, &[], ink()).err(), Some(Error::FontUnavailable));
    }

    #[test]
    fn layouts_share_the_math_table_without_a_device_scale() {
        let face = face();
        let shared = face.shared_math_table(None).unwrap();
        for ignored in [0.0, -1.0, 65.0, f64::NAN] {
            assert!(Arc::ptr_eq(&shared, &face.shared_math_table(Some(ignored)).unwrap()), "{ignored}");
        }
        let scaled = face.shared_math_table(Some(2.0)).unwrap();
        assert!(!Arc::ptr_eq(&shared, &scaled));
        assert_eq!((shared.device_scale(), scaled.device_scale()), (None, Some(2.0)));
    }

    #[test]
    fn a_host_is_asked_once_for_an_outline() {
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let face = face().with_outline(Box::new(move |glyph| {
            count.fetch_add(1, Ordering::Relaxed);
            let mut path = Path::new();
            path.move_to(crate::geometry::Point::new(0.0, 0.0));
            path.line_to(crate::geometry::Point::new(1.0, if glyph == 2 { f64::INFINITY } else { 1.0 }));
            (glyph != 0).then_some(path)
        }));
        for _ in 0..3 {
            assert_eq!([0, 1, 2].map(|glyph| face.outline(glyph).is_some()), [false, true, false]);
        }
        assert_eq!(asked.load(Ordering::Relaxed), 3);
    }

    /// What `work` returns, on a thread of its own: a callback that waits for a lock its own caller holds
    /// never returns, and this fails then instead of waiting with it.
    fn returned<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(work()));
        receiver.recv_timeout(std::time::Duration::from_secs(60)).expect("the host was called with a lock of the face held")
    }

    #[test]
    fn a_host_that_measures_may_ask_the_face() {
        let own: Arc<OnceLock<std::sync::Weak<Face>>> = Arc::default();
        let asked = own.clone();
        // Each glyph is one unit wider than the glyph before it, which the face is asked for.
        let ink: MeasureInk = Box::new(move |glyph| {
            let face = asked.get()?.upgrade()?;
            let before = if glyph == 0 { 0.0 } else { face.ink(glyph - 1)?.width };
            Some(Bounds { x: 0.0, y: 0.0, width: before + 1.0, height: 1.0 })
        });
        let face = Arc::new(face().with_ink(ink));
        own.set(Arc::downgrade(&face)).unwrap();
        let measured = face.clone();
        assert_eq!(returned(move || measured.ink(3)).map(|ink| ink.width), Some(4.0));
        // Each was remembered when its measurer returned.
        assert_eq!(face.inks.lock().unwrap().len(), 4);
    }

    #[test]
    fn a_host_that_reads_an_outline_may_ask_the_face() {
        let own: Arc<OnceLock<std::sync::Weak<Face>>> = Arc::default();
        let asked = own.clone();
        // Each outline is that of the glyph before it and one line more, with the ink's width for its height.
        let read: ReadOutline = Box::new(move |glyph| {
            let face = asked.get()?.upgrade()?;
            let mut path = Path::new();
            path.move_to(crate::geometry::Point::new(0.0, 0.0));
            if glyph > 0 {
                path.elements.extend(face.outline(glyph - 1)?.elements.iter().skip(1).copied());
            }
            path.line_to(crate::geometry::Point::new(f64::from(glyph), face.ink(glyph)?.width));
            Some(path)
        });
        let ink: MeasureInk = Box::new(|_| Some(Bounds { x: 0.0, y: 0.0, width: 2.0, height: 1.0 }));
        let face = Arc::new(face().with_ink(ink).with_outline(read));
        own.set(Arc::downgrade(&face)).unwrap();
        let outlined = face.clone();
        assert_eq!(returned(move || outlined.outline(3)).map(|path| path.elements.len()), Some(5));
    }
}
