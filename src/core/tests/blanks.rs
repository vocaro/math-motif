//! Blanks, the boxes that a host fills in itself: `mpadded` with an `id`, a `width`, a `height` and a `depth`
//! around an empty `mi`. Where a layout places them, how they are read, and `\mathblank` in LaTeX.
#![cfg(all(feature = "mathml", feature = "latex"))]

use std::collections::BTreeMap;
use std::sync::Arc;

use common::links::problems;
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Rect;
use math_motif::layout::{Links, Style, lines};
use math_motif::limits::{Limit, TEXT_LENGTH};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{Catalog, FlatVocabulary, Spoken, Vocabulary, Word, read, read_with_blanks};
use math_motif::{Error, latex};

mod common;

const BLANK: &str = "<mpadded id='b' width='30px' height='10px' depth='5px'><mi/></mpadded>";

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

fn formula(markup: &str) -> Node {
    let markup = if markup.starts_with("<math") { markup.to_string() } else { format!("<math>{markup}</math>") };
    parse(markup.as_bytes()).unwrap()
}

/// The `id`, the row and the frame of every element that is reported, at 20 points.
fn frames(root: &Node, fonts: &FontStack, width: f64) -> Vec<(String, usize, Rect)> {
    let layout = lines(root, fonts, &Style::new(20.0).with_script_forms(true), width, None).unwrap();
    let mut found = Vec::new();
    for (index, row) in layout.rows.iter().enumerate() {
        found.extend(row.elements.iter().map(|place| (place.id.clone().unwrap(), index, place.frame)));
    }
    found
}

/// The one frame of the element `id`.
fn frame(markup: &str, id: &str, fonts: &FontStack) -> Rect {
    let mut found = frames(&formula(markup), fonts, f64::INFINITY);
    found.retain(|(known, ..)| known == id);
    assert_eq!(found.len(), 1, "{id} in {markup}: {found:?}");
    found[0].2
}

fn is_near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Places that a formula has for a blank, with a `B` for it.
const PLACES: [&str; 17] = [
    "<mi>x</mi><mo>+</mo>B<mo>=</mo><mn>7</mn>",
    "<mfrac>B<mn>2</mn></mfrac><mo>+</mo><mi>x</mi>",
    "<mfrac><mn>1</mn>B</mfrac>",
    "<msup><mi>x</mi>B</msup>",
    "<msub>B<mi>i</mi></msub>",
    "<msubsup><mi>x</mi>B<mn>2</mn></msubsup>",
    "<msqrt>B<mo>+</mo><mn>1</mn></msqrt>",
    "<mroot><mi>x</mi>B</mroot>",
    "<munderover><mo>&#x2211;</mo>B<mi>n</mi></munderover><mi>x</mi>",
    "<mtable><mtr><mtd><mi>a</mi></mtd><mtd>B</mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>",
    "<mo>(</mo>B<mo>)</mo>",
    "<menclose notation='box'>B</menclose>",
    "<mstyle mathbackground='yellow'><mrow>B</mrow></mstyle>",
    "<semantics>B<annotation>x</annotation></semantics>",
    "<mi>a</mi><mo linebreak='newline'>=</mo>B<mo>+</mo><mi>c</mi>",
    "<mi>x</mi><mfenced><mrow>B</mrow><mi>y</mi></mfenced>",
    "<mstack><mn>12</mn><msrow><mo>+</mo>B</msrow><msline/><mn>19</mn></mstack>",
];

/// A blank is where a box of its size that draws something is: one with a background, which is reported as any
/// element is.
#[test]
fn a_blank_is_where_a_box_with_a_background_is() {
    let Some(fonts) = stix() else { return };
    let filled = BLANK.replace("<mpadded", "<mpadded mathbackground='red'");
    for place in PLACES {
        for direction in ["ltr", "rtl"] {
            for width in [f64::INFINITY, 70.0, 40.0] {
                let [blank, filled] = [BLANK, &filled].map(|with| formula(&format!("<math dir='{direction}'>{}</math>", place.replace('B', with))));
                let (found, expected) = (frames(&blank, &fonts, width), frames(&filled, &fonts, width));
                assert_eq!((found.len(), expected.len()), (1, 1), "{place} {direction} at {width}: {found:?}");
                let ((_, row, found), (_, expected_row, expected)) = (&found[0], &expected[0]);
                let is_same = is_near(found.x, expected.x) && is_near(found.y, expected.y) && is_near(found.width, expected.width) && is_near(found.height, expected.height);
                assert!(row == expected_row && is_same, "{place} {direction} at {width}: {found:?} in {row}, not {expected:?} in {expected_row}");
                assert_eq!(problems(&blank, &fonts, &Style::new(20.0), width, None), [] as [String; 0], "{place} {direction} at {width}");
            }
        }
    }
}

