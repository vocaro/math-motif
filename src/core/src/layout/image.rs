//! `mglyph`: an image that stands for a character no font has, among a token's text (MathML 3,
//! 3.2.1.2), also as the whole of an `mo`, which then stretches as an operator does.
//!
//! The host gives each image's size and metrics by its `src` ([`Images`]) and draws it where the
//! display list says; layout never sees its pixels. Without one, an `mglyph` with MathML 2's
//! `fontfamily` and `index` is that glyph of that font, and any other is its `alt` text. It is
//! styled by where it stands, as a character is: only its `mathbackground` is its own.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::align::AlignmentKind;
use super::clearance::background_items;
use super::lines::Linebreak;
use super::links::{TextSources, sources};
use super::slant::slanting;
use super::token::{has_glyph, operator_text};
use super::{Context, Embellishment, Engine, Fill, Links, MathBox, OperatorProperties, Stretch, TEXT_LENGTH};
use crate::defaults::TEXT;
use crate::display::{Frame, GlyphRun, GlyphSource, Item};
use crate::error::Error;
use crate::font::Face;
use crate::geometry::{Affine, Point, Rect};
use crate::limits::{EXTENT, Limit};
use crate::mathml::{GLYPH_MARKER, Node};
use crate::operator::{self, Flags};
use crate::semantics::{boolean, glyph_alt, keep_markers, normalized, unmarked};
use crate::text::{self, Inline, ShapedLine};
use crate::variant::Variant;

/// Drawn for an `mglyph` with neither an image nor `alt`: U+25AF WHITE VERTICAL RECTANGLE.
const MISSING_GLYPH: &str = "\u{25AF}";

/// The axis along which an `mo` that is an image stretches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StretchDirection {
    /// Along the line, as an arrow over a base stretches.
    Horizontal,
    /// Across the line, as a fence stretches.
    Vertical,
}

/// What layout needs to know of an `mglyph`'s image, in points at its own size. Make one with
/// [`Image::new`] and the `with_` functions, or set its fields.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[non_exhaustive]
pub struct Image {
    /// The image's width. An image whose width or height is not finite and positive takes no
    /// space and is not drawn.
    pub width: f64,
    /// The image's height.
    pub height: f64,
    /// For an `mo` that is this image alone.
    pub stretch_direction: Option<StretchDirection>,
    /// Added after the image, and where a superscript starts. Like the accent's place, it is
    /// ignored unless it is from zero through the width.
    pub italic_correction: Option<f64>,
    /// Where an accent centers over the image, from its left edge.
    pub top_accent_attachment: Option<f64>,
}

impl Image {
    /// An image of this size that does not stretch and has no italic correction or accent place.
    pub fn new(width: f64, height: f64) -> Self {
        Image { width, height, ..Image::default() }
    }

    /// The image, stretching along `direction` where it is the whole of an `mo`.
    pub fn with_stretch_direction(mut self, direction: StretchDirection) -> Self {
        self.stretch_direction = Some(direction);
        self
    }

    /// The image with `correction` after it.
    pub fn with_italic_correction(mut self, correction: f64) -> Self {
        self.italic_correction = Some(correction);
        self
    }

    /// The image with accents centered `x` from its left edge.
    pub fn with_top_accent_attachment(mut self, x: f64) -> Self {
        self.top_accent_attachment = Some(x);
        self
    }

    fn within(&self, value: Option<f64>) -> Option<f64> {
        value.filter(|&value| value >= 0.0 && value <= self.width)
    }
}

/// The images a host has, by `src` exactly as the markup has it.
pub type Images = HashMap<String, Image>;

/// What stands at a marker in a token's text.
#[derive(Clone)]
pub(crate) struct Attachment {
    content: MathBox,
    /// An `alt` on its own `mathbackground`, which an `mtext` may break inside: its text as drawn.
    pub alt: Option<(String, Fill)>,
}

impl Attachment {
    /// An image of no size has no extents to count.
    fn is_empty(&self) -> bool {
        self.content.width == 0.0 && self.content.items.is_empty()
    }
}

