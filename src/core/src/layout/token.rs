//! Tokens and operators: shaped text, single glyphs of the math font, and operator properties.

use std::sync::Arc;

use super::fraction::reflected;
use super::image::{Attachment, TokenContent};
use super::lines::{BreakPoint, Linebreak, Word, Words};
use super::links::{TextSources, assign, covering, with_added};
use super::slant::slanting;
use super::{Context, Embellishment, Engine, MathBox, OperatorProperties, Stretch, TEXT_LENGTH};
use crate::bidi;
use crate::display::{GlyphRun, GlyphSource, Item};
use crate::error::Error;
use crate::geometry::{Point, Rect};
use crate::limits::Limit;
use crate::mathml::{GLYPH_MARKER, Node};
use crate::operator::{self, BreakClass, Flags, Form};
use crate::semantics::{boolean, is_invisible_operator, normalized, unmarked};
use crate::style::upright;
use crate::text::{BaseDirection, Inline, ShapedLine, ShapedRun};
use crate::variant::Variant;

pub(super) use crate::semantics::has_glyph;

/// Operators that draw nothing.

/// How a token of one character is drawn in right-to-left text.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mirroring {
    /// As it is, or as the character that is its mirror image, which shaping puts in its place.
    Shaped,
    /// With the font's own glyph for right-to-left text, which leans the other way.
    Font,
    /// As its left-to-right glyph, reflected.
    Reflected,
}

/// A string literal's text with a backslash before each of its quotes in it, so that none looks like the
/// end of the string (MathML 3, 3.2.8), and where the character at `mark` is then. A quote of nothing but
/// space marks no end.
fn escaped(text: &str, quotes: [&str; 2], mark: usize) -> (String, usize) {
    let (mut result, mut moved) = (String::with_capacity(text.len()), mark);
    let (mut rest, mut index) = (text, 0);
    while let Some(character) = rest.chars().next() {
        let quote = quotes.into_iter().filter(|quote| !quote.trim().is_empty() && rest.starts_with(quote)).max_by_key(|quote| quote.len());
        if quote.is_some() {
            result.push('\\');
            moved += usize::from(index < mark);
        }
        let (taken, left) = rest.split_at(quote.map_or(character.len_utf8(), str::len));
        result.push_str(taken);
        index += taken.chars().count();
        rest = left;
    }
    (result, moved)
}

/// An `mo`'s text as drawn: hyphen-minus and apostrophe become the minus sign and prime, as
/// browsers draw them.
pub(crate) fn operator_text(node: &Node) -> String {
    match normalized(&unmarked(&node.text), true).as_str() {
        "-" => "\u{2212}".to_string(),
        "'" => "\u{2032}".to_string(),
        text => text.to_string(),
    }
}

/// The form an `mo`'s own attribute names.
pub(crate) fn explicit_form(node: &Node) -> Option<Form> {
    match node.attributes.get("form")?.trim().to_ascii_lowercase().as_str() {
        "prefix" => Some(Form::Prefix),
        "postfix" => Some(Form::Postfix),
        "infix" => Some(Form::Infix),
        _ => None,
    }
}

fn operator_form(node: &Node, inferred: Option<Form>) -> Form {
    explicit_form(node).or(inferred).unwrap_or(Form::Infix)
}

/// The dictionary's flags for an `mo`, with its own attributes applied.
pub(crate) fn operator_flags(core: &Node, form: Option<Form>) -> Flags {
    let mut flags = operator::entry(&operator_text(core), operator_form(core, form)).flags;
    let attributes = [
        ("stretchy", Flags::STRETCHY),
        ("symmetric", Flags::SYMMETRIC),
        ("fence", Flags::FENCE),
        ("separator", Flags::SEPARATOR),
        ("largeop", Flags::LARGEOP),
        ("movablelimits", Flags::MOVABLELIMITS),
        ("accent", Flags::ACCENT),
    ];
    for (name, bit) in attributes {
        match boolean(core, name) {
            Some(true) => flags.insert(bit),
            Some(false) => flags.remove(bit),
            None => {}
        }
    }
    flags
}

