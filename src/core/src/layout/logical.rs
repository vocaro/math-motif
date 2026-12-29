//! Text that runs right to left, broken into lines.
//!
//! The words of left-to-right text are cut from the whole of it shaped. Those of any other are not
//! where they would be on a line of their own: which word is leftmost depends on which words share
//! the line. So a line's part of the text is shaped from its logical range, with the levels the
//! whole paragraph gives it.

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::context::TextFace;
use super::align::{AlignmentEvent, AlignmentKind};
use super::image::Attachment;
use super::lines::{Word, Words};
use super::links::TextSources;
use super::{Context, Engine, MathBox};
use crate::limits;
use crate::text::{self, BaseDirection, Inline};
use crate::variant::Variant;

/// What one layout pass has spent of [`limits::TEXT_WORK`]: lines are shaped for every row that is
/// tried, so the length of the text alone does not bound them.
#[derive(Debug, Default)]
pub(crate) struct TextWork {
    spent: AtomicUsize,
}

impl TextWork {
    /// Spends `count`, or everything when less is left: nothing more is then shaped.
    pub(crate) fn consume(&self, count: usize) -> bool {
        let spent = self.spent.load(Ordering::Relaxed).saturating_add(count);
        self.spent.store(spent.min(limits::TEXT_WORK + 1), Ordering::Relaxed);
        spent <= limits::TEXT_WORK
    }

    /// Whether a quarter is spent.
    pub(crate) fn is_strained(&self) -> bool {
        self.spent.load(Ordering::Relaxed) > limits::TEXT_WORK / 4
    }

    pub(crate) fn is_exhausted(&self) -> bool {
        self.spent.load(Ordering::Relaxed) > limits::TEXT_WORK
    }
}

/// An `mtext`'s text in logical order, to shape any part of.
#[derive(Clone)]
pub(crate) struct LogicalText {
    /// Tells the engine's shaped parts of one text from another's.
    identity: usize,
    text: Arc<str>,
    paragraph: Arc<text::Paragraph>,
    inlines: Arc<[Inline]>,
    attachments: Arc<[Attachment]>,
    context: Context,
    words: Arc<[Range<usize>]>,
    /// The token's `malignmark`: its place in the text, the word it stays with, and its event.
    mark: Option<(usize, Range<usize>, AlignmentEvent)>,
    /// With links, what its characters are of.
    sources: Option<Arc<TextSources>>,
    pub work: Arc<TextWork>,
}

impl fmt::Debug for LogicalText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("LogicalText").field("text", &self.text).field("words", &self.words).finish_non_exhaustive()
    }
}

/// All that the parts of a text with no images in it are drawn from.
#[derive(Clone, PartialEq, Eq, Hash)]
struct TextKey {
    text: Arc<str>,
    size: u64,
    direction: BaseDirection,
    script_level: i32,
    color: [u64; 4],
    track_alignment: bool,
    slant: Option<Variant>,
    face: Option<TextFace>,
    sources: Option<Arc<TextSources>>,
}

/// The texts a formula breaks into lines and the parts of them already shaped. Each pass over the formula
/// breaks the same texts again, and shaping them is most of what that takes, so these outlast a pass.
#[derive(Default)]
pub(crate) struct TextCache {
    texts: HashMap<TextKey, (usize, Arc<text::Paragraph>)>,
    identity: usize,
    /// By the identity of the text and the range of the part.
    parts: HashMap<(usize, usize, usize), MathBox>,
    /// How many bytes of text `parts` are of: no more than one pass may shape.
    length: usize,
}

impl TextCache {
    fn next_identity(&mut self) -> usize {
        self.identity += 1;
        self.identity
    }

    fn keep(&mut self, key: (usize, usize, usize), part: MathBox) {
        self.length += key.2 - key.1;
        if self.length > limits::TEXT_WORK {
            self.parts.clear();
            self.length = key.2 - key.1;
        }
        self.parts.insert(key, part);
    }
}

/// A part of a text, as UTF-8 byte offsets.
#[derive(Clone, Debug)]
pub(crate) struct TextSlice {
    pub source: Arc<LogicalText>,
    pub range: Range<usize>,
}

