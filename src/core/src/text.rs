//! Shaping a token's text into positioned glyphs.
//!
//! [`shape`] shapes a text as one line, in three steps:
//!
//! 1. The selected bidi implementation resolves the paragraph's embedding levels and orders its runs visually
//!    (UAX #9), with the base direction given or, when natural, taken from the first strong
//!    character.
//! 2. Each run is divided where the face or the script changes. A [`FontStack`] chooses each
//!    character's face; combining marks, joiners and variation selectors keep their base's. A
//!    face that has no joining forms does not draw the letters of an Arabic word.
//! 3. harfrust shapes each piece in its direction, with the text around it as context, and with
//!    `ssty` at script levels 1 and 2.
//!
//! Math fonts register `ssty` under the OpenType `math` script, and STIX Two Math only there. So
//! at a script level, Latin, Greek and common text is shaped as `math`; other scripts keep their
//! own, whose shaping they need. A shaper that takes Latin as `latn`, as CoreText does, gets no
//! `ssty` forms from STIX Two Math.
//!
//! Positions are in points, y up, from the line's origin on the baseline. Clusters are UTF-8
//! byte offsets into the text, one for each character.

use std::ops::Range;
use std::sync::Arc;

use harfrust::{Buffer, ClusterLevel, Direction, Feature, Script, ShapeOptions, ShaperFont, Tag};
use crate::bidi::{self, Level, is_reset_at_line_end};

use crate::font::{Face, FontStack};
use crate::geometry::{Point, Rect};

/// A paragraph's base direction.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BaseDirection {
    /// Taken from the first strong character, left to right without one.
    #[default]
    Natural,
    /// Left to right, whatever the text holds.
    LeftToRight,
    /// Right to left, whatever the text holds.
    RightToLeft,
}

/// Glyphs of one face in one direction, in visual order.
#[derive(Clone)]
pub struct ShapedRun {
    /// The face the glyphs are of.
    pub face: Arc<Face>,
    /// Points per em.
    pub size: f64,
    /// Whether the run's text runs right to left. Its glyphs are in visual order either way.
    pub right_to_left: bool,
    /// An object among the text, which has a place and an advance but no glyphs.
    pub object: bool,
    /// The run's text, as UTF-8 byte offsets.
    pub range: Range<usize>,
    /// The glyphs' ids in the face, left to right.
    pub glyphs: Vec<u16>,
    /// Each glyph's origin from the line's origin.
    pub positions: Vec<Point>,
    /// Each glyph's cluster: the byte offset of the first character it came from.
    pub clusters: Vec<usize>,
    /// Where the pen is before each glyph, from the line's origin: its position without its offset.
    pub pens: Vec<f64>,
    /// The sum of the run's advances.
    pub advance: f64,
    /// The union of the run's glyph ink, from the line's origin.
    pub ink: Option<Rect>,
    /// How far the glyphs are slanted, in x for each y; zero for a run drawn with the glyphs as they are.
    pub slant: f64,
}

/// A part of a line's text that is shaped apart from what is around it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Inline {
    /// UTF-8 byte offsets into the text.
    pub range: Range<usize>,
    /// How wide an object in place of the text is, or `None` for text in runs of its own.
    pub advance: Option<f64>,
}

/// A shaped line of text.
#[derive(Clone, Default)]
pub struct ShapedLine {
    /// The sum of the advances, trailing white space included.
    pub width: f64,
    /// Runs in visual order, left to right.
    pub runs: Vec<ShapedRun>,
    /// The union of the runs' ink, from the line's origin; `None` for a line that draws nothing.
    pub ink: Option<Rect>,
}