#[test]
fn a_blank_sits_on_the_baseline_of_what_it_is_in() {
    let Some(fonts) = stix() else { return };
    let of = |markup: &str| frame(&markup.replace('B', BLANK), "b", &fonts);
    let row = of("<mi>x</mi>B");
    assert!(is_near(row.y, -5.0) && is_near(row.width, 30.0) && is_near(row.height, 15.0) && row.x > 0.0, "{row:?}");
    // The fraction bar is above the baseline and below the numerator's descent.
    let (upper, lower) = (of("<mfrac>B<mn>2</mn></mfrac>"), of("<mfrac><mn>1</mn>B</mfrac>"));
    assert!(upper.y > 0.0 && lower.max_y() < upper.y, "{upper:?} {lower:?}");
    assert!(of("<msup><mi>x</mi>B</msup>").y > row.y);
    assert!(is_near(of("<msqrt>B</msqrt>").y, -5.0));
    // On the baseline of the cell beside it.
    let cells = format!("<mtable><mtr><mtd>{}</mtd><mtd>{BLANK}</mtd></mtr></mtable>", BLANK.replace("'b'", "'a'").replace("5px", "9px"));
    let (first, second) = (frame(&cells, "a", &fonts), frame(&cells, "b", &fonts));
    assert!(is_near(first.y + 9.0, second.y + 5.0) && first.max_x() < second.x, "{first:?} {second:?}");
}

/// In `em` a blank is smaller in a script, and in `pt` it is not.
#[test]
fn a_length_in_em_goes_by_the_size_there() {
    let Some(fonts) = stix() else { return };
    let widths = |unit: &str| {
        let blank = format!("<mpadded id='b' width='3{unit}' height='1{unit}' depth='1{unit}'><mi/></mpadded>");
        (frame(&blank, "b", &fonts).width, frame(&format!("<msup><mi>x</mi>{blank}</msup>"), "b", &fonts).width)
    };
    let (base, script) = widths("em");
    assert!(is_near(base, 60.0) && script < 50.0 && script > 30.0, "{base} {script}");
    let (base, script) = widths("pt");
    assert!(is_near(base, 4.0) && is_near(script, 4.0), "{base} {script}");
}

#[test]
fn fences_cover_the_ascent_and_the_descent_of_a_blank() {
    let Some(fonts) = stix() else { return };
    for (height, depth) in [(50, 5), (10, 50), (40, 40)] {
        let markup = format!("<mo id='open'>(</mo><mpadded id='b' width='30px' height='{height}px' depth='{depth}px'><mi/></mpadded><mo id='close'>)</mo>");
        let blank = frame(&markup, "b", &fonts);
        for id in ["open", "close"] {
            let fence = frame(&markup, id, &fonts);
            // A fence may be half an em shorter than what it is around, a part of it at each end.
            assert!(fence.y <= blank.y + 5.0 && fence.max_y() >= blank.max_y() - 5.0, "{height} {depth}: {fence:?} {blank:?}");
        }
    }
}

#[test]
fn a_blank_has_its_place_after_a_break_and_from_right_to_left() {
    let Some(fonts) = stix() else { return };
    let second = BLANK.replace("'b'", "'c'");
    let markup = format!("<mi>a</mi><mo>+</mo>{BLANK}<mo linebreak='newline'>=</mo>{second}<mo>+</mo><mi>c</mi>");
    let found = frames(&formula(&markup), &fonts, f64::INFINITY);
    assert_eq!(found.iter().map(|(id, row, _)| (id.as_str(), *row)).collect::<Vec<_>>(), [("b", 0), ("c", 1)]);
    assert!(found.iter().all(|(.., frame)| is_near(frame.y, -5.0)), "{found:?}");
    // The first of a row is at its right.
    let found = frames(&formula(&format!("<math dir='rtl'>{BLANK}<mo>+</mo>{second}</math>")), &fonts, f64::INFINITY);
    assert!(is_near(found[1].2.x, 0.0) && found[1].2.max_x() < found[0].2.x, "{found:?}");
    // Where the line is too short, each is in one row and inside the line.
    let sum = (0..20).map(|index| BLANK.replace("'b'", &format!("'{index}'"))).collect::<Vec<_>>().join("<mo>+</mo>");
    for direction in ["ltr", "rtl"] {
        let found = frames(&formula(&format!("<math dir='{direction}'><mrow>{sum}</mrow></math>")), &fonts, 150.0);
        assert_eq!(found.iter().map(|(id, ..)| id.parse().unwrap()).collect::<Vec<usize>>(), (0..20).collect::<Vec<_>>());
        assert!(found[19].1 > 3 && found.iter().all(|(.., frame)| frame.x >= -1e-6 && frame.max_x() <= 150.0 + 1e-6), "{found:?}");
    }
}