/// Whether `core`, an `mo` of the form `form`, stretches. One with an `mglyph` keeps the size its
/// author gave the image unless its own `stretchy` is `true`: the dictionary's default does not
/// stretch it.
pub(crate) fn is_stretchy_core(core: &Node, form: Option<Form>) -> bool {
    operator_flags(core, form).contains(Flags::STRETCHY) && (!has_glyph(core) || boolean(core, "stretchy") == Some(true))
}

/// Whether `core`, an `mo`, has an `lspace` or an `rspace` of its own.
pub(crate) fn has_own_spacing(core: &Node) -> bool {
    core.attributes.contains_key("lspace") || core.attributes.contains_key("rspace")
}

/// `context` for shaping a glyph that is then reflected.
fn left_to_right(context: &Context) -> Context {
    Context { direction: BaseDirection::LeftToRight, ..context.clone() }
}

/// A box of one symbol as `mirroring` has it drawn. `overhangs` when its width has its italic correction.
fn mirrored(mut symbol: MathBox, mirroring: Mirroring, overhangs: bool) -> MathBox {
    match mirroring {
        Mirroring::Shaped => symbol,
        Mirroring::Reflected => reflected(symbol),
        Mirroring::Font => {
            let lean = symbol.italic_correction;
            symbol.italic_correction = -lean;
            if overhangs {
                // The room for what leans out is on the left.
                symbol.items = vec![Item::Group { items: symbol.items.shared(), at: Point::new(lean, 0.0), frames: Vec::new() }].into();
                symbol.top_accent_attachment = symbol.top_accent_attachment.map(|x| x + lean);
            }
            symbol
        }
    }
}