impl Engine<'_> {
    /// The words of a text at `ranges`, each shaped as a line of its own and placed in logical order.
    /// The last one ends where the whole text does.
    pub(crate) fn logical_words(&mut self, text: &str, ranges: Vec<Range<usize>>, inlines: &[Inline], attachments: &[Attachment], context: &Context, whole: &MathBox) -> Words {
        let key = TextKey {
            text: text.into(),
            size: context.font_size.to_bits(),
            direction: context.direction,
            script_level: context.script_level,
            color: [context.color.red, context.color.green, context.color.blue, context.color.alpha].map(f64::to_bits),
            track_alignment: context.track_alignment,
            slant: context.slant,
            face: context.face.clone(),
            sources: self.text_sources.clone(),
        };
        let text: Arc<str> = key.text.clone();
        let known = if inlines.is_empty() { self.text_cache.texts.get(&key).cloned() } else { None };
        let (identity, paragraph) = known.unwrap_or_else(|| {
            let made = (self.text_cache.next_identity(), Arc::new(self.text_paragraph(&text, inlines, context)));
            if inlines.is_empty() {
                self.text_cache.texts.insert(key, made.clone());
            }
            made
        });
        let space = text.find(' ').map_or(0.0, |offset| paragraph.line(offset..offset + 1).width);
        let source = LogicalText {
            identity,
            text,
            paragraph,
            inlines: inlines.into(),
            attachments: attachments.into(),
            context: context.clone(),
            words: ranges.into(),
            mark: None,
            sources: self.text_sources.clone(),
            work: self.pass.text_work.clone(),
        };
        self.source_words(Arc::new(source), space, whole)
    }

    fn source_words(&mut self, source: Arc<LogicalText>, space: f64, whole: &MathBox) -> Words {
        let mut words: Vec<Word> = Vec::with_capacity(source.words.len());
        let mut x = 0.0;
        for (index, range) in source.words.iter().enumerate() {
            if index > 0 {
                x += space;
            }
            let slice = TextSlice { source: source.clone(), range: range.clone() };
            let content = self.slice_box(&source, range.clone());
            let width = content.width;
            words.push(Word { content, x, space: None, slice: Some(slice) });
            x += width;
        }
        // What follows the text was placed by its whole width: each line applies its own difference.
        if let Some(last) = words.last_mut() {
            last.content.width += whole.width - x;
        }
        Words { words, style: source.context.lines.clone(), item_count: whole.items.len(), work: self.pass.text_work.clone() }
    }

    /// Gives the words of `result` its alignment mark, which is at byte `offset` of their text. A
    /// mark in the space between two words stays with the one it asks for when a break takes that
    /// space.
    pub(crate) fn mark_words(&mut self, result: &mut MathBox, offset: impl FnOnce() -> usize) {
        let Some(words) = result.words.as_ref() else { return };
        let Some(event) = result.alignment.iter().find(|event| event.kind == AlignmentKind::Mark) else { return };
        let Some(source) = words.words.first().and_then(|word| word.slice.as_ref()).map(|slice| slice.source.clone()) else { return };
        let offset = offset();
        let ranges = &source.words;
        let word = if event.token_edge_right {
            ranges.iter().rev().find(|word| word.start < offset).unwrap_or(&ranges[0])
        } else {
            ranges.iter().find(|word| word.end > offset).unwrap_or(&ranges[ranges.len() - 1])
        };
        let space = words.words[1].x - words.words[0].x - words.words[0].content.width;
        let marked = LogicalText { identity: self.text_cache.next_identity(), mark: Some((offset, word.clone(), event.clone())), ..(*source).clone() };
        result.words = Some(Arc::new(self.source_words(Arc::new(marked), space, result)));
    }

    /// `range` of `source` as a line of its own.
    pub(crate) fn slice_box(&mut self, source: &LogicalText, range: Range<usize>) -> MathBox {
        if range.is_empty() {
            return MathBox::default();
        }
        // A part already shaped counts too: assembling long rows over and over must also end.
        if !source.work.consume(source.text[range.clone()].encode_utf16().count()) {
            return MathBox::new(limits::EXTENT + 1.0, 0.0, 0.0);
        }
        let key = (source.identity, range.start, range.end);
        if let Some(known) = self.text_cache.parts.get(&key) {
            return known.clone();
        }
        let line = self.slanted(source.paragraph.line(range.clone()), &source.text, &source.context);
        let outer = std::mem::replace(&mut self.text_sources, source.sources.clone());
        let mut result = self.cut(&line, &source.inlines, &source.attachments, range.clone(), 0.0, line.width, &source.context);
        self.text_sources = outer;
        if source.context.track_alignment {
            let ink = result.spacing_ink().unwrap_or_default();
            let (left, right) = (ink.x.min(0.0), ink.max_x().max(result.width));
            result.alignment.push(AlignmentEvent::new(AlignmentKind::Extent(right - left), left));
        }
        if let Some((offset, word, event)) = &source.mark {
            if range.start <= word.start && range.end >= word.end {
                let x = line.caret((*offset).clamp(range.start, range.end), range.end);
                result.alignment.push(AlignmentEvent { x, ..event.clone() });
            }
        }
        self.text_cache.keep(key, result.clone());
        result
    }
}
