//! How far apart the ink of two boxes is, side by side. A box's width allows for the slant of its last
//! glyph on the right, but not for ink past its left edge, and says nothing of ink that leans across.

use super::fraction::flattened;
use super::{Engine, MathBox, items_ink};
use crate::display::{Color, Item};
use crate::geometry::{Affine, Path, Point, Rect};

/// The bands of height that ink is compared in are this part of an em, and at most this many.
const BAND: f64 = 0.01;
const BANDS: usize = 512;
/// What rounding may put past a box's edge, in points.
const SLACK: f64 = 1e-6;

/// The farthest ink to one side, in each band of height.
struct Profile {
    bottom: f64,
    band: f64,
    /// 1 for the right edge, -1 for the left: the edges are kept times this.
    side: f64,
    edges: Vec<f64>,
}

impl Profile {
    fn new(bottom: f64, height: f64, em: f64, side: f64) -> Profile {
        let count = ((height / (em * BAND)).ceil() as usize).clamp(1, BANDS);
        Profile { bottom, band: height / count as f64, side, edges: vec![f64::NEG_INFINITY; count] }
    }

    /// Adds a line drawn with a pen that reaches `pen` past it.
    fn include(&mut self, a: Point, b: Point, pen: f64) {
        let (low, high) = if a.y <= b.y { (a, b) } else { (b, a) };
        let last = self.edges.len() as f64 - 1.0;
        let (from, to) = (((low.y - pen - self.bottom) / self.band).floor(), ((high.y + pen - self.bottom) / self.band).floor());
        if to < 0.0 || from > last {
            return;
        }
        let at = |y: f64| if high.y > low.y { low.x + (high.x - low.x) * ((y - low.y) / (high.y - low.y)).clamp(0.0, 1.0) } else { low.x };
        for index in from.max(0.0) as usize..=to.min(last) as usize {
            let floor = self.bottom + index as f64 * self.band;
            let (start, end) = (at(floor - pen), at(floor + self.band + pen));
            let mut edge = (start * self.side).max(end * self.side);
            if high.y <= low.y {
                edge = edge.max(high.x * self.side);
            }
            self.edges[index] = self.edges[index].max(edge + pen);
        }
    }
}