impl Engine<'_> {
    pub(crate) fn properties(&self, core: &Node, inferred: Option<Form>, context: &Context) -> OperatorProperties {
        let text = operator_text(core);
        let form = operator_form(core, inferred);
        let entry = operator::entry(&text, form);
        let flags = operator_flags(core, inferred);
        // TeX drops binary and relation spacing in scripts; large operators keep theirs.
        let scale = if context.script_level > 0 && !flags.contains(Flags::LARGEOP) { 0.0 } else { 1.0 };
        let [lspace, rspace] = [entry.lspace, entry.rspace].map(|space| f64::from(space) * context.font_size / 18.0);
        let own_lspace = self.length(core.attributes.get("lspace"), context, Some(context.font_size));
        let own_rspace = self.length(core.attributes.get("rspace"), context, Some(context.font_size));
        // A sum, or a product, which Core gives less space. A percent sign and the like have a product's
        // space and are not one: the minus in "5% − 3" is no sign.
        let binary = match (entry.lspace, entry.rspace) {
            (4, 4) => true,
            (3, 3) => entry.break_class == BreakClass::Multiplicative && !matches!(text.as_ref(), "%" | "?" | "@" | "^"),
            _ => false,
        }
            && !has_own_spacing(core);
        OperatorProperties {
            form,
            lspace: own_lspace.unwrap_or(lspace * scale),
            rspace: own_rspace.unwrap_or(rspace * scale),
            full_spacing: (own_lspace.unwrap_or(lspace), own_rspace.unwrap_or(rspace)),
            flags,
            horizontal: self.is_horizontal(core),
            binary,
            marked_infix: explicit_form(core) == Some(Form::Infix),
            dictionary_spacing: (entry.lspace, entry.rspace),
            own_spacing: (own_lspace.is_some(), own_rspace.is_some()),
            break_point: Some(Arc::new(BreakPoint::operator(&text, entry, form, flags, &context.lines))),
            accent_gap: None,
        }
    }

    /// Text in a `mathvariant`'s style, as the fonts can draw it.
    pub(crate) fn styled(&self, text: &str, variant: Variant) -> String {
        variant.apply_drawable(text, |form| self.fonts.stack.face_for(form).glyph(form).is_some())
    }

    /// How `text` is mirrored. Of the characters that Unicode has mirrored, many have no counterpart to
    /// put in their place, as ∑ and ∫ have none. For those a font may have a glyph (OpenType's `rtlm`,
    /// MathML Core 5.3.2). Where it has none, the glyph is drawn reflected (MathML 3, 3.1.5.2).
    fn mirroring(&self, text: &str, context: &Context) -> Mirroring {
        let mut characters = text.chars();
        let (Some(character), None) = (characters.next(), characters.next()) else { return Mirroring::Shaped };
        if context.direction != BaseDirection::RightToLeft || !bidi::is_mirrored(character) {
            return Mirroring::Shaped;
        }
        let glyphs = |context: &Context| -> Vec<u16> { self.shaped(text, &[], context).runs.into_iter().flat_map(|run| run.glyphs).collect() };
        let (upright, mirrored) = (glyphs(&left_to_right(context)), glyphs(context));
        let (&[upright], &[mirrored]) = (upright.as_slice(), mirrored.as_slice()) else { return Mirroring::Shaped };
        if upright == mirrored {
            return Mirroring::Reflected;
        }
        let Some(table) = self.fonts.table.as_ref().filter(|_| context.face.is_none() && self.fonts.primary.glyph(character).is_some()) else { return Mirroring::Shaped };
        // The mirrored glyph of a slanted one has its italic correction, for the side it now leans to.
        let leans = |glyph: u16| table.italics_correction(glyph, None).is_some_and(|correction| correction > 0.0);
        if leans(upright) && leans(mirrored) { Mirroring::Font } else { Mirroring::Shaped }
    }

    /// `mi`, `mn`, `mtext` and `ms`. A single-character `mi` is italic unless a `mathvariant`
    /// says otherwise, and its width includes its italic correction (TeX's rule 17). An `mglyph`
    /// is no character: an `mi` of one is upright even when its `alt` is drawn.
    pub(crate) fn token(&mut self, node: &Node, context: &Context, counting_glyphs: bool) -> Result<MathBox, Error> {
        let outer = context;
        let mut context = self.text_context(context.clone(), false);
        // Digits keep their order in a right-to-left paragraph.
        if node.name == "mn" {
            context.direction = BaseDirection::LeftToRight;
        }
        self.count_nodes(node.children.iter().filter(|child| child.name == "malignmark").count())?;
        let trimming = node.name != "mtext" && node.name != "ms";
        let TokenContent { mut text, attachments, mut mark, mut sources } = self.token_content(node, trimming, counting_glyphs, &context)?;
        if node.name == "ms" {
            let quote = |name: &str| unmarked(node.attributes.get(name).map_or("\"", String::as_str));
            let (left, right) = (quote("lquote"), quote("rquote"));
            // Past the bound on text at up to three bytes a unit, it is refused before it is searched.
            if left.len() + text.len() + right.len() > 3 * TEXT_LENGTH {
                return Err(Error::LimitExceeded(Limit::TextLength));
            }
            let (literal, moved) = escaped(&text, [&left, &right], mark);
            mark = moved + left.chars().count();
            sources = sources.map(|sources| {
                let mut quoted = vec![GlyphSource::Nothing; left.chars().count()];
                quoted.extend(with_added(&text, sources, &literal));
                quoted.extend(right.chars().map(|_| GlyphSource::Nothing));
                quoted
            });
            text = format!("{left}{literal}{right}");
        }
        self.count_text(&text)?;
        // The letter of an `mi` is italic without being asked to be, and a digit is not.
        if node.name == "mi" && outer.variant.is_none() && text.chars().count() == 1 && !has_glyph(node) {
            context = self.text_context(outer.clone(), true);
        }
        text = self.styled_text(&text, &context);
        if !attachments.is_empty() {
            let (mut result, caret) = if node.name == "mtext" { self.paragraph_box(&text, &attachments, sources.as_deref(), &context) } else { self.side_by_side(&text, &attachments, sources.as_deref(), &context) };
            self.token_alignment(&mut result, node, &text, mark, Some(&caret), &context);
            // Each marker before the mark is as long as the `alt` it stands for.
            self.mark_words(&mut result, || {
                let mut remaining = attachments.iter();
                let length = |c: char| match if c == GLYPH_MARKER { remaining.next() } else { None } {
                    Some(Attachment { alt: Some((alt, _)), .. }) => alt.len(),
                    _ => c.len_utf8(),
                };
                text.chars().take(mark).map(length).sum()
            });
            return Ok(result);
        }
        let mirroring = self.mirroring(&text, &context);
        let line = match mirroring {
            Mirroring::Reflected => self.shaped(&text, &[], &left_to_right(&context)),
            _ => self.shaped(&text, &[], &context),
        };
        self.text_sources = sources.map(|sources| Arc::new(TextSources::new(&text, &sources)));
        let (mut result, glyph) = self.line_box(&line, &context);
        if node.name == "mtext" && context.lines.linebreak != Linebreak::Nobreak && text.contains(' ') {
            result.words = self.words(&text, &line, &[], &[], &context, &result).map(Arc::new);
        }
        self.text_sources = None;
        if let (Some(glyph), Some(table)) = (glyph, self.fonts.table.as_ref()) {
            let size = context.font_size;
            if node.name == "mi" {
                if let Some(correction) = table.italics_correction(glyph, Some(size)) {
                    result.italic_correction = self.points(correction, size).max(0.0);
                    result.width += result.italic_correction;
                }
            }
            result.top_accent_attachment = table.top_accent_attachment(glyph, Some(size)).map(|x| self.points(x, size));
        }
        // A text font has no italic correction, so a letter that leans out of its advance would run into
        // an exponent or a bracket: how far it leans stands in for one.
        if let (Some(_), "mi", Some(ink)) = (&context.face, node.name.as_str(), line.ink) {
            result.italic_correction = (ink.max_x() - line.width).max(0.0);
            result.width += result.italic_correction;
        }
        result = mirrored(result, mirroring, true);
        self.token_alignment(&mut result, node, &text, mark, None, &context);
        self.mark_words(&mut result, || text.chars().take(mark).map(char::len_utf8).sum());
        Ok(result)
    }

    /// An `mtext`'s words: its text parted at U+0020 spaces and cut from the whole of it shaped,
    /// so that each word keeps its glyphs and its place. Spaces at the text's edges stay with the
    /// words beside them, and the last word ends where the whole text does. Text that runs right
    /// to left anywhere has [`logical_words`](Engine::logical_words) instead.
    pub(crate) fn words(&mut self, text: &str, line: &ShapedLine, inlines: &[Inline], attachments: &[Attachment], context: &Context, whole: &MathBox) -> Option<Words> {
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        let mut start = None;
        for (offset, character) in text.char_indices() {
            if character == ' ' {
                if let Some(start) = start.take() {
                    ranges.push(start..offset);
                }
            } else if start.is_none() {
                start = Some(offset);
            }
        }
        if let Some(start) = start {
            ranges.push(start..text.len());
        }
        if ranges.len() < 2 {
            return None;
        }
        let last = ranges.len() - 1;
        ranges[0].start = 0;
        ranges[last].end = text.len();
        if line.runs.iter().any(|run| run.right_to_left) {
            return Some(self.logical_words(text, ranges, inlines, attachments, context, whole));
        }
        // Where the first glyph from `offset` on is: the runs are in logical order. A font may kern
        // by moving that glyph as well as the pen, and a word that starts a line starts at its edge.
        let pen = |offset: usize| {
            let first = line.runs.partition_point(|run| run.range.end <= offset);
            let after = |run: &ShapedRun| {
                let glyph = run.clusters.partition_point(|&cluster| cluster < offset);
                run.positions.get(glyph).map(|position| position.x).or_else(|| run.pens.get(glyph).copied())
            };
            line.runs[first..].iter().find_map(after).unwrap_or(line.width)
        };
        let mut words: Vec<Word> = Vec::with_capacity(ranges.len());
        for (index, range) in ranges.iter().enumerate() {
            let x = pen(range.start);
            let end = if index == last { whole.width } else { pen(range.end) };
            let content = self.cut(line, inlines, attachments, range.clone(), x, end - x, context);
            let mut space = None;
            if index > 0 && !inlines.is_empty() {
                let before = ranges[index - 1].end;
                let start = pen(before);
                let gap = self.cut(line, inlines, attachments, before..range.start, start, x - start, context);
                space = gap.ink().is_some().then(|| Arc::new((gap, start - x)));
            }
            words.push(Word { content, x, space, slice: None });
        }
        Some(Words { words, style: context.lines.clone(), item_count: whole.items.len(), work: self.pass.text_work.clone() })
    }

    /// Text shaped with the math font, and fallback fonts for what it lacks; with the glyph when
    /// the text is exactly one glyph of the math font, drawn as the font has it.
    pub(crate) fn text_box(&mut self, text: &str, context: &Context) -> (MathBox, Option<u16>) {
        let line = self.shaped(text, &[], context);
        self.line_box(&line, context)
    }

    fn line_box(&mut self, line: &ShapedLine, context: &Context) -> (MathBox, Option<u16>) {
        let mut result = MathBox::new(line.width, 0.0, 0.0);
        if let Some(ink) = line.ink {
            result.ascent = ink.y + ink.height;
            result.descent = -ink.y;
        }
        for run in &line.runs {
            let font = self.face_index(&run.face);
            result.items.push(Item::Glyphs(GlyphRun {
                font,
                size: run.size,
                glyphs: run.glyphs.clone(),
                positions: run.positions.clone(),
                color: context.color,
                ink: run.ink.unwrap_or_default(),
                reflection_width: None,
                glyph_transform: slanting(run.slant).map(Box::new),
                origins: self.text_sources.as_ref().map(|sources| sources.origins(run, 0..run.glyphs.len(), 0.0)),
            }));
        }
        if let Some(run) = line.runs.last().filter(|run| run.slant != 0.0) {
            self.lean(&mut result, run, line.runs.len() == 1);
        }
        let single = match line.runs.as_slice() {
            [run] if run.slant == 0.0 && run.glyphs.len() == 1 && std::sync::Arc::ptr_eq(&run.face, &self.fonts.primary) => Some(run.glyphs[0]),
            _ => None,
        };
        (result, single)
    }

    /// Gives a box that ends with a slanted `run` what the font gives its italic letters: an italic
    /// correction for what leans out on the right, in its width too, and, for a single glyph, an
    /// attachment for an accent over its top.
    fn lean(&self, result: &mut MathBox, run: &ShapedRun, is_whole: bool) {
        let overhang = run.ink.map_or(0.0, |ink| (ink.max_x() - result.width).max(0.0));
        if let (&[glyph], Some(ink), true) = (run.glyphs.as_slice(), run.ink, is_whole) {
            let table = self.fonts.table.as_ref().filter(|_| Arc::ptr_eq(&run.face, &self.fonts.primary));
            let upright = table.and_then(|table| table.top_accent_attachment(glyph, Some(run.size))).map_or(result.width / 2.0, |x| self.points(x, run.size));
            result.top_accent_attachment = Some(upright + run.slant * ink.max_y());
        }
        result.italic_correction = overhang;
        result.width += overhang;
    }

    /// One glyph of the math font at the context's size. A zero-advance glyph (a combining
    /// accent) is moved so its ink starts at the origin, and its width is its ink's.
    pub(crate) fn glyph_box(&mut self, glyph: u16, context: &Context) -> MathBox {
        let size = context.font_size;
        let scale = size / self.fonts.units_per_em;
        let ink = self.fonts.primary.ink(glyph).map(|ink| Rect::new(ink.x * scale, ink.y * scale, ink.width * scale, ink.height * scale));
        let advance = self.fonts.primary.advance(glyph).unwrap_or(0.0) * scale;
        let italic = self
            .fonts
            .table
            .as_ref()
            .and_then(|table| table.italics_correction(glyph, Some(size)))
            .map_or(0.0, |correction| self.points(correction, size).max(0.0));
        let shift = match ink {
            Some(ink) if advance <= 0.0 => -ink.x,
            _ => 0.0,
        };
        let width = if advance <= 0.0 { ink.map_or(0.0, |ink| ink.width) } else { advance + italic };
        let mut result = MathBox::new(width, ink.map_or(0.0, |ink| ink.y + ink.height), ink.map_or(0.0, |ink| -ink.y));
        result.italic_correction = italic;
        result.top_accent_attachment = self
            .fonts
            .table
            .as_ref()
            .and_then(|table| table.top_accent_attachment(glyph, Some(size)))
            .map(|x| self.points(x, size) + shift);
        let font = self.face_index(&self.fonts.primary.clone());
        result.items.push(Item::Glyphs(GlyphRun {
            font,
            size,
            glyphs: vec![glyph],
            positions: vec![Point::new(shift, 0.0)],
            color: context.color,
            ink: ink.map_or_else(Rect::default, |ink| Rect::new(ink.x + shift, ink.y, ink.width, ink.height)),
            reflection_width: None,
            glyph_transform: None,
            origins: None,
        }));
        result
    }

    /// A large operator in display style: the first variant at least `DisplayOperatorMinHeight`
    /// tall, and √2 times the text size as MathML Core asks, else the largest.
    fn display_operator(&mut self, glyph: u16, context: &Context) -> Option<MathBox> {
        let construction = self.fonts.table.as_ref()?.construction(glyph, true, Some(context.font_size))?;
        let natural = self.glyph_box(glyph, context).height();
        let minimum = self.constant(|constants| constants.display_operator_min_height, context).max(natural * std::f64::consts::SQRT_2);
        let variant = construction
            .variants
            .iter()
            .find(|variant| self.points(variant.advance, context.font_size) >= minimum)
            .or(construction.variants.last())?;
        Some(self.glyph_box(variant.glyph, context))
    }

    /// An `mo`: dictionary properties and the display size of large operators.
    pub(crate) fn operator(&mut self, node: &Node, context: &Context, embellishment: Embellishment) -> Result<MathBox, Error> {
        self.count_nodes(node.children.iter().filter(|child| child.name == "malignmark").count())?;
        let properties = self.properties(node, embellishment.form, context);
        // One that the font has larger glyphs for, or goes over a base, is the math font's, whose
        // measures those are.
        let is_math = [Flags::STRETCHY, Flags::LARGEOP, Flags::ACCENT].iter().any(|&flag| properties.flags.contains(flag)) || matches!(embellishment.stretch, Some(Stretch::Over { .. }));
        let own_context;
        let context = if context.has_plain_text() && !context.variant.is_some_and(Variant::is_italic) {
            context
        } else if context.has_plain_text() {
            own_context = self.text_context(context.clone(), false);
            &own_context
        } else {
            let mut asked = context.clone();
            asked.families = asked.families.filter(|_| !is_math);
            // A sign stays upright, as in the math font: an italic font's plus leans.
            if !operator_text(node).chars().any(char::is_alphabetic) {
                asked.italic = false;
                asked.variant = asked.variant.map(upright);
            }
            own_context = self.text_context(asked, false);
            &own_context
        };
        let TokenContent { mut text, attachments, mark, sources } = self.token_content(node, true, true, context)?;
        self.count_text(&text)?;
        if has_glyph(node) {
            text = self.styled_text(&text, context);
            let (mut natural, caret) = self.side_by_side(&text, &attachments, sources.as_deref(), context);
            self.token_alignment(&mut natural, node, &text, mark, Some(&caret), context);
            let mut result = self.image_operator(node, natural, &properties, context, embellishment);
            result.op = Some(properties);
            return Ok(result);
        }
        if text.is_empty() || is_invisible_operator(&text) {
            let mut result = MathBox { op: Some(properties), ..MathBox::default() };
            self.token_alignment(&mut result, node, &text, mark, None, context);
            return Ok(result);
        }
        text = self.styled_text(&text, context);
        let large = properties.flags.contains(Flags::LARGEOP) && context.display;
        let mirroring = self.mirroring(&text, context);
        let outer = context;
        let context = if mirroring == Mirroring::Reflected { &left_to_right(outer) } else { outer };
        self.text_sources = sources.as_ref().map(|sources| Arc::new(TextSources::new(&text, sources)));
        let (mut result, glyph) = self.text_box(&text, context);
        self.text_sources = None;
        let mut characters = text.chars();
        let character = characters.next().filter(|_| characters.next().is_none());
        if let Some(glyph) = glyph {
            result = self.glyph_box(glyph, context);
            if large {
                if let Some(display) = self.display_operator(glyph, context) {
                    result = display;
                }
            }
        }
        // Large operators use their glyph advance. Their italic correction is reserved for
        // shifting a lower script inward or leaning stacked limits, not added to their width.
        if properties.flags.contains(Flags::LARGEOP) {
            result.width -= result.italic_correction;
        }
        let accent_gap = match embellishment.stretch {
            Some(Stretch::Over { .. }) => self.accent_gap(character, &result, context),
            _ => None,
        };
        if properties.flags.contains(Flags::STRETCHY) {
            let stretched = match embellishment.stretch {
                Some(Stretch::Vertical { ascent, descent }) if !properties.horizontal => {
                    let symmetric = properties.flags.contains(Flags::SYMMETRIC);
                    self.stretch_vertically(node, glyph, character, &result, ascent, descent, symmetric, context)
                }
                Some(Stretch::Horizontal { width }) if properties.horizontal => self.stretch_horizontally(glyph, character, &result, width, context),
                Some(Stretch::Over { width }) if properties.horizontal => self.stretch_over(glyph, character, &result, width, context),
                _ => None,
            };
            if let Some(stretched) = stretched {
                result = stretched;
            }
        }
        // An accent that does not stretch is still drawn with the glyph the font makes to go over a letter.
        if let (false, Some(Stretch::Over { .. })) = (properties.flags.contains(Flags::STRETCHY), embellishment.stretch) {
            if let Some(accent) = self.small_accent(character, &result, context) {
                result = accent;
            }
        }
        if let Some(sources) = &sources {
            // A glyph drawn in place of the text is all of it, as each part of a stretched one is.
            assign(&mut result.items, covering(sources), result.width);
        }
        let context = outer;
        result = mirrored(result, mirroring, !properties.flags.contains(Flags::LARGEOP));
        // Display-style large operators center on the math axis (MathML Core 3.2.4.3).
        if large {
            let axis = self.constant(|constants| constants.axis_height, context);
            let dy = axis - (result.ascent - result.descent) / 2.0;
            result = result.shifted(dy);
        }
        result.op = Some(OperatorProperties { accent_gap, ..properties });
        self.token_alignment(&mut result, node, &text, mark, None, context);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_in_a_string_are_escaped() {
        let check = |text: &str, quotes: [&str; 2], mark: usize, expected: (&str, usize)| assert_eq!(super::escaped(text, quotes, mark), (expected.0.to_string(), expected.1), "{text}");
        // The mark is before the quote it is at, and before its backslash.
        check("a\"b\"", ["\"", "\""], 1, ("a\\\"b\\\"", 1));
        check("a\"b\"", ["\"", "\""], 4, ("a\\\"b\\\"", 6));
        // A quote of several characters is one, and the longer of two that both fit is it.
        check("é<<<", ["<<", "<"], 1, ("é\\<<\\<", 1));
        // No quotes, and quotes that are only space.
        check("a b", ["", " "], 3, ("a b", 3));
    }
}
