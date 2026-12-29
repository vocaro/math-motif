//! What a layout reports of the elements of its formula: the box of each one that is marked, and with
//! [`Links`], what each drawing command is of.
//!
//! A box says which elements it is by its [frames](super::MathBox::frames), and the elements that draw nothing
//! are apart from it ([`Unseen`]), so that what is drawn is the same with links and without them. What a box
//! draws is by the element of the nearest box around it that says so.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use super::clearance::is_background;
use super::{Links, MathBox, items_ink};
use crate::defaults::Marked;
use crate::display::{Frame, GlyphOrigin, GlyphSource, Item, Link, PlacedElement, Role};
use crate::geometry::{Point, Rect};
use crate::mathml::GLYPH_MARKER;
use crate::text::ShapedRun;

/// The boxes of elements that draw nothing, and those of the boxes placed within. Boxes share them, so that
/// nesting copies none.
#[derive(Clone, Debug, Default)]
pub(crate) struct Unseen {
    frames: Vec<Frame>,
    within: Vec<(Arc<Unseen>, Point)>,
}

impl Unseen {
    /// Each box, where it is.
    pub(crate) fn frames(&self) -> Vec<Frame> {
        let mut found = Vec::new();
        let mut pending = vec![(self, Point::default())];
        while let Some((unseen, origin)) = pending.pop() {
            found.extend(unseen.frames.iter().map(|frame| Frame { rect: frame.rect.offset(origin.x, origin.y), ..*frame }));
            pending.extend(unseen.within.iter().map(|(inner, at)| (&**inner, Point::new(origin.x + at.x, origin.y + at.y))));
        }
        found
    }
}

impl From<Vec<Frame>> for Unseen {
    fn from(frames: Vec<Frame>) -> Self {
        Unseen { frames, within: Vec::new() }
    }
}

/// The element that draws what is in a box with these frames, and in no box in it that says otherwise.
pub(crate) fn drawer(frames: &[Frame]) -> Option<usize> {
    frames.iter().find(|frame| matches!(frame.role, Role::Whole | Role::Drawer)).map(|frame| frame.element)
}

/// The frames of a box that `drawer` draws what is in, and that is no element's.
pub(crate) fn drawn_by(drawer: Option<usize>) -> Vec<Frame> {
    drawer.map(Frame::drawer).into_iter().collect()
}

impl MathBox {
    /// Keeps the boxes of the elements in `child`, placed at `at`, that nothing drawn has.
    pub(crate) fn keep_unseen(&mut self, child: &MathBox, at: Point) {
        let mut keep = |unseen: Arc<Unseen>| Arc::make_mut(self.unseen.get_or_insert_default()).within.push((unseen, at));
        if let Some(unseen) = &child.unseen {
            keep(unseen.clone());
        }
        if !child.draws() && !child.frames.is_empty() {
            keep(Arc::new(Unseen::from(child.frames.clone())));
        }
    }

    /// Forgets the elements in the box, for one that is in a phantom.
    pub(crate) fn forget_elements(&mut self) {
        self.frames.clear();
        self.unseen = None;
    }
}

