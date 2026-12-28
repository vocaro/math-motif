//! Italics that no character stands for: Unicode has no italic digits, nor italic forms of letters
//! such as é. Where a `mathvariant` asks for them, the upright glyphs are slanted as the math font's
//! own italic letters are.

use super::{Context, Engine};
use crate::geometry::{Affine, PathElement, Point, Rect};
use crate::text::{ShapedLine, ShapedRun, is_combining};
use crate::variant::Variant;

/// How far a slanted glyph leans, in x for each y, where the font's italic letters do not say.
const SLANT: f64 = 0.2;

/// The transform that slants a glyph about its origin.
pub(super) fn slanting(slant: f64) -> Option<Affine> {
    (slant != 0.0).then_some(Affine { c: slant, ..Affine::IDENTITY })
}

impl ShapedRun {
    /// The ink of the glyph at `index` where the run draws it, but for its position, in points.
    pub(super) fn glyph_ink(&self, index: usize) -> Option<Rect> {
        let glyph = self.glyphs[index];
        let scale = self.size / self.face.units_per_em();
        let bounds = self.face.ink(glyph).filter(|bounds| bounds.width > 0.0 || bounds.height > 0.0)?;
        let ink = Rect::new(bounds.x * scale, bounds.y * scale, bounds.width * scale, bounds.height * scale);
        let Some(slanting) = slanting(self.slant) else { return Some(ink) };
        let transform = Affine::scale(scale, scale).then(&slanting);
        // Without an outline, the ink is no wider than its box slanted.
        let boxed = Rect::new(ink.x + self.slant * ink.y, ink.y, ink.width + self.slant * ink.height, ink.height);
        Some(self.face.outline(glyph).and_then(|outline| outline.transformed(&transform).bounds()).unwrap_or(boxed))
    }
}

impl Engine<'_> {
    /// `line`, shaped from `text`, with a run of their own for the characters that the context's
    /// variant slants. Advances stay as they are, as do right-to-left runs.
    pub(super) fn slanted(&self, mut line: ShapedLine, text: &str, context: &Context) -> ShapedLine {
        let Some(variant) = context.variant.filter(|variant| variant.is_italic()) else { return line };
        if !text.chars().any(Variant::is_slanted) {
            return line;
        }
        let slant = self.slant(variant);
        let mut runs = Vec::with_capacity(line.runs.len());
        for run in line.runs {
            if run.object || run.right_to_left || run.glyphs.is_empty() {
                runs.push(run);
                continue;
            }
            let mut slants: Vec<bool> = Vec::with_capacity(run.clusters.len());
            for &cluster in &run.clusters {
                // A mark goes with the character it is on.
                let character = text[cluster..].chars().next().filter(|&character| !is_combining(character));
                slants.push(character.map_or_else(|| slants.last() == Some(&true), Variant::is_slanted));
            }
            let mut start = 0;
            for part in slants.chunk_by(|left, right| left == right) {
                let end = start + part.len();
                runs.push(piece(&run, start..end, if part[0] { slant } else { 0.0 }));
                start = end;
            }
        }
        line.runs = runs;
        line.ink = line.runs.iter().filter_map(|run| run.ink).reduce(|left, right| left.union(&right));
        line
    }

    /// How far the font's own italic letters lean in a variant's style: the slope of the stems of its I.
    fn slant(&self, variant: Variant) -> f64 {
        let face = &self.fonts.primary;
        let Some(outline) = face.glyph(variant.apply_char('I')).and_then(|glyph| face.outline(glyph)) else { return SLANT };
        let Some(height) = outline.bounds().map(|bounds| bounds.height) else { return SLANT };
        let (mut start, mut at) = (Point::default(), Point::default());
        let mut stem = (height / 2.0, SLANT);
        for element in &outline.elements {
            let (end, is_straight) = match *element {
                PathElement::MoveTo(point) => {
                    start = point;
                    (point, false)
                }
                PathElement::LineTo(point) => (point, true),
                PathElement::QuadTo(_, point) | PathElement::CurveTo(_, _, point) => (point, false),
                PathElement::Close => (start, true),
            };
            let rise = (end.y - at.y).abs();
            if is_straight && rise > stem.0 {
                stem = (rise, (end.x - at.x) / (end.y - at.y));
            }
            at = end;
        }
        // An I that is upright or nearly flat is no italic one.
        if (0.05..=0.5).contains(&stem.1) { stem.1 } else { SLANT }
    }
}

/// The glyphs of `run` at `glyphs`, slanted by `slant`, as a run of their own.
fn piece(run: &ShapedRun, glyphs: std::ops::Range<usize>, slant: f64) -> ShapedRun {
    let (is_first, is_last) = (glyphs.start == 0, glyphs.end == run.glyphs.len());
    let end = if is_last { run.pens[0] + run.advance } else { run.pens[glyphs.end] };
    let mut piece = ShapedRun {
        range: if is_first { run.range.start } else { run.clusters[glyphs.start] }..if is_last { run.range.end } else { run.clusters[glyphs.end] },
        glyphs: run.glyphs[glyphs.clone()].to_vec(),
        // About the line's baseline, so that a raised mark stays over its letter.
        positions: run.positions[glyphs.clone()].iter().map(|at| Point::new(at.x + slant * at.y, at.y)).collect(),
        clusters: run.clusters[glyphs.clone()].to_vec(),
        pens: run.pens[glyphs.clone()].to_vec(),
        advance: end - run.pens[glyphs.start],
        slant,
        ink: None,
        ..run.clone()
    };
    piece.ink = (0..piece.glyphs.len())
        .filter_map(|index| Some(piece.glyph_ink(index)?.offset(piece.positions[index].x, piece.positions[index].y)))
        .reduce(|left, right| left.union(&right));
    piece
}