/// A token's normalized text with its `mglyph`s resolved.
pub(crate) struct TokenContent {
    /// A marker for each attachment, in step with them, and the `alt` of the other `mglyph`s.
    pub text: String,
    pub attachments: Vec<Attachment>,
    /// How many characters of `text` are before the token's `malignmark`.
    pub mark: usize,
    /// With links, what each character of `text` is of.
    pub sources: Option<Vec<GlyphSource>>,
}

/// Where the caret is before each character of a token's text, by its index.
pub(crate) type Caret = Box<dyn Fn(usize) -> f64>;

/// The text of a token with a marker for each `mglyph`, and those `mglyph`s. The nth marker is the
/// nth `mglyph`; in a tree a host built, `mglyph`s beyond the markers follow the text and a marker
/// beyond the `mglyph`s is dropped. They pair before white space collapses, so it collapses around
/// what is drawn.
pub(crate) fn paired_text(token: &Node, trimming: bool) -> (String, Vec<&Node>) {
    let glyphs: Vec<&Node> = token.children.iter().filter(|child| child.name == "mglyph").collect();
    let mut text = keep_markers(&token.text, glyphs.len());
    let markers = text.chars().filter(|&c| c == GLYPH_MARKER).count();
    text.extend(std::iter::repeat_n(GLYPH_MARKER, glyphs.len() - markers));
    (normalized(&text, trimming), glyphs)
}

/// How many characters of a token's paired text are before its first `malignmark`: normalizing the
/// text may have moved it. Without a mark or its offset, all of them.
fn mark_offset(token: &Node, text: &str, trimming: bool, glyphs: usize) -> usize {
    let length = text.chars().count();
    let Some(offset) = token.children.iter().find(|child| child.name == "malignmark").and_then(|mark| mark.token_text_offset) else {
        return length;
    };
    let mut end = offset.min(token.text.len());
    while !token.text.is_char_boundary(end) {
        end -= 1;
    }
    let before = normalized(&keep_markers(&token.text[..end], glyphs), false);
    (before.chars().count() - usize::from(trimming && before.starts_with(' '))).min(length)
}

