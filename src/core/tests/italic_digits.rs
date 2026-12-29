//! Italic digits, and letters without an italic form: Unicode has no characters for them, so the
//! upright glyphs are slanted as the font's italic letters are.

mod common;

use std::sync::Arc;

use math_motif::display::{DisplayList, GlyphRun, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Point, Rect};
use math_motif::layout::{Style, layout, lines};
use math_motif::mathml::parse;

const FONTS: [(&str, f64); 2] = [("Supplemental/STIXTwoMath.otf", 0.206), ("latinmodern-math.otf", 0.25)];
const EM: f64 = 20.0;

fn font(file: &str) -> Option<FontStack> {
    let data = common::read_system_font(file)?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap())))
}

fn stix() -> Option<FontStack> {
    font(FONTS[0].0)
}

fn lay_out(fonts: &FontStack, body: &str) -> DisplayList {
    layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), fonts, &Style::new(EM)).unwrap()
}

/// Every run of a layout's first row, with its place.
fn runs(list: &DisplayList) -> Vec<(GlyphRun, Point)> {
    let mut commands = Vec::new();
    flatten(&list.rows[0].items, Point::default(), &mut commands);
    commands.iter().filter_map(|command| if let Item::Glyphs(run) = command.item { Some((run.clone(), command.origin)) } else { None }).collect()
}

/// Each glyph a formula draws, and how far it is slanted.
fn glyphs(fonts: &FontStack, body: &str) -> Vec<(u16, f64)> {
    let slanted = |(run, _): (GlyphRun, Point)| {
        let transform = run.glyph_transform.as_deref().copied().unwrap_or(Affine::IDENTITY);
        assert_eq!(Affine { c: 0.0, ..transform }, Affine::IDENTITY, "{body}");
        run.glyphs.into_iter().map(move |glyph| (glyph, transform.c))
    };
    runs(&lay_out(fonts, body)).into_iter().flat_map(slanted).collect()
}

/// The glyphs of `characters`, all slanted by `slant`.
fn all(fonts: &FontStack, characters: &str, slant: f64) -> Vec<(u16, f64)> {
    let face = fonts.face_for('x');
    characters.chars().map(|character| (face.glyph(character).unwrap(), slant)).collect()
}

fn assert_drawn(fonts: &FontStack, body: &str, characters: &str, slant: f64) {
    let (drawn, expected) = (glyphs(fonts, body), all(fonts, characters, slant));
    let agrees = drawn.len() == expected.len() && drawn.iter().zip(&expected).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 0.005);
    assert!(agrees, "{body}: {drawn:?}, not {expected:?}");
}

#[test]
fn digits_are_slanted_as_the_font_s_letters_are() {
    for (file, slant) in FONTS {
        let Some(fonts) = font(file) else { continue };
        for (body, characters) in [
            ("<mn mathvariant='italic'>12</mn>", "12"),
            ("<mn fontstyle='italic'>12</mn>", "12"),
            ("<mstyle mathvariant='italic'><mn>12</mn></mstyle>", "12"),
            ("<mtext mathvariant='italic'>12</mtext>", "12"),
            ("<mi mathvariant='italic'>1</mi>", "1"),
            ("<mo mathvariant='italic'>1</mo>", "1"),
            ("<mn mathvariant='bold-italic'>12</mn>", "𝟏𝟐"),
            ("<mn fontweight='bold' fontstyle='italic'>12</mn>", "𝟏𝟐"),
            ("<mn mathvariant='italic'>𝟏</mn>", "𝟏"),
        ] {
            assert_drawn(&fonts, body, characters, slant);
        }
        let slant = if file.starts_with("latin") { 0.2125 } else { slant };
        assert_drawn(&fonts, "<mn mathvariant='sans-serif-italic'>12</mn>", "𝟣𝟤", slant);
        assert_drawn(&fonts, "<mn mathvariant='sans-serif-bold-italic'>12</mn>", "𝟭𝟮", slant);
    }
}

#[test]
fn only_an_italic_style_slants() {
    let Some(fonts) = stix() else { return };
    for (body, characters) in [
        ("<mn>12</mn>", "12"),
        ("<mi>1</mi>", "1"),
        ("<mi>é</mi>", "é"),
        ("<mn mathvariant='bold'>12</mn>", "𝟏𝟐"),
        ("<mn mathvariant='normal' fontstyle='italic'>12</mn>", "12"),
        ("<mstyle mathvariant='italic'><mn mathvariant='normal'>12</mn></mstyle>", "12"),
        ("<mi mathvariant='italic'>ab</mi>", "𝑎𝑏"),
        // A character with an italic form that the style itself lacks takes that one.
        ("<mi mathvariant='bold-italic'>ı</mi>", "𝚤"),
        ("<mi mathvariant='sans-serif-italic'>α</mi>", "𝛼"),
        // Operators and punctuation have none, and stay as they are.
        ("<mtext mathvariant='bold-italic'>(,)</mtext>", "(,)"),
        ("<mo mathvariant='italic'>+</mo>", "+"),
    ] {
        assert_drawn(&fonts, body, characters, 0.0);
    }
}

