//! Where in the markup each element and character of a parsed formula is written.

use std::ops::Range;

use crate::error::Error;
use crate::mathml::Node;

/// Where the elements of a parsed formula, and the characters of their text, are in the markup that they
/// were read from. `latex::parse_with_source` and `mathml::parse_with_source` make one.
///
/// An element is given by its index in document order, as [`Link::element`](crate::display::Link::element)
/// is: the root is 0, its first child is 1, and so on. The map is of the tree that the parser returned: one
/// that has elements added or removed since has other indices.
///
/// Every place is an offset in bytes in the text of the document, encoded in UTF-8 and without a byte order
/// mark. A document in another encoding has the offsets that it would have in UTF-8.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceMap {
    elements: Vec<Element>,
    pieces: Vec<Piece>,
}

/// An element's place, and the end of its pieces in the list of them all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Element {
    start: u32,
    end: u32,
    pieces: u32,
}

/// A part of an element's text and what it was read from. Where the two are as long as each other the one is
/// the other, letter for letter, or one character. Any other is read from all of its markup, as the character
/// of an entity or of a command is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Piece {
    text: u32,
    length: u32,
    start: u32,
    end: u32,
}

impl Piece {
    fn text_end(&self) -> u32 {
        self.text + self.length
    }

    fn is_verbatim(&self) -> bool {
        self.end - self.start == self.length
    }

    /// What the part of the piece within `text` was read from.
    fn source(&self, text: &Range<u32>) -> Range<u32> {
        if !self.is_verbatim() {
            return self.start..self.end;
        }
        let at = |place: u32| self.start + place.clamp(self.text, self.text_end()) - self.text;
        at(text.start)..at(text.end)
    }
}

impl SourceMap {
    /// The markup of the element with this index in document order: from the start of its start tag to the
    /// end of its end tag, or the LaTeX that it was made from. `None` when the formula has no such element.
    ///
    /// ```
    /// let (_, map) = math_motif::latex::parse_with_source(br"\frac{a}{b}+1").unwrap();
    /// // math, mfrac, mi, mi, mo, mn
    /// assert_eq!(map.element(1), Some(0..11));
    /// assert_eq!(map.element(3), Some(9..10));
    /// ```
    pub fn element(&self, index: usize) -> Option<Range<usize>> {
        self.elements.get(index).map(|element| element.start as usize..element.end as usize)
    }

    /// The markup of a part of an element's text, given in bytes of that text, as
    /// [`Link::text`](crate::display::Link::text) is. A character that an entity, a character reference or a
    /// LaTeX command stands for has all of it. An empty part is a place between characters, and so is its
    /// markup. `None` when the formula has no such element, or the element has no text.
    ///
    /// ```
    /// let (_, map) = math_motif::latex::parse_with_source(br"\text{a\&b}").unwrap();
    /// assert_eq!(map.text(1, 0..1), Some(6..7));
    /// assert_eq!(map.text(1, 1..2), Some(7..9));
    /// ```
    pub fn text(&self, index: usize, text: Range<usize>) -> Option<Range<usize>> {
        let end = self.elements.get(index)?.pieces as usize;
        let start = index.checked_sub(1).map_or(0, |before| self.elements[before].pieces as usize);
        let pieces = &self.pieces[start..end];
        let last = pieces.last()?.text_end();
        let clamped = |place: usize| u32::try_from(place).unwrap_or(u32::MAX).min(last);
        let (from, to) = (clamped(text.start), clamped(text.end));
        let found = if from >= to {
            let piece = pieces.iter().find(|piece| from <= piece.text_end())?;
            let place = if piece.is_verbatim() {
                piece.source(&(from..from)).start
            } else if from == piece.text {
                piece.start
            } else {
                piece.end
            };
            place..place
        } else {
            let first = pieces.partition_point(|piece| piece.text_end() <= from);
            let after = pieces.partition_point(|piece| piece.text < to);
            let ranges = pieces[first..after].iter().map(|piece| piece.source(&(from..to)));
            ranges.reduce(|a, b| a.start.min(b.start)..a.end.max(b.end))?
        };
        Some(found.start as usize..found.end as usize)
    }