impl ShapedLine {
    /// Where the caret is before the character at byte `offset` of the line's text, which is
    /// `length` bytes long, or after the last one.
    pub(crate) fn caret(&self, offset: usize, length: usize) -> f64 {
        // Beside an object it is exactly at the object's edge, whichever way the text around it runs.
        for run in self.runs.iter().filter(|run| run.object) {
            if offset == run.range.start || offset == run.range.end {
                return run.pens[0] + if (offset == run.range.start) == run.right_to_left { run.advance } else { 0.0 };
            }
        }
        let end = offset >= length;
        let holds = |run: &&ShapedRun| if end { run.range.end >= length } else { run.range.contains(&offset) };
        let Some(run) = self.runs.iter().find(holds) else { return if end { self.width } else { 0.0 } };
        let start = run.pens.first().copied().unwrap_or(0.0);
        // Right to left, the characters from the offset on are the glyphs on the left.
        let after = run.clusters.iter().position(|&cluster| if run.right_to_left { cluster < offset } else { cluster >= offset && !end });
        match after {
            _ if end && run.right_to_left => start,
            // Between two kerned glyphs it is half-way through the kern, as CoreText's is.
            Some(glyph) if glyph > 0 && run.pens[glyph] > run.pens[glyph - 1] => {
                let advance = run.face.advance(run.glyphs[glyph - 1]).unwrap_or(0.0) * run.size / run.face.units_per_em();
                (run.pens[glyph] + run.pens[glyph - 1] + advance) / 2.0
            }
            Some(glyph) => run.pens[glyph],
            None => start + run.advance,
        }
    }
}

pub(crate) fn is_combining(character: char) -> bool {
    harfrust::unicode::combining_class(character as u32) != 0
}

/// Characters that belong to the cluster before them, and keep its face.
fn continues_cluster(character: char, previous: Option<char>) -> bool {
    let code = character as u32;
    is_combining(character)
        || matches!(code, 0x200C | 0x200D | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F)
        || previous == Some('\u{200D}')
}

/// Control characters, which fonts have no glyphs for, or boxes: they take no room. A tab is white space.
fn is_undrawn(character: char) -> bool {
    character.is_control() && character != '\t'
}

/// Characters that take any neighbor's face rather than divide a run: controls.
fn is_ignorable(character: char) -> bool {
    is_undrawn(character) || matches!(character as u32, 0x00AD | 0x061C | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF)
}

/// One character's face and script within a level run.
struct Item {
    offset: usize,
    face: Arc<Face>,
    script: Script,
}

/// Letters that join: those of the Arabic script but for the mathematical ones, and the tatweel.
fn is_arabic_letter(character: char) -> bool {
    character == '\u{640}'
        || harfrust::unicode::script(character as u32) == Script::ARABIC && character.is_alphabetic() && !is_combining(character) && !matches!(character, '\u{1EE00}'..='\u{1EEFF}')
}

/// Gives the letters of each Arabic word, of two letters or more, a face that joins them, where there
/// is one. A math font may have the letters as symbols and no joining forms, as Noto Sans Math has.
/// A letter by itself keeps the math font's.
fn join_words(items: &mut [Item], text: &str, fonts: &FontStack) {
    if !items.iter().any(|item| item.script == Script::ARABIC) {
        return;
    }
    let character = |item: &Item| text[item.offset..].chars().next().unwrap();
    let mut start = 0;
    while start < items.len() {
        if !is_arabic_letter(character(&items[start])) {
            start += 1;
            continue;
        }
        let word = items[start..].iter().take_while(|item| is_arabic_letter(character(item)) || continues_cluster(character(item), None)).count();
        let word = &mut items[start..start + word];
        start += word.len();
        // A joiner asks for a joining form of the letter beside it, also from another level's run.
        let after = word.last().unwrap();
        let joiner = text[..word[0].offset].ends_with('\u{200D}') || text[after.offset + character(after).len_utf8()..].starts_with('\u{200D}');
        let joining = word.iter().filter(|item| is_arabic_letter(character(item)) || character(item) == '\u{200D}').count();
        if !joiner && joining < 2 || word.iter().all(|item| item.face.joins_arabic()) {
            continue;
        }
        let mut face = word[0].face.clone();
        for item in word {
            let character = character(item);
            if is_arabic_letter(character) {
                face = if item.face.joins_arabic() { None } else { fonts.joining_face_for(character) }.unwrap_or_else(|| item.face.clone());
            }
            // A mark keeps its letter's.
            item.face = face.clone();
        }
    }
}