impl Engine<'_> {
    /// A token's text with its `mglyph`s resolved, and an `mo`'s as [`operator_text`] draws it. An
    /// `alt` there is left as written: it describes an image, and names no operator.
    pub(crate) fn token_content(&mut self, token: &Node, trimming: bool, counting_glyphs: bool, context: &Context) -> Result<TokenContent, Error> {
        let (mut paired, glyphs) = paired_text(token, trimming);
        let paired_mark = mark_offset(token, &paired, trimming, glyphs.len());
        if token.name == "mo" {
            let (typed, drawn) = (normalized(&unmarked(&token.text), true), operator_text(token));
            if typed != drawn {
                paired = paired.replace(&typed, &drawn);
            }
        }
        let written = self.part_sources.take().or_else(|| self.element_sources(token, &paired));
        if glyphs.is_empty() {
            return Ok(TokenContent { text: paired, attachments: Vec::new(), mark: paired_mark, sources: written });
        }
        let mut sources = written.as_ref().map(|_| Vec::new());
        if counting_glyphs {
            self.count_nodes(glyphs.len())?;
        }
        let mut remaining = glyphs.into_iter();
        let (mut text, mut attachments, mut mark) = (String::new(), Vec::new(), None);
        let (mut drawn, mut alt_length) = (0, 0);
        for (index, character) in paired.chars().enumerate() {
            if index == paired_mark {
                mark = Some(drawn);
            }
            let glyph = if character == GLYPH_MARKER { remaining.next() } else { None };
            let Some(glyph) = glyph else {
                text.push(character);
                if let (Some(sources), Some(written)) = (&mut sources, &written) {
                    sources.push(written.get(index).copied().unwrap_or(GlyphSource::Nothing));
                }
                drawn += 1;
                continue;
            };
            let of_glyph = self.drawer(glyph).map_or(GlyphSource::Nothing, GlyphSource::Element);
            let attachment = match self.image(glyph) {
                Some((source, image)) => Some(self.image_box(glyph, source, &image, context)),
                None => self.font_glyph_box(glyph, context),
            };
            let attachment = match attachment {
                Some(content) => Attachment { content, alt: None },
                None => {
                    let alt = glyph_alt(glyph);
                    // A host's tree may give every glyph the same long `alt`: bounded as they are added.
                    alt_length += alt.encode_utf16().count();
                    if alt_length > TEXT_LENGTH {
                        return Err(Error::LimitExceeded(Limit::TextLength));
                    }
                    let shown = if alt.is_empty() { MISSING_GLYPH } else { &alt };
                    // "transparent" is the default, and no more a background than none.
                    let Some(fill) = self.fill(glyph).filter(|fill| fill.color.alpha > 0.0) else {
                        text.push_str(shown);
                        drawn += shown.chars().count();
                        if let Some(sources) = &mut sources {
                            sources.extend(shown.chars().map(|_| of_glyph));
                        }
                        continue;
                    };
                    self.count_text(shown)?;
                    let shown = self.styled_text(shown, context);
                    // The background fills the box of what is drawn instead of the image (3.1.10).
                    let mut content = self.text_box(&shown, context).0;
                    let area = Rect::new(0.0, -content.descent, content.width, content.height());
                    content.items.splice(0..0, background_items(area, fill));
                    Attachment { content, alt: Some((shown, fill)) }
                }
            };
            text.push(GLYPH_MARKER);
            drawn += 1;
            if let Some(sources) = &mut sources {
                sources.push(of_glyph);
            }
            let mut attachment = attachment;
            if self.links != Links::Off {
                self.mark(&mut attachment.content, glyph);
            }
            attachments.push(attachment);
        }
        Ok(TokenContent { text, attachments, mark: mark.unwrap_or(drawn), sources })
    }

    /// With links, what each character of `drawn` is of, which is the text of `token` as it is drawn. Links of
    /// elements alone have a use for it only where some of that text is an `mglyph`'s.
    pub(crate) fn element_sources(&self, token: &Node, drawn: &str) -> Option<Vec<GlyphSource>> {
        match self.links {
            Links::Characters if token.attributes.contains_key(TEXT) => Some(sources(&token.text, drawn)),
            Links::Characters => Some(vec![GlyphSource::Nothing; drawn.chars().count()]),
            Links::Elements if has_glyph(token) => Some(vec![GlyphSource::Nothing; drawn.chars().count()]),
            _ => None,
        }
    }

    /// The host's image for an `mglyph`.
    fn image<'n>(&self, glyph: &'n Node) -> Option<(&'n String, Image)> {
        let source = glyph.attributes.get("src").filter(|source| !source.is_empty())?;
        Some((source, *self.images?.get(source)?))
    }

    /// An image's box (3.2.1.2.2): `width` and `height` where given, the image's proportions where
    /// one is missing, and its own size where both are. `valign` raises its bottom edge above the
    /// baseline. No dimension exceeds [`EXTENT`]: a larger image is scaled down whole.
    fn image_box(&self, glyph: &Node, source: &str, image: &Image, context: &Context) -> MathBox {
        let positive = |size: f64| size.is_finite() && size > 0.0;
        if !positive(image.width) || !positive(image.height) {
            return MathBox::default();
        }
        let given_width = self.length(glyph.attributes.get("width"), context, Some(image.width));
        let given_height = self.length(glyph.attributes.get("height"), context, Some(image.height));
        let (mut width, mut height) = (given_width.unwrap_or(image.width), given_height.unwrap_or(image.height));
        if given_width.is_some() != given_height.is_some() {
            // By the longer side: the ratio of two finite sizes may overflow.
            let longer = image.width.max(image.height);
            let (horizontal, vertical) = (image.width / longer, image.height / longer);
            let requested = given_width.map_or(height / vertical, |width| width / horizontal).min(EXTENT);
            (width, height) = (horizontal * requested, vertical * requested);
        }
        if !(width > 0.0 && height > 0.0) {
            return MathBox::default();
        }
        let longer = width.max(height);
        if longer > EXTENT {
            // The longer side is the bound itself, not what rounding makes of it.
            let bounded = |side: f64| if side == longer { EXTENT } else { side / longer * EXTENT };
            (width, height) = (bounded(width), bounded(height));
        }
        let correction = image.within(image.italic_correction).unwrap_or(0.0) / image.width;
        if width * (1.0 + correction) > EXTENT {
            let factor = EXTENT / (width * (1.0 + correction));
            (width, height) = (width * factor, height * factor);
        }
        let raise = self.length(glyph.attributes.get("valign"), context, None).unwrap_or(0.0).max(-EXTENT).min(EXTENT - height);
        let rect = Rect::new(0.0, raise, width, height);
        let mut result = MathBox::new(width, height + raise, -raise);
        result.italic_correction = correction * width;
        result.width += result.italic_correction;
        result.top_accent_attachment = image.within(image.top_accent_attachment).map(|x| x / image.width * width);
        if let Some(fill) = self.fill(glyph) {
            result.items.extend(background_items(rect, fill));
        }
        result.items.push(Item::Image { source: source.to_string(), rect, color: context.color });
        result
    }

    /// MathML 2's `fontfamily` and `index` (3.2.9): an index is a character code, as in W3C's test
    /// suite, whose glyph in the named font is drawn. A glyph's number would name another character
    /// in each version of a font. One with `src` or an image's sizing attributes is no such glyph.
    fn font_glyph_box(&mut self, node: &Node, context: &Context) -> Option<MathBox> {
        let attributes = &node.attributes;
        if ["src", "width", "height", "valign"].iter().any(|&name| attributes.contains_key(name)) || !node.children.is_empty() || !node.text.is_empty() {
            return None;
        }
        let (family, index) = (attributes.get("fontfamily")?, attributes.get("index")?);
        let digits = index.trim();
        let digits = digits.strip_prefix('+').unwrap_or(digits);
        if index.len() > 64 || digits.len() > 10 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let character = char::from_u32(digits.parse().ok()?).filter(|&character| character != '\0')?;
        let face = self.glyph_face(family, context.variant)?;
        let glyph = face.glyph(character)?;
        let scale = context.font_size / face.units_per_em();
        let advance = face.advance(glyph).unwrap_or(0.0) * scale;
        let ink = face.ink(glyph).map(|ink| Rect::new(ink.x * scale, ink.y * scale, ink.width * scale, ink.height * scale)).filter(|ink| ink.width > 0.0 && ink.height > 0.0);
        let bounds = ink.unwrap_or_default();
        if ![bounds.x, bounds.y, bounds.max_x(), bounds.max_y(), advance].iter().all(|value| value.is_finite() && value.abs() <= EXTENT) || advance < 0.0 {
            return None;
        }
        // As in `glyph_box`: a glyph with no advance is as wide as its ink.
        let shift = if advance == 0.0 { -bounds.x } else { 0.0 };
        let mut result = MathBox::new(if advance == 0.0 { bounds.width } else { advance }, bounds.max_y(), -bounds.y);
        if let Some(fill) = self.fill(node) {
            let area = Rect::new(0.0, -result.descent, result.width, result.height());
            result.items.extend(background_items(area, fill));
        }
        result.items.push(Item::Glyphs(GlyphRun {
            font: self.face_index(&face),
            size: context.font_size,
            glyphs: vec![glyph],
            positions: vec![Point::new(shift, 0.0)],
            color: context.color,
            ink: bounds.offset(shift, 0.0),
            reflection_width: None,
            glyph_transform: None,
            origins: None,
        }));
        Some(result)
    }

    /// The one installed font `fontfamily` names, in the token's variant where it has that style.
    /// Lists, generic families and escaped names are no font's name.
    fn glyph_face(&mut self, family: &str, variant: Option<Variant>) -> Option<Arc<Face>> {
        if family.len() > 256 {
            return None;
        }
        let mut name = family.trim();
        for quote in ['"', '\''] {
            if let Some(inner) = name.strip_prefix(quote).and_then(|name| name.strip_suffix(quote)) {
                name = inner;
                break;
            }
        }
        if name.is_empty() || name.contains([',', '\\']) {
            return None;
        }
        let (bold, italic) = match variant {
            None | Some(Variant::Normal) => (false, false),
            Some(Variant::Bold) => (true, false),
            Some(Variant::Italic) => (false, true),
            Some(Variant::BoldItalic) => (true, true),
            _ => return None,
        };
        self.named_face(name, bold, italic)
    }

    /// Text and attachments side by side on the baseline, each run of text shaped apart.
    pub(crate) fn side_by_side(&mut self, text: &str, attachments: &[Attachment], sources: Option<&[GlyphSource]>, context: &Context) -> (MathBox, Caret) {
        struct Part {
            /// Characters of the token's text.
            range: Range<usize>,
            x: f64,
            width: f64,
            /// `None` for an attachment.
            line: Option<(ShapedLine, String)>,
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut drawn: Vec<(MathBox, f64)> = Vec::new();
        let (mut x, mut start) = (0.0, 0);
        debug_assert!(sources.is_none_or(|sources| sources.len() == text.chars().count()), "{text:?} {sources:?}");
        let mut attachments = attachments.iter();
        for (index, run) in text.split(GLYPH_MARKER).enumerate() {
            if let Some(attachment) = if index > 0 { attachments.next() } else { None } {
                let width = attachment.content.width;
                parts.push(Part { range: start..start + 1, x, width, line: None });
                if !attachment.is_empty() {
                    drawn.push((attachment.content.clone(), x));
                }
                x += width;
                start += 1;
            }
            if run.is_empty() {
                continue;
            }
            let end = start + run.chars().count();
            self.text_sources = sources.map(|sources| Arc::new(TextSources::new(run, &sources[start..end])));
            let content = self.text_box(run, context).0;
            self.text_sources = None;
            let width = content.width;
            let line = if context.track_alignment { self.shaped(run, &[], context) } else { ShapedLine::default() };
            parts.push(Part { range: start..end, x, width, line: Some((line, run.to_string())) });
            drawn.push((content, x));
            x += width;
            start = end;
        }
        let extent = |side: fn(&MathBox) -> f64| drawn.iter().map(|(content, _)| side(content)).reduce(f64::max).unwrap_or(0.0);
        let mut result = MathBox::new(x, extent(|content| content.ascent), extent(|content| content.descent));
        if let [(only, _)] = drawn.as_slice() {
            result.italic_correction = only.italic_correction;
            result.top_accent_attachment = only.top_accent_attachment;
        }
        for (content, x) in &drawn {
            result.add(content, Point::new(*x, 0.0));
        }
        let caret = move |offset: usize| {
            // The edge of an attachment is exact.
            for part in parts.iter().filter(|part| part.line.is_none()) {
                if offset == part.range.start {
                    return part.x;
                }
                if offset == part.range.end {
                    return part.x + part.width;
                }
            }
            let Some(part) = parts.iter().find(|part| offset <= part.range.end) else { return x };
            let Some((line, text)) = &part.line else { return part.x };
            let byte = text.char_indices().nth(offset.saturating_sub(part.range.start)).map_or(text.len(), |(byte, _)| byte);
            part.x + line.caret(byte, text.len())
        };
        (result, Box::new(caret))
    }

    /// An `mtext`'s text and attachments as one paragraph, whose direction orders them, with its
    /// words for whoever may break it. An image is an object in it, and an `alt` on a background
    /// is text of it.
    pub(crate) fn paragraph_box(&mut self, text: &str, attachments: &[Attachment], sources: Option<&[GlyphSource]>, context: &Context) -> (MathBox, Caret) {
        let mut paragraph = String::with_capacity(text.len());
        let mut inlines = Vec::with_capacity(attachments.len());
        // The place in the paragraph of each character of the token's text.
        let mut offsets = Vec::new();
        let mut paragraph_sources = Vec::new();
        let mut remaining = attachments.iter();
        for (index, character) in text.chars().enumerate() {
            let start = paragraph.len();
            offsets.push(start);
            let attachment = if character == GLYPH_MARKER { remaining.next() } else { None };
            match attachment.map(|attachment| &attachment.alt) {
                Some(Some((alt, _))) => paragraph.push_str(alt),
                _ => paragraph.push(character),
            }
            if let Some(sources) = sources {
                paragraph_sources.extend(paragraph[start..].chars().map(|_| sources[index]));
            }
            if let Some(attachment) = attachment {
                let advance = attachment.alt.is_none().then_some(attachment.content.width);
                inlines.push(Inline { range: start..paragraph.len(), advance });
            }
        }
        let line = self.shaped(&paragraph, &inlines, context);
        self.text_sources = sources.map(|_| Arc::new(TextSources::new(&paragraph, &paragraph_sources)));
        let mut result = self.cut(&line, &inlines, attachments, 0..paragraph.len(), 0.0, line.width, context);
        let shown = |attachment: &&Attachment| !attachment.is_empty();
        if text.chars().all(|c| c == GLYPH_MARKER) && attachments.iter().filter(shown).count() == 1 {
            if let Some(only) = attachments.iter().find(shown) {
                result.italic_correction = only.content.italic_correction;
                result.top_accent_attachment = only.content.top_accent_attachment;
            }
        }
        if context.lines.linebreak != Linebreak::Nobreak && paragraph.contains(' ') {
            result.words = self.words(&paragraph, &line, &inlines, attachments, context, &result).map(Arc::new);
        }
        self.text_sources = None;
        let caret = move |offset: usize| line.caret(offsets.get(offset).copied().unwrap_or(paragraph.len()), paragraph.len());
        (result, Box::new(caret))
    }

    pub(crate) fn shaped(&self, text: &str, inlines: &[Inline], context: &Context) -> ShapedLine {
        let level = if self.fonts.script_forms { context.script_level.clamp(0, 255) as u8 } else { 0 };
        self.slanted(text::shape_around(text, inlines, &self.text_fonts(context), context.font_size, context.direction, level), text, context)
    }

    /// The paragraph [`shaped`](Engine::shaped) shapes whole, to shape parts of.
    pub(crate) fn text_paragraph(&self, text: &str, inlines: &[Inline], context: &Context) -> text::Paragraph {
        let level = if self.fonts.script_forms { context.script_level.clamp(0, 255) as u8 } else { 0 };
        text::Paragraph::new(text, inlines, &self.text_fonts(context), context.font_size, context.direction, level)
    }

    /// What `line` draws of `range` of its text, in a box `width` wide that starts at `x`. Text
    /// that runs right to left is cut only whole.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cut(&mut self, line: &ShapedLine, inlines: &[Inline], attachments: &[Attachment], range: Range<usize>, x: f64, width: f64, context: &Context) -> MathBox {
        let mut result = MathBox::new(width, 0.0, 0.0);
        let mut extents: Option<(f64, f64)> = None;
        let mut cover = |ascent: f64, descent: f64| extents = Some(extents.map_or((ascent, descent), |known| (known.0.max(ascent), known.1.max(descent))));
        let mut background: Option<(&Attachment, usize)> = None;
        for run in line.runs.iter().filter(|run| run.range.start < range.end && run.range.end > range.start) {
            let following = inlines.partition_point(|inline| inline.range.start <= run.range.start);
            let attachment = following.checked_sub(1).filter(|&index| run.range.start < inlines[index].range.end).map(|index| &attachments[index]);
            if run.object {
                if let Some(attachment) = attachment.filter(|attachment| !attachment.is_empty()) {
                    cover(attachment.content.ascent, attachment.content.descent);
                    result.add(&attachment.content, Point::new(run.pens[0] - x, 0.0));
                }
                continue;
            }
            let glyphs = if range.start <= run.range.start && run.range.end <= range.end {
                0..run.glyphs.len()
            } else {
                run.clusters.partition_point(|&cluster| cluster < range.start)..run.clusters.partition_point(|&cluster| cluster < range.end)
            };
            if glyphs.is_empty() {
                continue;
            }
            if let Some((attachment, (_, fill))) = attachment.and_then(|attachment| Some((attachment, attachment.alt.as_ref()?))) {
                let end = run.pens.get(glyphs.end).copied().unwrap_or(run.pens[0] + run.advance);
                let left = run.pens[glyphs.start];
                let (ascent, descent) = (attachment.content.ascent, attachment.content.descent);
                let part = Rect::new(left - x, -descent, end - left, ascent + descent);
                // Its runs share one background where they meet: the seams between several would show.
                let adjoining = background.filter(|&(known, _)| std::ptr::eq(known, attachment)).and_then(|(_, index)| match &mut result.items[index] {
                    Item::Rect(known, _) if (known.max_x() - part.x).abs() < 1e-6 || (part.max_x() - known.x).abs() < 1e-6 => Some(known),
                    _ => None,
                });
                match adjoining {
                    Some(known) => *known = known.union(&part),
                    None => {
                        background = Some((attachment, result.items.len()));
                        result.items.extend(background_items(part, *fill));
                    }
                }
                cover(ascent, descent);
            }
            let mut ink: Option<Rect> = None;
            let mut positions = Vec::with_capacity(glyphs.len());
            for index in glyphs.clone() {
                let position = Point::new(run.positions[index].x - x, run.positions[index].y);
                if let Some(glyph_ink) = run.glyph_ink(index).map(|ink| ink.offset(position.x, position.y)) {
                    ink = Some(ink.map_or(glyph_ink, |known| known.union(&glyph_ink)));
                }
                positions.push(position);
            }
            if let Some(ink) = ink {
                cover(ink.max_y(), -ink.y);
            }
            result.items.push(Item::Glyphs(GlyphRun {
                font: self.face_index(&run.face),
                size: run.size,
                origins: self.text_sources.as_ref().map(|sources| sources.origins(run, glyphs.clone(), x)),
                glyphs: run.glyphs[glyphs].to_vec(),
                positions,
                color: context.color,
                ink: ink.unwrap_or_default(),
                reflection_width: None,
                glyph_transform: slanting(run.slant).map(Box::new),
            }));
        }
        (result.ascent, result.descent) = extents.unwrap_or((0.0, 0.0));
        result
    }

    /// Whether an `mo` stretches along the inline axis. `imagestretchdirection` decides for one
    /// with an `mglyph`, and the image's own direction for one that is a single image; `alt` never
    /// does.
    pub(crate) fn is_horizontal(&self, token: &Node) -> bool {
        self.image_direction(token).map_or_else(|| operator::is_horizontal(&operator_text(token)), |direction| direction == StretchDirection::Horizontal)
    }

    fn image_direction(&self, token: &Node) -> Option<StretchDirection> {
        let mut glyphs = token.children.iter().filter(|child| child.name == "mglyph");
        let first = glyphs.next()?;
        match token.attributes.get("imagestretchdirection").map(|value| value.trim().to_ascii_lowercase()).as_deref() {
            Some("horizontal") => return Some(StretchDirection::Horizontal),
            Some("vertical") => return Some(StretchDirection::Vertical),
            _ => {}
        }
        if glyphs.next().is_some() || !operator_text(token).is_empty() {
            return None;
        }
        self.image(first)?.1.stretch_direction
    }

    /// An `mo` with an `mglyph`, `natural` at its author's size, which only `largeop="true"` and
    /// `stretchy="true"` on it change (3.2.1.2.2, 3.2.5.8): the dictionary's defaults do not. The
    /// whole token is then scaled, text and backgrounds too.
    pub(crate) fn image_operator(&self, node: &Node, natural: MathBox, properties: &OperatorProperties, context: &Context, embellishment: Embellishment) -> MathBox {
        let is_set = |name: &str| boolean(node, name) == Some(true);
        let axis = self.constant(|constants| constants.axis_height, context);
        let (width, height) = (natural.width, natural.height());
        let mut result = natural;
        if is_set("largeop") && context.display && height > 0.0 {
            let target = self.constant(|constants| constants.display_operator_min_height, context).max(height * std::f64::consts::SQRT_2);
            let factor = (target / height).min(EXTENT / width.max(height));
            result = super::stretch::centered(scaled(&result, factor, factor), axis);
        }
        if !is_set("stretchy") {
            return result;
        }
        // The lengths are relative to the author's size, before any display enlargement. An explicit
        // `maxsize` may shrink it, and a `minsize` above that wins, as in MathML Core.
        let size = |requested: f64, reference: f64| {
            let (minimum, maximum) = self.size_bounds(node, context, reference, reference);
            requested.max(minimum).min(maximum).min(EXTENT)
        };
        match embellishment.stretch {
            Some(Stretch::Vertical { ascent, descent }) if !properties.horizontal && height > 0.0 => {
                let (mut top, mut bottom) = (ascent, descent);
                if properties.flags.contains(Flags::SYMMETRIC) {
                    let half = (ascent - axis).max(descent + axis);
                    (top, bottom) = (axis + half, half - axis);
                }
                let target = size((top + bottom).max(result.height()), height);
                let stretched = scaled(&result, 1.0, target / result.height());
                // With nothing to cover it is centered on the axis, as a font's operator is.
                super::stretch::centered(stretched, if top + bottom > 0.0 { (top - bottom) / 2.0 } else { axis })
            }
            Some(Stretch::Horizontal { width: covered } | Stretch::Over { width: covered }) if properties.horizontal && width > 0.0 => {
                let target = size(covered.max(result.width), width);
                scaled(&result, target / result.width, 1.0)
            }
            _ => result,
        }
    }
}