/// The elements of `marked` that a row places, in document order, and what each of its commands is of.
/// `content` is the row.
pub(super) fn report(content: &MathBox, marked: &[Marked], links: Links) -> (Vec<PlacedElement>, Vec<Link>) {
    let placed = |frame: Frame| {
        marked.get(frame.element).map(|element| PlacedElement {
            index: element.index,
            id: element.id.clone(),
            href: element.href.clone(),
            frame: frame.rect,
            order: element.index.unwrap_or(frame.element),
        })
    };
    if marked.is_empty() || content.phantom {
        return Default::default();
    }
    let mut found = content.frames.clone();
    if links == Links::Off {
        crate::display::frames(&content.items, Point::default(), &mut found);
        let mut blanks = content.unseen.as_ref().map(|unseen| unseen.frames()).unwrap_or_default();
        blanks.sort_by_key(|frame| frame.element);
        blanks.dedup();
        found.extend(blanks);
        // The sort keeps the boxes of one element in the order they are drawn.
        found.sort_by_key(|frame| frame.element);
        return (found.into_iter().filter_map(placed).collect(), Vec::new());
    }
    found.extend(content.unseen.iter().flat_map(|unseen| unseen.frames()));
    let mut parts: BTreeMap<usize, Rect> = BTreeMap::new();
    let result = linked(content, marked, links, &mut found, &mut parts);
    found.retain(|frame| match frame.role {
        Role::Drawer => false,
        Role::Piece => {
            join(&mut parts, frame.element, frame.rect);
            false
        }
        _ => true,
    });
    found.extend(parts.into_iter().map(|(element, rect)| Frame::new(element, rect, Role::Part)));
    let index = |frame: &Frame| marked.get(frame.element).and_then(|element| element.index);
    found.sort_by_key(index);
    found.dedup_by(|a, b| index(a) == index(b) && a.rect == b.rect);
    (found.into_iter().filter_map(placed).collect(), result)
}

fn join(parts: &mut BTreeMap<usize, Rect>, element: usize, rect: Rect) {
    parts.entry(element).and_modify(|known| *known = known.union(&rect)).or_insert(rect);
}

/// What each command of `content` is of. Adds the frames in it to `found`, and to `parts` what is drawn for an
/// element that has no box.
fn linked(content: &MathBox, marked: &[Marked], links: Links, found: &mut Vec<Frame>, parts: &mut BTreeMap<usize, Rect>) -> Vec<Link> {
    // What nothing says the element of is the formula's.
    let element = |drawer: Option<usize>| drawer.and_then(|drawer| marked.get(drawer)?.index).unwrap_or(0);
    let mut result: Vec<Link> = Vec::new();
    let mut command = 0;
    let mut backgrounds: Vec<(usize, Rect)> = Vec::new();
    let mut pending: Vec<(&[Item], usize, Point, Option<usize>)> = vec![(&content.items, 0, Point::default(), drawer(&content.frames))];
    while let Some((items, next, origin, by)) = pending.last_mut() {
        let (items, here, origin, by) = (*items, *next, *origin, *by);
        *next += 1;
        let Some(item) = items.get(here) else {
            pending.pop();
            continue;
        };
        if let Item::Group { items, at, frames } = item {
            let origin = Point::new(origin.x + at.x, origin.y + at.y);
            found.extend(frames.iter().map(|frame| Frame { rect: frame.rect.offset(origin.x, origin.y), ..*frame }));
            pending.push((items, 0, origin, drawer(frames).or(by)));
            continue;
        }
        let ink = items_ink(std::slice::from_ref(item)).unwrap_or_default().offset(origin.x, origin.y);
        let background = background_drawer(items, here);
        backgrounds.extend(background.map(|element| (element, ink)));
        let by = background.or(by);
        let whole = Link { command, glyphs: 0..0, element: element(by), text: None, frame: ink };
        command += 1;
        let Item::Glyphs(run) = item else {
            // A stretched operator that the font has no glyphs for is drawn with lines.
            let is_drawn = links == Links::Characters && background.is_none() && matches!(item, Item::Rect(..) | Item::Path { .. });
            let text = by.filter(|_| is_drawn).and_then(|by| marked.get(by)?.operator).map(|length| 0..length);
            result.push(Link { text, ..whole });
            continue;
        };
        for origins in run.origins.iter().flat_map(|origins| origins.iter()) {
            if let GlyphSource::Element(other) = origins.source {
                join(parts, other, origins.rect.offset(origin.x, origin.y));
            }
        }
        if links != Links::Characters || run.glyphs.is_empty() {
            result.push(whole);
            continue;
        }
        let Some(origins) = &run.origins else {
            result.push(Link { glyphs: 0..run.glyphs.len(), ..whole });
            continue;
        };
        let mut start = 0;
        // The glyphs of one character are together.
        for glyphs in origins.chunk_by(|a, b| a.source == b.source) {
            let end = start + glyphs.len();
            // White space has no ink, and its place counts only where nothing else is drawn.
            let inked = glyphs.iter().filter(|glyph| glyph.rect.height > 0.0).map(|glyph| glyph.rect).reduce(|a, b| a.union(&b));
            let frame = inked.unwrap_or_else(|| glyphs.iter().map(|glyph| glyph.rect).reduce(|a, b| a.union(&b)).unwrap_or_default());
            let (element, text) = match glyphs[0].source {
                GlyphSource::Text(from, to) => (whole.element, Some(from as usize..to as usize)),
                GlyphSource::Element(other) => (element(Some(other)), None),
                GlyphSource::Nothing => (whole.element, None),
            };
            result.push(Link { command: whole.command, glyphs: start..end, element, text, frame: frame.offset(origin.x, origin.y) });
            start = end;
        }
    }
    // A box that is put together from what is drawn also covers the background behind that.
    for (element, rect) in backgrounds {
        if let Some(part) = parts.get_mut(&element) {
            *part = part.union(&rect);
        }
    }
    result
}

