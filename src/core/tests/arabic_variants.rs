//! `mathvariant` forms of Arabic letters, which are drawn with the Arabic Mathematical Alphabetic
//! Symbols (U+1EE00–U+1EEFF) where a font has them and as the letter itself where none does.

use std::sync::Arc;

use math_motif::display::{DisplayList, Item};
use math_motif::font::{Face, Fallback, FontStack};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

mod common;

/// Each form of seen (U+0633), and the character that draws it.
const FORMS: [(&str, char); 5] = [
    ("initial", '\u{1EE2E}'),
    ("tailed", '\u{1EE4E}'),
    ("looped", '\u{1EE8E}'),
    ("stretched", '\u{1EE6E}'),
    ("double-struck", '\u{1EEAE}'),
];
const SEEN: char = '\u{633}';
const LAM: char = '\u{644}';

fn test_font() -> Vec<u8> {
    std::fs::read(common::repository().join("tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf")).unwrap()
}

/// The test font with a `cmap` of its own: each character draws the glyph that the test font has
/// for the character beside it. Beh (U+0628) and teh (U+062A) have joining forms.
fn face(characters: &[(char, char)]) -> Arc<Face> {
    let original = Face::new(Arc::from(test_font()), 0, &[]).unwrap();
    let mut groups: Vec<(u32, u32)> = characters.iter().map(|&(character, like)| (u32::from(character), u32::from(original.glyph(like).unwrap()))).collect();
    groups.sort_unstable();
    let mut cmap = Vec::new();
    // One subtable, for Windows' full Unicode, of format 12.
    cmap.extend([0u16, 1, 3, 10].into_iter().flat_map(u16::to_be_bytes));
    cmap.extend(12u32.to_be_bytes());
    cmap.extend([12u16, 0].into_iter().flat_map(u16::to_be_bytes));
    cmap.extend([16 + 12 * groups.len() as u32, 0, groups.len() as u32].into_iter().flat_map(u32::to_be_bytes));
    for (character, glyph) in groups {
        cmap.extend([character, character, glyph].into_iter().flat_map(u32::to_be_bytes));
    }
    let mut font = test_font();
    font.resize(font.len().next_multiple_of(4), 0);
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let record = (0..tables).map(|table| 12 + 16 * table).find(|&record| &font[record..record + 4] == b"cmap").unwrap();
    let (offset, length) = (font.len() as u32, cmap.len() as u32);
    font[record + 8..record + 12].copy_from_slice(&offset.to_be_bytes());
    font[record + 12..record + 16].copy_from_slice(&length.to_be_bytes());
    font.extend(cmap);
    Arc::new(Face::new(Arc::from(font), 0, &[]).unwrap())
}

/// A math font with letters and none of their forms.
fn letters() -> Arc<Face> {
    face(&[(' ', ' '), ('"', 'A'), (SEEN, '\u{628}'), (LAM, '\u{62A}'), ('\u{628}', '\u{628}'), ('\u{62A}', '\u{62A}')])
}

/// A font with every form of seen.
fn forms() -> Arc<Face> {
    face(&FORMS.map(|(_, form)| (form, 'A')))
}

struct Only(Arc<Face>);

impl Fallback for Only {
    fn face_for(&self, character: char) -> Option<Arc<Face>> {
        self.0.glyph(character).map(|_| self.0.clone())
    }
}

fn lay_out(fonts: &FontStack, markup: &str) -> DisplayList {
    layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), fonts, &Style::new(20.0)).unwrap()
}

/// The two draw the same glyphs of the same fonts in the same places.
fn assert_same(fonts: &FontStack, markup: &str, expected: &str) {
    let (drawn, wanted) = (lay_out(fonts, markup), lay_out(fonts, expected));
    assert_eq!(drawn.rows[0].items, wanted.rows[0].items, "{markup}");
    assert_eq!(drawn.rows[0].width, wanted.rows[0].width, "{markup}");
    assert!(drawn.fonts.iter().map(Arc::as_ptr).eq(wanted.fonts.iter().map(Arc::as_ptr)), "{markup}");
    fn has_missing_glyph(items: &[Item]) -> bool {
        items.iter().any(|item| match item {
            Item::Glyphs(run) => run.glyphs.contains(&0),
            Item::Group { items, .. } => has_missing_glyph(items),
            _ => false,
        })
    }
    assert!(!has_missing_glyph(&drawn.rows[0].items), "{markup}");
}

#[test]
fn a_form_no_font_has_is_drawn_as_the_letter() {
    let letters = FontStack::new(letters());
    // With a fallback that has nothing either.
    let with_fallback = letters.clone().with_fallback(Arc::new(Only(face(&[('A', 'A')]))));
    for fonts in [&letters, &with_fallback] {
        for (variant, _) in FORMS {
            for name in ["mi", "mn", "mtext", "ms", "mo"] {
                assert_same(fonts, &format!("<{name} mathvariant='{variant}'>{SEEN}</{name}>"), &format!("<{name} mathvariant='normal'>{SEEN}</{name}>"));
            }
            // Inherited, and the `alt` of a glyph that is not there, on a background and off it.
            for content in [format!("<mi>{SEEN}</mi>"), format!("<mtext><mglyph alt='{SEEN}'/></mtext>"), format!("<mtext><mglyph alt='{SEEN}' mathbackground='red'/></mtext>"), format!("<mo>{SEEN}<mglyph alt='{SEEN}'/></mo>")] {
                assert_same(fonts, &format!("<mstyle mathvariant='{variant}'>{content}</mstyle>"), &format!("<mstyle mathvariant='normal'>{content}</mstyle>"));
            }
        }
        // The letters join as they do without a variant.
        let word = "\u{628}\u{62A} \u{628}\u{62A}";
        assert_same(fonts, &format!("<mtext mathvariant='looped'>{word}</mtext>"), &format!("<mtext>{word}</mtext>"));
    }
}

#[test]
fn a_form_a_font_has_is_drawn() {
    let math_font = FontStack::new(face(&[(SEEN, '\u{628}'), ('\u{1EE2E}', 'A'), ('\u{1EE4E}', 'A'), ('\u{1EE8E}', 'A'), ('\u{1EE6E}', 'A'), ('\u{1EEAE}', 'A')]));
    let stacked = FontStack::new(letters()).with_face(forms());
    let fallback = FontStack::new(letters()).with_fallback(Arc::new(Only(forms())));
    for fonts in [&math_font, &stacked, &fallback] {
        for (variant, form) in FORMS {
            for name in ["mi", "mo"] {
                let markup = format!("<{name} mathvariant='{variant}'>{SEEN}</{name}>");
                assert_same(fonts, &markup, &format!("<{name} mathvariant='normal'>{form}</{name}>"));
                assert_ne!(lay_out(fonts, &markup).rows[0].items, lay_out(fonts, &format!("<{name} mathvariant='normal'>{SEEN}</{name}>")).rows[0].items);
            }
        }
    }
}

#[test]
fn each_letter_of_a_token_takes_the_form_a_font_has() {
    // Lam has these forms too, and no font here has them.
    let fonts = FontStack::new(letters()).with_fallback(Arc::new(Only(forms())));
    for (variant, form) in FORMS {
        for direction in ["ltr", "rtl"] {
            assert_same(
                &fonts,
                &format!("<mtext dir='{direction}' mathvariant='{variant}'>{LAM}{SEEN}{LAM} {SEEN}</mtext>"),
                &format!("<mtext dir='{direction}'>{LAM}{form}{LAM} {form}</mtext>"),
            );
        }
    }
}