/// A token's box with everything it draws scaled about its origin.
fn scaled(source: &MathBox, x: f64, y: f64) -> MathBox {
    // A tiny size may ask for a factor no number holds: the author's size then stays.
    if !x.is_finite() || !y.is_finite() {
        return source.clone();
    }
    if x <= 0.0 || y <= 0.0 {
        return MathBox::default();
    }
    let mut result = MathBox::new(source.width * x, source.ascent * y, source.descent * y);
    result.italic_correction = source.italic_correction * x;
    result.top_accent_attachment = source.top_accent_attachment.map(|place| place * x);
    result.alignment = source.alignment.clone();
    for event in &mut result.alignment {
        event.x *= x;
        if let AlignmentKind::Extent(width) = &mut event.kind {
            *width *= x;
        }
    }
    result.items = scaled_items(&source.items, x, y).into();
    let scale = |frame: &Frame| Frame { rect: Rect::new(frame.rect.x * x, frame.rect.y * y, frame.rect.width * x, frame.rect.height * y), ..*frame };
    result.frames = source.frames.iter().map(scale).collect();
    result
}

fn scaled_items(items: &[Item], x: f64, y: f64) -> Vec<Item> {
    let point = |point: Point| Point::new(point.x * x, point.y * y);
    let area = |rect: Rect| Rect::new(rect.x * x, rect.y * y, rect.width * x, rect.height * y);
    let scale = |item: &Item| match item {
        Item::Glyphs(run) => {
            let mut run = run.clone();
            run.glyph_transform = Some(Box::new(run.glyph_transform.as_deref().copied().unwrap_or(Affine::IDENTITY).then(&Affine::scale(x, y))));
            run.positions = run.positions.into_iter().map(point).collect();
            run.ink = area(run.ink);
            run.place_origins(area);
            Item::Glyphs(run)
        }
        Item::Rect(rect, color) => Item::Rect(area(*rect), *color),
        Item::Image { source, rect, color } => Item::Image { source: source.clone(), rect: area(*rect), color: *color },
        Item::Group { items, at, frames } => {
            let frames = frames.iter().map(|frame| Frame { rect: area(frame.rect), ..*frame }).collect();
            Item::Group { items: Arc::new(scaled_items(items, x, y)), at: point(*at), frames }
        }
        // A token draws no paths.
        Item::Path { .. } | Item::Dashes { .. } => item.clone(),
    };
    items.iter().map(scale).collect()
}