/// Divides `range` of `text` where the face or the script changes, in logical order.
fn segments(text: &str, range: Range<usize>, fonts: &FontStack) -> Vec<(Range<usize>, Arc<Face>, Script)> {
    let mut items: Vec<Item> = Vec::new();
    let mut previous: Option<char> = None;
    for (offset, character) in text[range.clone()].char_indices() {
        let offset = offset + range.start;
        let script = harfrust::unicode::script(character as u32);
        let face = match items.last() {
            Some(last) if continues_cluster(character, previous) || is_ignorable(character) => last.face.clone(),
            _ => fonts.face_for(character),
        };
        items.push(Item { offset, face, script });
        previous = Some(character);
    }
    join_words(&mut items, text, fonts);
    // Common and inherited characters take the script before them, or after them at the start.
    let neutral = |script: Script| script == Script::COMMON || script == Script::INHERITED || script == Script::UNKNOWN;
    let mut resolved: Option<Script> = None;
    for item in items.iter_mut() {
        if neutral(item.script) {
            if let Some(script) = resolved {
                item.script = script;
            }
        } else {
            resolved = Some(item.script);
        }
    }
    let mut following: Option<Script> = None;
    for item in items.iter_mut().rev() {
        if neutral(item.script) {
            if let Some(script) = following {
                item.script = script;
            }
        } else {
            following = Some(item.script);
        }
    }
    // With no script anywhere, as in an emoji sequence, a joiner is of the same one as its neighbors.
    if following.is_none() {
        for item in &mut items {
            item.script = Script::COMMON;
        }
    }
    // Ignorable characters at the start take the face after them.
    if let Some(first) = items.iter().position(|item| !is_ignorable(text[item.offset..].chars().next().unwrap())) {
        let face = items[first].face.clone();
        for item in &mut items[..first] {
            item.face = face.clone();
        }
    }
    let mut result: Vec<(Range<usize>, Arc<Face>, Script)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let end = items.get(index + 1).map_or(range.end, |next| next.offset);
        match result.last_mut() {
            Some((last, face, script)) if Arc::ptr_eq(face, &item.face) && *script == item.script => last.end = end,
            _ => result.push((item.offset..end, item.face.clone(), item.script)),
        }
    }
    result
}

/// Shapes `text` at `size` points with `fonts`. A `script_level` of 1 or 2 turns on the
/// OpenType `ssty` feature at that level, as for scripts and nested scripts.
#[cfg(feature = "internals")]
pub fn shape(text: &str, fonts: &FontStack, size: f64, direction: BaseDirection, script_level: u8) -> ShapedLine {
    shape_around(text, &[], fonts, size, direction, script_level)
}

/// Shapes `text` at `size` points with `fonts`, with `inlines`, in order, as parts of their own. A
/// `script_level` of 1 or 2 turns on the OpenType `ssty` feature at that level, as for scripts and
/// nested scripts. The paragraph's direction orders an object as it does the U+FFFC that stands for it in the text.
pub(crate) fn shape_around(text: &str, inlines: &[Inline], fonts: &FontStack, size: f64, direction: BaseDirection, script_level: u8) -> ShapedLine {
    Paragraph::new(text, inlines, fonts, size, direction, script_level).line(0..text.len())
}

/// A text whose embedding levels, faces and scripts are resolved once, as the whole of it has them,
/// so that any part of it can be shaped as a line of its own. A control that begins before a line
/// still says how the line runs.
pub(crate) struct Paragraph {
    text: String,
    /// By byte, with those of white space reset as in one line of the whole text.
    levels: Vec<Level>,
    base: Level,
    /// In logical order, none across a change of level.
    pieces: Vec<Piece>,
    size: f64,
    script_level: u8,
}