/// Anything else that draws nothing has no place without links, and is not read.
#[test]
fn only_a_blank_is_one() {
    let Some(fonts) = stix() else { return };
    let others = [
        "<mpadded width='30px' height='10px' depth='5px'><mi/></mpadded>",
        "<mpadded id='' width='30px' height='10px' depth='5px'><mi/></mpadded>",
        "<mpadded id='b' width='30px' height='10px'><mi/></mpadded>",
        "<mpadded id='b' width='30px' depth='5px'><mi/></mpadded>",
        "<mpadded id='b' height='10px' depth='5px'><mi/></mpadded>",
        "<mpadded id='b' width='30px' height='10px' depth='5px'/>",
        "<mpadded id='b' width='30px' height='10px' depth='5px'><mi/><mi/></mpadded>",
        "<mpadded id='b' width='30px' height='10px' depth='5px'><mn/></mpadded>",
        "<mpadded id='b' width='30px' height='10px' depth='5px'><mrow><mi/></mrow></mpadded>",
        "<mrow id='b'><mi/></mrow>",
        "<mspace id='b' width='30px' height='10px' depth='5px'/>",
        "<mi id='b'/>",
        &format!("<mphantom>{BLANK}</mphantom>"),
        &format!("<maction selection='2'>{BLANK}<mi/></maction>"),
    ];
    for other in others {
        let root = formula(&format!("<mn>1</mn>{other}"));
        assert_eq!(frames(&root, &fonts, f64::INFINITY), [], "{other}");
        assert_eq!(read(&root, "en", Catalog::standard()).text, "1", "{other}");
    }
    // White space is nothing, and what is around a blank is no blank.
    let spaced = "<mrow id='row'><mpadded id='b' width='30px' height='10px' depth='5px'> <mi> </mi> </mpadded></mrow>";
    let found = frames(&formula(spaced), &fonts, f64::INFINITY);
    assert_eq!(found.iter().map(|(id, ..)| id.as_str()).collect::<Vec<_>>(), ["b"]);
}

/// A size that is no number is that of the empty content, as for any `mpadded`. One past the bound on extent
/// is refused.
#[test]
fn sizes_are_bounded() {
    let Some(fonts) = stix() else { return };
    let sized = |size: &str| formula(&format!("<mpadded id='b' width='{size}' height='{size}' depth='{size}'><mi/></mpadded>"));
    for size in ["NaN", "NaNpx", "infinity", "infpx", "1e999px", "", "-5px"] {
        let found = frames(&sized(size), &fonts, f64::INFINITY)[0].2;
        assert!(found.width == 0.0 && found.height == 0.0, "{size}: {found:?}");
    }
    // A length is no more than 1000 em.
    assert!(is_near(frames(&sized("999999999px"), &fonts, f64::INFINITY)[0].2.width, 20_000.0));
    for links in [Links::Off, Links::Elements] {
        let refused = lines(&sized("999999999px"), &fonts, &Style::new(60.0).with_links(links), f64::INFINITY, None);
        assert_eq!(refused.err(), Some(Error::LimitExceeded(Limit::Extent)));
    }
}

#[test]
fn a_blank_is_read_as_the_word_of_the_vocabulary() {
    let speak = |body: &str, locale: &str| read(&formula(&body.replace('B', BLANK)), locale, Catalog::standard()).text;
    for (locale, word) in [("en", "blank"), ("en-GB", "blank"), ("fr", "vide"), ("de", "leer"), ("es", "vacío"), ("it", "vuoto")] {
        let reading = speak("<mn>3</mn><mo>+</mo>B<mo>=</mo><mn>7</mn>", locale);
        assert_eq!(reading.split(' ').nth(2), Some(word), "{locale}: {reading}");
    }
    // It is one word, so that nothing says where it ends.
    for (body, expected) in [
        ("<mfrac><mn>1</mn>B</mfrac>", "1 over blank"),
        ("<msup><mi>x</mi>B</msup>", "x to the power of blank"),
        ("<msqrt>B</msqrt>", "the square root of blank"),
    ] {
        assert_eq!(speak(body, "en"), expected, "{body}");
    }
}