impl Engine<'_> {
    /// Zero unless the ink of `left` and `right` meets at some height; then how much farther right
    /// `right` has to be for them to be `clearance` apart. Ink that is only close stays where the font's
    /// metrics put it, and so does what is placed past its own box, as a negative space or a narrower
    /// `mpadded` does on purpose. Each box is given with its place.
    pub(crate) fn shortfall(&self, left: (&MathBox, Point), right: (&MathBox, Point), clearance: f64, em: f64) -> f64 {
        let ink = |(part, at): (&MathBox, Point)| foreground_ink(part.clearance_items()).map(|ink| ink.offset(at.x, at.y));
        let (Some(left_ink), Some(right_ink)) = (ink(left), ink(right)) else { return 0.0 };
        let bottom = left_ink.y.max(right_ink.y);
        let height = left_ink.max_y().min(right_ink.max_y()) - bottom;
        // Most boxes are apart as a whole, which needs no outlines.
        let is_apart = right_ink.x >= left_ink.max_x();
        if is_apart || !(height > 0.0 && height.is_finite() && em > 0.0) {
            return 0.0;
        }
        let mut edges = (Profile::new(bottom, height, em, 1.0), Profile::new(bottom, height, em, -1.0));
        self.profile(left, &mut edges.0, right_ink.x);
        self.profile(right, &mut edges.1, left_ink.max_x());
        let overlap = edges.0.edges.iter().zip(&edges.1.edges).map(|(left, right)| left + right).fold(0.0, f64::max);
        if overlap > 0.0 && overlap.is_finite() { overlap + clearance } else { 0.0 }
    }

    /// Whether everything in a box of glyphs has an outline to measure, not only a rectangle of ink.
    pub(crate) fn has_outlines(&self, part: &MathBox) -> bool {
        part.items.iter().all(|item| match item {
            Item::Glyphs(run) => run.glyphs.iter().all(|&glyph| self.fonts.faces[run.font].outline(glyph).is_some()),
            _ => true,
        })
    }

    /// Adds to `profile` what a box draws that reaches past `limit` on the profile's side.
    fn profile(&self, (part, at): (&MathBox, Point), profile: &mut Profile, limit: f64) {
        let top = profile.bottom + profile.band * profile.edges.len() as f64;
        let mut pending: Vec<(&[Item], Point)> = part.clearance_items().map(|items| (items, at)).to_vec();
        let side = profile.side;
        // How far a point is past the box on the profile's side.
        let past = |x: f64| if side > 0.0 { x - at.x - part.width } else { at.x - x };
        while let Some((items, origin)) = pending.pop() {
            for item in foreground(items) {
                if let Item::Group { items, at, .. } = item {
                    pending.push((items, Point::new(origin.x + at.x, origin.y + at.y)));
                    continue;
                }
                let Some(ink) = items_ink(std::slice::from_ref(item)).map(|ink| ink.offset(origin.x, origin.y)) else { continue };
                let reaches = if profile.side > 0.0 { ink.max_x() > limit } else { ink.x < limit };
                if !reaches || ink.max_y() < profile.bottom || ink.y > top {
                    continue;
                }
                let pen = match item {
                    Item::Path { line_width, .. } | Item::Dashes { line_width, .. } => *line_width,
                    _ => 0.0,
                };
                if !matches!(item, Item::Glyphs(_)) && past(if side > 0.0 { ink.max_x() } else { ink.x }) > pen + SLACK {
                    continue;
                }
                let place = Affine::translation(origin.x, origin.y);
                let mut include = |path: &Path, pen: f64| {
                    for (a, b) in flattened(path) {
                        profile.include(a, b, pen);
                    }
                };
                match item {
                    Item::Glyphs(run) => {
                        let face = &self.fonts.faces[run.font];
                        let scale = run.size / face.units_per_em();
                        let mut has_outlines = true;
                        for (&glyph, position) in run.glyphs.iter().zip(&run.positions) {
                            let Some(outline) = face.outline(glyph) else {
                                // A space has neither.
                                has_outlines &= face.ink(glyph).is_none();
                                continue;
                            };
                            // Ink may reach past a glyph's advance, but the advance not past the box.
                            let advance = face.advance(glyph).unwrap_or(0.0) * scale * run.glyph_transform.map_or(1.0, |transform| transform.a);
                            let start = origin.x + position.x;
                            if run.reflection_width.is_none() && past(if side > 0.0 { start + advance } else { start }) > SLACK {
                                continue;
                            }
                            let mut to = Affine::scale(scale, scale).then(&run.glyph_transform.unwrap_or(Affine::IDENTITY)).then(&Affine::translation(position.x, position.y));
                            if let Some(width) = run.reflection_width {
                                to = to.then(&Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: width, ty: 0.0 });
                            }
                            include(&outline.transformed(&to.then(&place)), 0.0);
                        }
                        if !has_outlines {
                            include(&rectangle(ink), 0.0);
                        }
                    }
                    Item::Path { path, line_width, fill, .. } => include(&path.transformed(&place), if *fill { 0.0 } else { line_width / 2.0 }),
                    Item::Dashes { path, line_width, .. } => include(&path.transformed(&place), line_width / 2.0),
                    _ => include(&rectangle(ink), 0.0),
                }
            }
        }
    }
}

/// A background as a box draws it: its rectangle, then an empty group, which nothing else is and which
/// draws nothing. It tells the rectangle from a bar or a rule, which are ink to keep clear of.
pub(crate) fn background_items(rect: Rect, color: Color) -> [Item; 2] {
    [Item::Rect(rect, color), Item::Group { items: Default::default(), at: Point::default(), frames: Vec::new() }]
}

/// Those of `items` that are no background.
pub(super) fn foreground(items: &[Item]) -> impl Iterator<Item = &Item> {
    let marks = |item: Option<&Item>| matches!(item, Some(Item::Group { items, .. }) if items.is_empty());
    items.iter().enumerate().filter(move |&(index, item)| !(marks(Some(item)) || matches!(item, Item::Rect(..)) && marks(items.get(index + 1)))).map(|(_, item)| item)
}

/// The union of what the items of `lists` draw over their backgrounds, from their origin.
fn foreground_ink(lists: [&[Item]; 2]) -> Option<Rect> {
    let mut ink: Option<Rect> = None;
    let mut pending = lists.map(|items| (items, Point::default())).to_vec();
    while let Some((items, origin)) = pending.pop() {
        for item in foreground(items) {
            if let Item::Group { items, at, .. } = item {
                pending.push((items, Point::new(origin.x + at.x, origin.y + at.y)));
            } else if let Some(rect) = items_ink(std::slice::from_ref(item)) {
                let rect = rect.offset(origin.x, origin.y);
                ink = Some(ink.map_or(rect, |ink| ink.union(&rect)));
            }
        }
    }
    ink
}

fn rectangle(rect: Rect) -> Path {
    let mut path = Path::new();
    path.add_rect(rect);
    path
}
