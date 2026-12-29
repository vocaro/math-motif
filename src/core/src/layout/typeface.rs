//! What a token's text is drawn with: the fonts a `font-family` or a `fontfamily` lists, and the
//! weight and slant of a `style`.
//!
//! Only text takes another font. The measures of the layout, from the MATH table, stay the math
//! font's, as do radicals, large and stretchy operators and accents, whose larger glyphs that table has.

use std::borrow::Cow;
use std::sync::Arc;

use super::context::TextFace;
use super::{Context, Engine};
use crate::font::{Face, FontStack};
use crate::style::{Family, emphasized, weight_and_slant};
use crate::variant::Variant;

/// Fonts that one formula may ask for by name and style, in its text and its `mglyph`s. Each takes the platform
/// a while to look for and to read, and a name after them is no installed font's.
const NAMES: usize = 64;

impl Engine<'_> {
    /// The context of a token's text, with the font and the variant it is drawn with. `automatic`
    /// is for the letter of an `mi` that is italic without being asked to be, which slants no digit.
    pub(crate) fn text_context(&mut self, mut result: Context, automatic: bool) -> Context {
        result.slant = emphasized(result.variant, result.bold, result.italic).filter(|variant| variant.is_italic());
        if automatic && result.variant.is_none() {
            result.variant = Some(Variant::Italic);
        }
        result.variant = emphasized(result.variant, result.bold, result.italic);
        // A variant such as fraktur or double-struck is an alphabet that a text font does not have.
        let (Some(families), Some((bold, italic))) = (result.families.clone(), weight_and_slant(result.variant)) else { return result };
        for family in families.iter() {
            match family {
                Family::Math => break,
                Family::Generic(alphabet) => {
                    result.alphabet = Some(*alphabet);
                    // Its digits are of the family too, and monospace has no slanted letters.
                    result.slant = result.slant.and_then(|_| alphabet.slanted(bold));
                    break;
                }
                Family::Named(name) if result.face.is_none() => {
                    let Some(face) = self.named_face(name, bold, italic) else { continue };
                    if Arc::ptr_eq(&face, &self.fonts.primary) {
                        break;
                    }
                    if self.has_own_style(&face, result.variant) {
                        result.slant = None;
                    }
                    result.face = Some(TextFace(face));
                }
                // The fonts after the first are not asked for the characters it lacks.
                Family::Named(_) => {}
            }
        }
        result
    }

    /// The font of the stack, or an installed one, that has this name.
    pub(crate) fn named_face(&mut self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let stack = self.fonts.stack;
        let faces = &mut self.fonts.named_faces;
        let key = (name.to_string(), bold, italic);
        if faces.len() >= NAMES && !faces.contains_key(&key) {
            return None;
        }
        faces.entry(key).or_insert_with(|| stack.face_named(name, bold, italic)).clone()
    }

    /// Whether the letters of `face` are in the style it was asked for: a math font has one face, and
    /// the letters of the other styles as characters.
    fn has_own_style(&self, face: &Face, variant: Option<Variant>) -> bool {
        let variant = variant.unwrap_or(Variant::Normal);
        variant == Variant::Normal || face.glyph(variant.apply_char('a')).is_none()
    }

    /// The fonts a text is shaped with.
    pub(crate) fn text_fonts(&self, context: &Context) -> Cow<'_, FontStack> {
        match &context.face {
            Some(face) => Cow::Owned(self.fonts.stack.preferring(face.0.clone())),
            None => Cow::Borrowed(self.fonts.stack),
        }
    }

    /// `text` as the characters that draw it in the context's variant and family.
    pub(crate) fn styled_text(&self, text: &str, context: &Context) -> String {
        let variant = context.variant.unwrap_or(Variant::Normal);
        let plain = |text: &str| if variant == Variant::Normal { text.to_string() } else { self.styled(text, variant) };
        if context.face.is_none() && context.alphabet.is_none() {
            return plain(text);
        }
        let (bold, italic) = weight_and_slant(context.variant).unwrap_or_default();
        let own = context.face.as_ref().filter(|face| self.has_own_style(&face.0, context.variant));
        let styled = |character: char| {
            if own.is_some_and(|face| face.0.glyph(character).is_some()) {
                return character.to_string();
            }
            let family = context.alphabet.and_then(|alphabet| alphabet.apply(character, bold, italic));
            family.map_or_else(|| plain(character.encode_utf8(&mut [0; 4])), String::from)
        };
        text.chars().map(styled).collect()
    }
}