impl Paragraph {
    pub(crate) fn new(text: &str, inlines: &[Inline], fonts: &FontStack, size: f64, direction: BaseDirection, script_level: u8) -> Self {
        let base = match direction {
            BaseDirection::Natural => None,
            BaseDirection::LeftToRight => Some(Level::ltr()),
            BaseDirection::RightToLeft => Some(Level::rtl()),
        };
        let mut paragraph = Paragraph { text: text.to_string(), levels: Vec::new(), base: base.unwrap_or(Level::ltr()), pieces: Vec::new(), size, script_level: script_level.min(2) };
        if text.is_empty() {
            return paragraph;
        }
        let bidi::Analysis { levels, mut runs, base } = bidi::paragraph(text, base);
        runs.sort_by_key(|run| run.start);
        for run in runs {
            for (range, advance) in parts(run, inlines) {
                match advance {
                    Some(advance) => paragraph.pieces.push((range, fonts.primary().clone(), Script::COMMON, Some(advance))),
                    None => paragraph.pieces.extend(segments(text, range, fonts).into_iter().map(|(range, face, script)| (range, face, script, None))),
                }
            }
        }
        paragraph.levels = levels;
        paragraph.base = base;
        paragraph
    }

    /// `range` of the text as a line of its own: its white space at the end takes the paragraph's
    /// level, and its runs their visual order, as UAX #9's rules L1 and L2 say of a line.
    pub(crate) fn line(&self, range: Range<usize>) -> ShapedLine {
        let mut line = ShapedLine::default();
        if range.is_empty() {
            return line;
        }
        let mut levels = self.levels[range.clone()].to_vec();
        let text = &self.text[range.clone()];
        let drawn = text.trim_end_matches(is_reset_at_line_end).len();
        levels[drawn..].fill(self.base);
        let mut runs: Vec<(Range<usize>, Level)> = Vec::new();
        for (index, level) in levels.into_iter().enumerate() {
            let offset = range.start + index;
            match runs.last_mut() {
                Some((run, last)) if *last == level => run.end = offset + 1,
                _ => runs.push((offset..offset + 1, level)),
            }
        }
        let features = [Feature::new(Tag::new(b"ssty"), self.script_level as u32, ..)];
        let features: &[Feature] = if self.script_level > 0 { &features } else { &[] };
        let mut pen = 0.0;
        let line_start = range.start;
        for index in bidi::reorder_visual(&runs.iter().map(|(_, level)| *level).collect::<Vec<_>>()) {
            let (run, level) = &runs[index];
            let right_to_left = level.is_rtl();
            let first = self.pieces.partition_point(|piece| piece.0.end <= run.start);
            let after = self.pieces.partition_point(|piece| piece.0.start < run.end);
            let mut pieces: Vec<&Piece> = self.pieces[first..after].iter().collect();
            if right_to_left {
                pieces.reverse();
            }
            for (range, face, script, object) in pieces {
                let range = range.start.max(run.start)..range.end.min(run.end);
                if let Some(advance) = *object {
                    line.runs.push(ShapedRun { object: true, clusters: vec![range.start], pens: vec![pen], advance, ..ShapedRun::empty(face.clone(), self.size, right_to_left, range) });
                    pen += advance;
                    continue;
                }
                let script = if self.script_level > 0 && takes_math_script(*script) { Script::MATH } else { *script };
                let starts_line = line.runs.is_empty() && range.start == line_start;
                let mut shaped = shape_piece(&self.text, range, face.clone(), script, self.size, right_to_left, features, pen);
                // A combining mark with no base on its line is drawn left of the pen: make room for it,
                // as CoreText does, rather than draw it over whatever comes before.
                if starts_line && !right_to_left && text.chars().next().is_some_and(is_combining) {
                    let overhang = shaped.glyphs.first().and_then(|&glyph| face.ink(glyph)).map_or(0.0, |ink| -ink.x * self.size / face.units_per_em());
                    if overhang > 0.0 {
                        pen = overhang;
                        shaped = shape_piece(&self.text, shaped.range, face.clone(), script, self.size, right_to_left, features, pen);
                    }
                }
                pen += shaped.advance;
                if let Some(ink) = shaped.ink {
                    line.ink = Some(line.ink.map_or(ink, |known| known.union(&ink)));
                }
                line.runs.push(shaped);
            }
        }
        line.width = pen;
        line
    }
}

/// A range of the text with its face and script, and an object's advance.
type Piece = (Range<usize>, Arc<Face>, Script, Option<f64>);