/// The element whose background the one of `items` at `index` is.
pub(super) fn background_drawer(items: &[Item], index: usize) -> Option<usize> {
    if !is_background(items, index) {
        return None;
    }
    let Some(Item::Group { frames, .. }) = items.get(index + 1) else { return None };
    drawer(frames)
}

/// What each character of a text that is drawn is of.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct TextSources {
    /// Where each character starts in the text, in bytes.
    starts: Vec<usize>,
    sources: Vec<GlyphSource>,
}

impl TextSources {
    /// The sources of the characters of `text`, in order. One without a source is of nothing.
    pub(crate) fn new(text: &str, sources: &[GlyphSource]) -> Self {
        let starts: Vec<usize> = text.char_indices().map(|(start, _)| start).collect();
        let mut sources = sources.to_vec();
        sources.resize(starts.len(), GlyphSource::Nothing);
        TextSources { starts, sources }
    }

    /// What the characters in `range` are of: the part of the element's text that covers them.
    fn of(&self, range: Range<usize>) -> GlyphSource {
        let characters = self.starts.partition_point(|&start| start < range.start)..self.starts.partition_point(|&start| start < range.end);
        covering(&self.sources[characters])
    }

    /// What the glyphs of `run` in `glyphs` are of, with their boxes from `x`.
    pub(crate) fn origins(&self, run: &ShapedRun, glyphs: Range<usize>, x: f64) -> Arc<Vec<GlyphOrigin>> {
        let origin = |index: usize| {
            let cluster = run.clusters[index];
            // A glyph is of the characters up to the next that has one of its own.
            let end = if run.right_to_left {
                run.clusters[..index].iter().rev().find(|&&other| other > cluster)
            } else {
                run.clusters[index + 1..].iter().find(|&&other| other > cluster)
            };
            let pen = run.pens[index];
            let after = run.pens.get(index + 1).copied().unwrap_or(run.pens[0] + run.advance);
            let position = run.positions[index];
            let ink = run.glyph_ink(index).map(|ink| ink.offset(position.x, position.y));
            GlyphOrigin { source: self.of(cluster..end.copied().unwrap_or(run.range.end)), rect: widened(ink, pen, after).offset(-x, 0.0) }
        };
        Arc::new(glyphs.map(origin).collect())
    }
}

/// `ink` made as wide as from `start` to `end`.
fn widened(ink: Option<Rect>, start: f64, end: f64) -> Rect {
    let (start, end) = (start.min(end), start.max(end));
    match ink {
        Some(ink) => {
            let left = ink.x.min(start);
            Rect::new(left, ink.y, ink.max_x().max(end) - left, ink.height)
        }
        None => Rect::new(start, 0.0, end - start, 0.0),
    }
}