    /// The map with every place, in the markup and in the text of the elements of `root`, in UTF-16 units.
    pub(crate) fn in_utf16(mut self, markup: &str, root: &Node) -> SourceMap {
        let units = Units::new(markup);
        let mut pending = vec![root];
        let mut next = 0;
        for element in &mut self.elements {
            element.start = units.at(element.start as usize) as u32;
            element.end = units.at(element.end as usize) as u32;
            let Some(node) = pending.pop() else { break };
            pending.extend(node.children.iter().rev());
            let own = &mut self.pieces[next..element.pieces as usize];
            next = element.pieces as usize;
            if own.is_empty() {
                continue;
            }
            let text = Units::new(&node.text);
            for piece in own {
                let end = text.at(piece.text_end() as usize) as u32;
                piece.text = text.at(piece.text as usize) as u32;
                piece.length = end - piece.text;
                piece.start = units.at(piece.start as usize) as u32;
                piece.end = units.at(piece.end as usize) as u32;
            }
        }
        self
    }
}

/// Markup that was not read, and where in it the parser found that.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct SourceError {
    /// Why the markup was not read.
    pub error: Error,
    /// The place that is at fault: the start of a command that is not known, or where the parser stopped. It
    /// is an offset as those of a [`SourceMap`] are. `None` where the fault has no one place, as a document
    /// that is too long has none.
    pub offset: Option<usize>,
}

impl SourceError {
    pub(crate) fn new(error: Error, offset: Option<usize>) -> SourceError {
        SourceError { error, offset }
    }

    /// The error with its place in UTF-16 units.
    pub(crate) fn in_utf16(mut self, markup: &str) -> SourceError {
        self.offset = self.offset.map(|offset| Units::new(markup).at(offset));
        self
    }
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for SourceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// How many bytes apart the places are that [`Units`] knows.
const STEP: usize = 256;

/// The UTF-16 units before places in a text, which are found without reading it from the start for each.
struct Units<'a> {
    text: &'a [u8],
    known: Vec<usize>,
}

impl<'a> Units<'a> {
    fn new(text: &'a str) -> Units<'a> {
        let text = text.as_bytes();
        let mut before = 0;
        let known = text.chunks(STEP).map(|chunk| {
            let start = before;
            before += count(chunk);
            start
        });
        let known = known.collect();
        Units { text, known }
    }

    /// The units before the character boundary `place`, in bytes.
    fn at(&self, place: usize) -> usize {
        let place = place.min(self.text.len());
        let step = (place / STEP).min(self.known.len().saturating_sub(1));
        self.known.get(step).map_or(0, |before| before + count(&self.text[step * STEP..place]))
    }
}

/// The UTF-16 units of the characters that start in `bytes` of UTF-8. One of four bytes has two.
fn count(bytes: &[u8]) -> usize {
    bytes.iter().map(|&byte| usize::from(byte & 0xC0 != 0x80) + usize::from(byte >= 0xF0)).sum()
}

/// A [`SourceMap`] while its formula is read.
#[derive(Default)]
pub(crate) struct Recorder {
    elements: Vec<Range<usize>>,
    /// The index of the element that each piece is of. Those of one element are in order.
    pieces: Vec<(u32, Piece)>,
    /// Whether the last piece is the same in the markup.
    verbatim: bool,
}

impl Recorder {
    /// Records the next element in document order, and gives its index.
    pub fn element(&mut self, markup: Range<usize>) -> usize {
        self.elements.push(markup);
        self.elements.len() - 1
    }

    /// Records what `text`, a part of the text of `element`, is read from. A part that `is_verbatim` is the
    /// same in the markup.
    pub fn text(&mut self, element: usize, text: Range<usize>, markup: Range<usize>, is_verbatim: bool) {
        let piece = Piece { text: text.start as u32, length: text.len() as u32, start: markup.start as u32, end: markup.end as u32 };
        if let Some((of, last)) = self.pieces.last_mut().filter(|_| is_verbatim) {
            // A character that is as long as its command is not one with what is after it: in UTF-16 the two
            // may not be as long as each other.
            let follows = last.is_verbatim() && last.text_end() == piece.text && last.end == piece.start;
            if *of == element as u32 && follows && self.verbatim {
                last.length += piece.length;
                last.end = piece.end;
                return;
            }
        }
        self.verbatim = is_verbatim;
        self.pieces.push((element as u32, piece));
    }

    pub fn finish(mut self) -> SourceMap {
        self.pieces.sort_by_key(|&(element, _)| element);
        let mut end = 0;
        let elements = self.elements.iter().enumerate().map(|(index, markup)| {
            end += self.pieces[end..].partition_point(|&(element, _)| element as usize <= index);
            Element { start: markup.start as u32, end: markup.end as u32, pieces: end as u32 }
        });
        SourceMap { elements: elements.collect(), pieces: self.pieces.into_iter().map(|(_, piece)| piece).collect() }
    }
}