/// Divides `range` at the edges of `inlines`, each part with the advance of the object it is.
fn parts(range: Range<usize>, inlines: &[Inline]) -> Vec<(Range<usize>, Option<f64>)> {
    let mut result = Vec::new();
    let mut start = range.start;
    let first = inlines.partition_point(|inline| inline.range.end <= range.start);
    for inline in inlines[first..].iter().take_while(|inline| inline.range.start < range.end) {
        // The paragraph's levels may divide text on a background, but not an object's one character.
        let inner = inline.range.start.max(range.start)..inline.range.end.min(range.end);
        if start < inner.start {
            result.push((start..inner.start, None));
        }
        start = inner.end;
        result.push((inner, inline.advance));
    }
    if start < range.end {
        result.push((start..range.end, None));
    }
    result
}

impl ShapedRun {
    fn empty(face: Arc<Face>, size: f64, right_to_left: bool, range: Range<usize>) -> Self {
        ShapedRun {
            face,
            size,
            right_to_left,
            object: false,
            range,
            glyphs: Vec::new(),
            positions: Vec::new(),
            clusters: Vec::new(),
            pens: Vec::new(),
            advance: 0.0,
            ink: None,
            slant: 0.0,
        }
    }
}

/// Positions are shaped in this many parts of a design unit.
const SUBUNITS: f64 = 64.0;

/// Scripts that are shaped as OpenType `math` at a script level: those math alphabets use.
fn takes_math_script(script: Script) -> bool {
    [Script::LATIN, Script::GREEK, Script::COMMON, Script::INHERITED, Script::UNKNOWN].contains(&script)
}

#[allow(clippy::too_many_arguments)]
fn shape_piece(
    text: &str,
    range: Range<usize>,
    face: Arc<Face>,
    script: Script,
    size: f64,
    right_to_left: bool,
    features: &[Feature],
    origin: f64,
) -> ShapedRun {
    let mut buffer = Buffer::new();
    for (offset, character) in text[range.clone()].char_indices().filter(|&(_, character)| !is_undrawn(character)) {
        buffer.push(character as u32, (range.start + offset) as u32);
    }
    buffer.set_pre_context(&text[..range.start]);
    buffer.set_post_context(&text[range.end..]);
    buffer.set_direction(if right_to_left { Direction::RightToLeft } else { Direction::LeftToRight });
    buffer.set_script(Some(script));
    // Each character keeps its own cluster, as CoreText's string indices do: a combining mark's
    // glyph maps to the mark, not to its base.
    buffer.set_cluster_level(ClusterLevel::MonotoneCharacters);
    buffer.guess_segment_properties();
    // At the font's own scale harfrust rounds each position to a design unit, where CoreText
    // keeps the fraction a variation gives: shape at 64 times it, as HarfBuzz advises.
    let units_per_em = face.units_per_em();
    let font = ShaperFont::new(face.shaping_font()).with_scale((units_per_em * SUBUNITS) as i32);
    // An empty piece or a font harfrust cannot shape draws nothing, rather than failing the line.
    let plan = face.shaping_plan(buffer.script(), buffer.direction(), features);
    let shaped = harfrust::shape(&font, &mut buffer, ShapeOptions::new().plan(Some(&plan)).features(features)).is_ok();
    let scale = size / (units_per_em * SUBUNITS);
    let mut run = ShapedRun::empty(face.clone(), size, right_to_left, range);
    if !shaped {
        return run;
    }
    let mut pen = 0.0;
    for (info, position) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let glyph = u16::try_from(info.glyph_id).unwrap_or(0);
        let point = Point::new(origin + (pen + position.x_offset as f64) * scale, position.y_offset as f64 * scale);
        if let Some(bounds) = face.ink(glyph).filter(|bounds| bounds.width > 0.0 || bounds.height > 0.0) {
            let em = size / units_per_em;
            let ink = Rect::new(point.x + bounds.x * em, point.y + bounds.y * em, bounds.width * em, bounds.height * em);
            run.ink = Some(run.ink.map_or(ink, |known| known.union(&ink)));
        }
        run.glyphs.push(glyph);
        run.positions.push(point);
        run.clusters.push(info.cluster as usize);
        run.pens.push(origin + pen * scale);
        pen += position.x_advance as f64;
    }
    run.advance = pen * scale;
    run
}