#[test]
fn a_host_has_its_own_words_for_a_blank() {
    let root = formula(&format!("<mn>3</mn><mo>+</mo>{BLANK}<mo>=</mo>{}", BLANK.replace("'b'", "'c'")));
    let of = |blanks: &[(&str, &str)]| {
        let blanks: BTreeMap<String, String> = blanks.iter().map(|(id, words)| (id.to_string(), words.to_string())).collect();
        read_with_blanks(&root, "en", Catalog::standard(), &blanks)
    };
    assert_eq!(of(&[("b", "first answer"), ("c", " the\n sum ")]).text, "3 plus first answer equals the sum");
    assert_eq!(of(&[("b", "+"), ("c", " ")]).text, "3 plus + equals blank", "words are no symbols, and white space is no word");
    assert_eq!(of(&[("x", "nothing")]), read(&root, "en", Catalog::standard()));
    // They count as text of the formula.
    let long = of(&[("b", &"a".repeat(TEXT_LENGTH + 1))]);
    assert_eq!(long.exceeded_limit, Some(Limit::TextLength));
    assert!(long.text.len() < 100);
}

/// A vocabulary of a host's needs no term for a blank that it did not have.
#[test]
fn a_host_vocabulary_reads_a_blank_with_its_word_for_nothing() {
    let english = Catalog::standard().exact("en").unwrap();
    let words = |word: Word| Spoken::Owned(if word == Word::Blank { "nenio" } else { english.word(word) }.to_string());
    let vocabulary = FlatVocabulary::new("eo", words, |_| false, Vec::new(), |_, parts, _, _| parts.join(" "));
    let catalog = Catalog::new([Arc::new(vocabulary) as Arc<dyn Vocabulary>]);
    let reading = read(&formula(&format!("<mi>x</mi>{BLANK}")), "eo", &catalog);
    assert_eq!((reading.text.as_str(), reading.language.as_str()), ("x nenio", "eo"));
}

#[test]
fn latex_has_a_command_for_a_blank() {
    let parsed = |markup: &str| latex::parse(markup.as_bytes());
    let expected = "<math><mn>3</mn><mo>+</mo><mpadded id='a_1' width='2.5em' height='0.8em' depth='10pt'><mi/></mpadded></math>";
    assert_eq!(parsed(r"3+\mathblank{a_1}{2.5em}{.8 em}{ 10pt }").unwrap(), parse(expected.as_bytes()).unwrap());
    let reading = read(&parsed(r"\frac12+x^\mathblank{n}{1em}{1em}{0pt}").unwrap(), "en", Catalog::standard());
    assert_eq!(reading.text, "1 over 2 plus x to the power of blank");
    for (markup, reason) in [
        (r"\mathblank", "missing delimiter"),
        (r"\mathblank{}{1em}{1em}{1em}", "identifier"),
        (r"\mathblank{a b}{1em}{1em}{1em}", "identifier"),
        (r"\mathblank{\a}{1em}{1em}{1em}", "identifier"),
        (r"\mathblank{{a}}{1em}{1em}{1em}", "identifier"),
        (r"\mathblank{a}{1em}{1em}", "missing delimiter"),
        (r"\mathblank{a}{1em}{1em}{1em", "missing delimiter"),
        (r"\mathblank{a}{}{1em}{1em}", "length"),
        (r"\mathblank{a}{1}{1em}{1em}", "length"),
        (r"\mathblank{a}{-1em}{1em}{1em}", "length"),
        (r"\mathblank{a}{1.2.3em}{1em}{1em}", "length"),
        (r"\mathblank{a}{NaNem}{1em}{1em}", "length"),
        (r"\mathblank{a}{infem}{1em}{1em}", "length"),
        (r"\mathblank{a}{1px}{1em}{1em}", "length"),
        (r"\mathblank{a}{50%}{1em}{1em}", "length"),
    ] {
        assert_eq!(parsed(markup), Err(Error::InvalidMarkup(reason.into())), "{markup}");
    }
    for size in ["50001pt", &format!("{}em", "9".repeat(400))] {
        assert_eq!(parsed(&format!(r"\mathblank{{a}}{{{size}}}{{1em}}{{1em}}")), Err(Error::LimitExceeded(Limit::Extent)));
    }
    // However many digits are written, the length is one that MathML has.
    let long = parsed(&format!(r"\mathblank{{a}}{{0.{}em}}{{1em}}{{1em}}", "3".repeat(100))).unwrap();
    assert_eq!(long.children[0].attributes["width"], "0.333333em");
}

#[test]
fn a_blank_in_latex_has_its_markup() {
    let markup = r"x + \mathblank{a}{1em}{1em}{0pt} y";
    let (root, map) = latex::parse_with_source(markup.as_bytes()).unwrap();
    assert_eq!(root, latex::parse(markup.as_bytes()).unwrap());
    // math, mi, mo, mpadded, mi, mi
    assert_eq!(&markup[map.element(3).unwrap()], r"\mathblank{a}{1em}{1em}{0pt}");
    let inside = map.element(4).unwrap();
    assert!(inside.is_empty() && inside.start == markup.find(" y").unwrap(), "{inside:?}");
}