/// The part of an element's text that has all of `sources`.
pub(crate) fn covering(sources: &[GlyphSource]) -> GlyphSource {
    let mut result = GlyphSource::Nothing;
    for &source in sources {
        result = match (result, source) {
            (GlyphSource::Text(start, end), GlyphSource::Text(from, to)) => GlyphSource::Text(start.min(from), end.max(to)),
            (GlyphSource::Nothing, source) => source,
            (known, _) => known,
        };
    }
    result
}

/// Gives the runs among `items` that say nothing of their glyphs `source`: a symbol drawn with variants or
/// parts, whatever it is made of. `width` is that of the box they are in.
pub(crate) fn assign(items: &mut Vec<Item>, source: GlyphSource, width: f64) {
    let is_only = items.len() == 1;
    for item in items {
        match item {
            Item::Glyphs(run) if run.origins.is_none() => {
                let rect = if is_only && run.glyphs.len() == 1 { widened(Some(run.ink), 0.0, width) } else { run.ink };
                run.origins = Some(Arc::new(vec![GlyphOrigin { source, rect }; run.glyphs.len()]));
            }
            Item::Group { items, .. } => assign(Arc::make_mut(items), source, 0.0),
            _ => {}
        }
    }
}

/// What each character of `drawn` is of, where that is what is left of `text` once its white space is collapsed
/// and characters of it are left out. A space is of all the white space it stands for.
pub(crate) fn sources(text: &str, drawn: &str) -> Vec<GlyphSource> {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
    let is_same = |written: char, drawn: char| written == drawn || matches!((written, drawn), ('-', '\u{2212}') | ('\'', '\u{2032}'));
    let mut characters = text.char_indices().map(|(start, character)| (start as u32, (start + character.len_utf8()) as u32, character)).peekable();
    // A marker that is drawn is not among the white space before it.
    let has_marker = drawn.contains(GLYPH_MARKER);
    let mut result = Vec::with_capacity(drawn.len());
    for character in drawn.chars() {
        let mut source = GlyphSource::Nothing;
        while let Some(&(start, end, written)) = characters.peek() {
            if character == ' ' && written == GLYPH_MARKER && !has_marker || character != ' ' && !is_same(written, character) {
                characters.next();
                continue;
            }
            if character != ' ' {
                characters.next();
                source = GlyphSource::Text(start, end);
                break;
            }
            if !is_space(written) {
                break;
            }
            characters.next();
            source = covering(&[source, GlyphSource::Text(start, end)]);
        }
        result.push(source);
    }
    result
}

/// `sources` of a text with characters put in it that are of nothing: `with` is the text then.
pub(crate) fn with_added(text: &str, sources: Vec<GlyphSource>, with: &str) -> Vec<GlyphSource> {
    let mut written = text.chars().zip(sources).peekable();
    with.chars().map(|character| written.next_if(|&(next, _)| next == character).map_or(GlyphSource::Nothing, |(_, source)| source)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_found_in_the_text_they_are_from() {
        let found = |text: &str, drawn: &str| -> Vec<String> {
            let part = |source| match source {
                GlyphSource::Text(start, end) => text[start as usize..end as usize].to_string(),
                _ => "none".to_string(),
            };
            sources(text, drawn).into_iter().map(part).collect()
        };
        assert_eq!(found("  a \n\t\u{E9} ", "a \u{E9}"), ["a", " \n\t", "\u{E9}"]);
        assert_eq!(found(" a", " a "), [" ", "a", "none"]);
        assert_eq!(found("-", "\u{2212}"), ["-"]);
        assert_eq!(found("x\u{FFFC}y", "xy"), ["x", "y"]);
        assert_eq!(found("x \u{FFFC}\ny", "x \u{FFFC} y"), ["x", " ", "\u{FFFC}", "\n", "y"]);
    }

    #[test]
    fn what_is_added_to_a_text_is_of_nothing() {
        let sources = sources("a\"b", "a\"b");
        assert_eq!(with_added("a\"b", sources.clone(), "a\\\"b"), [sources[0], GlyphSource::Nothing, sources[1], sources[2]]);
    }
}