#[test]
fn letters_without_an_italic_form_are_slanted_between_those_with_one() {
    let Some(fonts) = stix() else { return };
    let drawn = glyphs(&fonts, "<mtext mathvariant='italic'>né 1.5</mtext>");
    let slanted: Vec<bool> = drawn.iter().map(|&(_, slant)| slant > 0.0).collect();
    assert_eq!(slanted, [false, true, false, true, false, true]);
    let bold = glyphs(&fonts, "<mi mathvariant='bold-italic'>ϝ</mi>");
    assert_eq!(bold.len(), 1);
    assert_eq!(bold[0].0, all(&fonts, "𝟋", 0.0)[0].0);
    assert!(bold[0].1 > 0.0);
}

/// The bounds of the outlines a run draws, from the row's origin.
fn outlines(list: &DisplayList, (run, at): &(GlyphRun, Point)) -> Rect {
    let face = &list.fonts[run.font];
    let scale = run.size / face.units_per_em();
    let placed = run.glyphs.iter().zip(&run.positions).filter_map(|(&glyph, position)| {
        let to = Affine::scale(scale, scale).then(&run.glyph_transform.as_deref().copied().unwrap_or(Affine::IDENTITY)).then(&Affine::translation(at.x + position.x, at.y + position.y));
        face.outline(glyph)?.transformed(&to).bounds()
    });
    placed.reduce(|left, right| left.union(&right)).unwrap()
}

#[test]
fn ink_and_width_hold_the_slanted_glyphs() {
    for (file, _) in FONTS {
        let Some(fonts) = font(file) else { continue };
        for element in ["mn", "mtext", "mi"] {
            for digits in ["7", "12", "0123456789"] {
                let list = lay_out(&fonts, &format!("<{element} mathvariant='italic'>{digits}</{element}>"));
                let [run] = runs(&list).try_into().unwrap();
                let (ink, outline) = (run.0.ink.offset(run.1.x, run.1.y), outlines(&list, &run));
                for (stated, drawn) in [(ink.x, outline.x), (ink.y, outline.y), (ink.max_x(), outline.max_x()), (ink.max_y(), outline.max_y())] {
                    assert!((stated - drawn).abs() < 1e-6, "{file}: {element} {digits}: {ink:?}, not {outline:?}");
                }
                assert!(ink.max_x() <= list.width + 1e-6, "{file}: {element} {digits}: {ink:?} in {}", list.width);
                let upright = lay_out(&fonts, &format!("<mn>{digits}</mn>"));
                assert!(list.width >= upright.width && list.width < upright.width + 0.2 * EM, "{file}: {element} {digits}");
            }
        }
    }
}

#[test]
fn scripts_follow_the_slant() {
    for (file, _) in FONTS {
        let Some(fonts) = font(file) else { continue };
        let list = lay_out(&fonts, "<msubsup><mn mathvariant='italic'>7</mn><mn>2</mn><mn>3</mn></msubsup>");
        let [base, first, second] = runs(&list).try_into().unwrap();
        let (sub, sup) = if first.1.y < second.1.y { (first, second) } else { (second, first) };
        let [base, sub, sup] = [&base, &sub, &sup].map(|run| outlines(&list, run));
        assert!(sup.x >= base.max_x() - 1e-6, "{file}: {base:?} {sup:?}");
        // The subscript is under what leans out.
        assert!(sub.x < sup.x - 0.02 * EM, "{file}: {sub:?} {sup:?}");
    }
}

/// Text in both directions is kept shaped, to be broken again: the same digits upright and slanted
/// are two texts.
#[test]
fn slanted_and_upright_digits_in_bidirectional_text_are_apart() {
    let Some(fonts) = stix() else { return };
    let text = |variant: &str| format!("<mtext mathvariant='{variant}'>שלום 12 שלום 34</mtext>");
    let markup = format!("<math dir='rtl'>{}{}</math>", text("italic"), text("normal"));
    let list = lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(EM), 60.0, None).unwrap();
    let mut slanted = [0, 0];
    for row in &list.rows {
        let mut commands = Vec::new();
        flatten(&row.items, Point::default(), &mut commands);
        for command in &commands {
            let Item::Glyphs(run) = command.item else { continue };
            let digits: Vec<u16> = "1234".chars().map(|digit| fonts.face_for('x').glyph(digit).unwrap()).collect();
            slanted[usize::from(run.glyph_transform.is_some())] += run.glyphs.iter().filter(|glyph| digits.contains(glyph)).count();
        }
    }
    assert!(list.rows.len() > 1);
    assert_eq!(slanted, [4, 4]);
}

#[test]
fn latex_alphabets_draw_the_digits_they_name() {
    let Some(fonts) = stix() else { return };
    for (latex, characters, is_slanted) in [(r"\mathit{12}", "12", true), (r"\textit{12}", "12", true), (r"\textbf{\textit{12}}", "𝟏𝟐", true), (r"\boldsymbol{12}", "𝟏𝟐", false)] {
        let list = layout(&math_motif::latex::parse(latex.as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap();
        let [(run, _)] = runs(&list).try_into().unwrap();
        assert_eq!(run.glyphs, all(&fonts, characters, 0.0).into_iter().map(|(glyph, _)| glyph).collect::<Vec<_>>(), "{latex}");
        assert_eq!(run.glyph_transform.is_some(), is_slanted, "{latex}");
    }
}
