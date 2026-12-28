//! MathML features that act on each other (MathML 3, chapter 3). Each expected result is the
//! specification's, cited at the test: markup it defines as equivalent, a mirrored drawing, or
//! positions and sizes it gives. Most parts are `mspace` boxes, found by the color of their
//! `mathbackground`, so that no expectation depends on the shape of a glyph.

use std::sync::Arc;

use math_motif::display::{Color, DisplayList, GlyphRun, Item, Row};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{PathElement, Point, Rect};
use math_motif::layout::{Style, layout, lines};
use math_motif::mathml::parse;

mod common;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

fn lay_out_at(fonts: &FontStack, size: f64, markup: &str) -> DisplayList {
    layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(size)).unwrap()
}

fn lay_out(fonts: &FontStack, markup: &str) -> DisplayList {
    lay_out_at(fonts, 20.0, markup)
}

fn math(body: &str) -> String {
    format!("<math>{body}</math>")
}

fn block(body: &str) -> String {
    format!("<math display='block'>{body}</math>")
}

/// Every item with its groups taken apart, in the coordinates of `items`, y up.
fn flattened<'a>(items: &'a [Item], origin: Point, found: &mut Vec<(Point, &'a Item)>) {
    for item in items {
        match item {
            Item::Group { items, at, .. } => flattened(items, Point::new(origin.x + at.x, origin.y + at.y), found),
            item => found.push((origin, item)),
        }
    }
}

/// What `content` draws and its extents, rounded, in an order that does not depend on the order of
/// drawing.
fn picture(content: &Row) -> (Vec<String>, String) {
    let mut found = Vec::new();
    flattened(&content.items, Point::new(0.0, 0.0), &mut found);
    let mut items: Vec<String> = found.iter().map(|(at, item)| format!("{item:?} at {:.6} {:.6}", at.x, at.y)).collect();
    items.sort();
    (items, format!("{:.6} {:.6} {:.6}", content.width, content.ascent, content.descent))
}

fn drawn(fonts: &FontStack, markup: &str) -> (Vec<String>, String) {
    picture(&lay_out(fonts, markup).rows[0])
}

/// The colored boxes of `content`, by color.
fn boxes(content: &Row) -> Vec<(u64, Rect)> {
    let mut found = Vec::new();
    flattened(&content.items, Point::new(0.0, 0.0), &mut found);
    let mut boxes: Vec<(u64, Rect)> = found
        .into_iter()
        .filter_map(|(at, item)| match item {
            Item::Rect(rect, color) if *color != Color::BLACK => {
                let key = [color.red, color.green, color.blue].iter().fold(0, |key, part| key * 256 + (part * 255.0).round() as u64);
                Some((key, rect.offset(at.x, at.y)))
            }
            _ => None,
        })
        .collect();
    boxes.sort_by(|a, b| (a.0, a.1.x, a.1.y).partial_cmp(&(b.0, b.1.x, b.1.y)).unwrap());
    boxes
}

/// The only box of `color`.
fn the_box(content: &Row, color: u32) -> Rect {
    let found: Vec<Rect> = boxes(content).into_iter().filter(|(key, _)| *key == u64::from(color)).map(|(_, rect)| rect).collect();
    assert_eq!(found.len(), 1, "boxes of #{color:06x}: {found:?}");
    found[0]
}

/// An `mspace` standing on its baseline, filled with `color`.
fn space(width: f64, height: f64, color: u32) -> String {
    format!("<mspace width='{width}px' height='{height}px' mathbackground='#{color:06x}'/>")
}

fn near(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() < 1e-6, "{what}: {actual} != {expected}");
}

/// Whether each box of `right_to_left` is that of `left_to_right` reflected across the line.
fn assert_mirrored(left_to_right: &Row, right_to_left: &Row, what: &str) {
    near(right_to_left.width, left_to_right.width, what);
    near(right_to_left.ascent, left_to_right.ascent, what);
    near(right_to_left.descent, left_to_right.descent, what);
    let mut expected: Vec<(u64, Rect)> =
        boxes(left_to_right).into_iter().map(|(color, rect)| (color, Rect { x: left_to_right.width - rect.max_x(), ..rect })).collect();
    expected.sort_by(|a, b| (a.0, a.1.x, a.1.y).partial_cmp(&(b.0, b.1.x, b.1.y)).unwrap());
    let actual = boxes(right_to_left);
    assert!(!actual.is_empty(), "{what}: nothing to compare");
    assert_eq!(actual.len(), expected.len(), "{what}");
    for ((color, actual), (expected_color, expected)) in actual.into_iter().zip(expected) {
        assert_eq!(color, expected_color, "{what}");
        for (actual, expected) in [(actual.x, expected.x), (actual.y, expected.y), (actual.width, expected.width), (actual.height, expected.height)] {
            near(actual, expected, &format!("{what}: #{color:06x}"));
        }
    }
}

// Right-to-left formulas. A right-to-left layout mirrors a left-to-right one, with the same shifts
// up and down (3.1.5.1).

/// Scripts, prescripts, shifts, roots, tables and frames within one another.
fn schemata() -> Vec<String> {
    let [a, b, c, d, e] = [space(30.0, 12.0, 0xff0000), space(8.0, 6.0, 0x00ff00), space(14.0, 7.0, 0x0000ff), space(5.0, 5.0, 0xffff00), space(11.0, 4.0, 0x00ffff)];
    vec![
        format!("<msubsup subscriptshift='1em' superscriptshift='2em'>{a}{b}{c}</msubsup>"),
        format!("<mmultiscripts subscriptshift='1em' superscriptshift='2em'>{a}{b}<none/><none/>{c}<mprescripts/>{d}<none/><none/>{e}</mmultiscripts>"),
        format!("<msup><msubsup>{a}{b}{c}</msubsup><msub>{d}{e}</msub></msup>"),
        format!("<mroot><mmultiscripts>{a}{b}{c}<mprescripts/>{d}<none/></mmultiscripts><msup>{e}{d}</msup></mroot>"),
        format!("<msqrt><msub>{a}{b}</msub>{c}</msqrt>"),
        format!("<menclose notation='box'><mfrac><msup>{a}{b}</msup><msub>{c}{d}</msub></mfrac></menclose>"),
        format!("<msup><mtable><mtr><mtd><msub>{a}{b}</msub></mtd><mtd>{c}</mtd></mtr><mtr><mtd>{d}</mtd><mtd><msqrt>{e}</msqrt></mtd></mtr></mtable>{b}</msup>"),
        format!("{a}<mpadded lspace='3px' width='+10px'><msup>{c}{b}</msup></mpadded>{d}"),
    ]
}

#[test]
fn right_to_left_schemata_mirror_within_one_another() {
    let Some(fonts) = stix() else { return };
    for body in schemata() {
        let left = lay_out(&fonts, &math(&body));
        let right = lay_out(&fonts, &format!("<math dir='rtl'>{body}</math>"));
        assert_mirrored(&left.rows[0], &right.rows[0], &body);
        // `mstyle` and `mrow` set the direction of what is in them as `math` does.
        for wrapper in ["mstyle", "mrow"] {
            let wrapped = lay_out(&fonts, &math(&format!("<{wrapper} dir='rtl'>{body}</{wrapper}>")));
            assert_mirrored(&left.rows[0], &wrapped.rows[0], &format!("{wrapper}: {body}"));
        }
        // A left-to-right `mrow` in a right-to-left formula is as it is in a left-to-right one.
        let within = lay_out(&fonts, &format!("<math dir='rtl'><mrow dir='ltr'>{body}</mrow></math>"));
        assert_eq!(boxes(&within.rows[0]), boxes(&left.rows[0]), "{body}");
    }
}

/// `lspace` and `rspace` are the leading and trailing space (3.2.5.2.1), around the whole of an
/// embellished operator (3.2.5.7.5).
#[test]
fn right_to_left_swaps_the_sides_of_an_embellished_operators_space() {
    let Some(fonts) = stix() else { return };
    let (a, b, script) = (space(10.0, 10.0, 0xff0000), space(7.0, 7.0, 0x00ff00), space(4.0, 4.0, 0x0000ff));
    let body = format!("{a}<msup><mo lspace='1em' rspace='3px'>+</mo>{script}</msup>{b}");
    let left = lay_out(&fonts, &math(&body));
    assert_mirrored(&left.rows[0], &lay_out(&fonts, &format!("<math dir='rtl'>{body}</math>")).rows[0], &body);
}

/// Only the `radical` and `phasorangle` notations follow the direction (3.3.9.2). The user guide
/// has `actuarial` and `madruwb` follow it too, so they are not here.
#[test]
fn right_to_left_leaves_the_sides_of_enclosures() {
    let Some(fonts) = stix() else { return };
    let content = space(30.0, 14.0, 0xff0000);
    for notation in ["left", "right", "top", "bottom", "box", "roundedbox", "circle", "updiagonalstrike", "downdiagonalstrike", "updiagonalarrow", "northeastarrow", "left updiagonalstrike", "right top"] {
        let body = format!("<menclose notation='{notation}'>{content}</menclose>");
        assert_eq!(drawn(&fonts, &format!("<math dir='rtl'>{body}</math>")), drawn(&fonts, &math(&body)), "{notation}");
    }
}

/// The points of every path, and every black rectangle's corners.
fn strokes(content: &Row) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    flattened(&content.items, Point::new(0.0, 0.0), &mut found);
    let mut points = Vec::new();
    for (at, item) in found {
        let mut add = |point: Point| points.push((at.x + point.x, at.y + point.y));
        match item {
            Item::Path { path, .. } | Item::Dashes { path, .. } => {
                for element in &path.elements {
                    match *element {
                        PathElement::MoveTo(to) | PathElement::LineTo(to) => add(to),
                        PathElement::QuadTo(control, to) => [control, to].into_iter().for_each(&mut add),
                        PathElement::CurveTo(first, second, to) => [first, second, to].into_iter().for_each(&mut add),
                        PathElement::Close => {}
                    }
                }
            }
            Item::Rect(rect, color) if *color == Color::BLACK => {
                add(Point::new(rect.x, rect.y));
                add(Point::new(rect.max_x(), rect.max_y()));
                add(Point::new(rect.x, rect.max_y()));
                add(Point::new(rect.max_x(), rect.y));
            }
            _ => {}
        }
    }
    points
}

fn sorted(mut points: Vec<(f64, f64)>) -> Vec<String> {
    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut points: Vec<String> = points.into_iter().map(|(x, y)| format!("{:.4} {:.4}", x + 0.0, y + 0.0)).collect();
    points.sort();
    points
}

#[test]
fn right_to_left_mirrors_the_phasor_angle() {
    let Some(fonts) = stix() else { return };
    for notation in ["phasorangle", "phasorangle box"] {
        let body = format!("<menclose notation='{notation}'><mfrac>{}{}</mfrac></menclose>", space(30.0, 14.0, 0xff0000), space(10.0, 8.0, 0x00ff00));
        let left = lay_out(&fonts, &math(&body));
        let right = lay_out(&fonts, &format!("<math dir='rtl'>{body}</math>"));
        assert_mirrored(&left.rows[0], &right.rows[0], &body);
        let mirrored = strokes(&left.rows[0]).into_iter().map(|(x, y)| (left.rows[0].width - x, y)).collect();
        assert_eq!(sorted(strokes(&right.rows[0])), sorted(mirrored), "{body}");
    }
}

/// The glyphs `content` draws, each with its place.
fn glyphs(content: &Row) -> Vec<String> {
    let mut found = Vec::new();
    flattened(&content.items, Point::new(0.0, 0.0), &mut found);
    let mut glyphs = Vec::new();
    for (at, item) in found {
        if let Item::Glyphs(run) = item {
            for (glyph, position) in run.glyphs.iter().zip(&run.positions) {
                // Without the sign of a zero.
                let round = |value: f64| (value * 1e4).round() / 1e4 + 0.0;
                glyphs.push(format!("{glyph} at {:.4} {:.4} size {:.4}", round(at.x + position.x), round(at.y + position.y), run.size));
            }
        }
    }
    glyphs.sort();
    glyphs
}

/// The runs of glyphs `content` draws, each with its place.
fn runs(content: &Row) -> Vec<(Point, GlyphRun)> {
    let mut found = Vec::new();
    flattened(&content.items, Point::new(0.0, 0.0), &mut found);
    found.into_iter().filter_map(|(at, item)| if let Item::Glyphs(run) = item { Some((at, run.clone())) } else { None }).collect()
}

/// A symbol with scripts or limits in every place: `@` is the symbol's element.
fn around(symbol: &str) -> Vec<String> {
    let [a, b, c, d] = [space(8.0, 6.0, 0x00ff00), space(14.0, 7.0, 0x0000ff), space(5.0, 5.0, 0xffff00), space(11.0, 4.0, 0x00ffff)];
    [
        format!("@{a}"),
        format!("<msub>@{a}</msub>{b}"),
        format!("<msubsup>@{a}{b}</msubsup>{c}"),
        format!("<munderover>@{a}{b}</munderover>{c}"),
        format!("<mover accent='true'>@{a}</mover>{c}"),
        format!("<mmultiscripts>@{a}{b}<mprescripts/>{c}{d}</mmultiscripts>"),
        format!("<msub><mrow>@</mrow>{a}</msub>{b}"),
    ]
    .iter()
    .map(|body| body.replace('@', symbol))
    .collect()
}

/// Symbols that Unicode has mirrored without a counterpart are drawn mirrored in right-to-left
/// text (3.1.5.2), and what is around them is where the mirror image of the left-to-right formula has it.
#[test]
fn right_to_left_mirrors_symbols_without_a_counterpart() {
    let Some(fonts) = stix() else { return };
    let symbols = [
        "<mo>∑</mo>",
        "<mo>∫</mo>",
        "<mo>∭</mo>",
        "<mo largeop='false'>∫</mo>",
        "<mo stretchy='true' minsize='5em'>∫</mo>",
        "<mo movablelimits='true'>∫</mo>",
        "<mo>≠</mo>",
        "<mi>∂</mi>",
    ];
    for symbol in symbols {
        for body in around(symbol) {
            for (left, right) in [("<math>", "<math dir='rtl'>"), ("<math display='block'>", "<math dir='rtl' display='block'>")] {
                let left = lay_out(&fonts, &format!("{left}{body}</math>")).rows.remove(0);
                let right = lay_out(&fonts, &format!("{right}{body}</math>")).rows.remove(0);
                assert_mirrored(&left, &right, &body);
                let (left_run, right_run) = (&runs(&left)[0], &runs(&right)[0]);
                assert_eq!(left_run.1.glyphs, right_run.1.glyphs, "{body}");
                assert!(right_run.1.reflection_width.is_some(), "{body}");
                near(right_run.0.x + right_run.1.ink.x, left.width - left_run.0.x - left_run.1.ink.max_x(), &body);
            }
        }
    }
}

/// What has a counterpart is that character, and what is not mirrored, or is in left-to-right text of its
/// own, is as it is in a left-to-right formula.
#[test]
fn right_to_left_reflects_nothing_else() {
    let Some(fonts) = stix() else { return };
    let the_run = |markup: &str| runs(&lay_out(&fonts, markup).rows[0]).remove(0).1;
    for body in ["<mo>(</mo>", "<mo>∈</mo>", "<mo>∕</mo>", "<mo>∏</mo>", "<mo>/</mo>", "<mi>x</mi>", "<mn>2</mn>", "<mo dir='ltr'>∑</mo>", "<mo dir='ltr'>∫</mo>"] {
        let (left, right) = (the_run(&math(body)), the_run(&format!("<math dir='rtl'>{body}</math>")));
        assert_eq!(right.reflection_width, None, "{body}");
        let has_counterpart = ["(", "∈", "∕"].iter().any(|symbol| body.contains(symbol));
        assert_eq!(left.glyphs != right.glyphs, has_counterpart, "{body}");
    }
    let counterpart = |left: &str, right: &str| assert_eq!(the_run(&format!("<math dir='rtl'>{left}</math>")).glyphs, the_run(&math(right)).glyphs);
    counterpart("<mo>∈</mo>", "<mo>∋</mo>");
    // A symbol with its own direction in a right-to-left formula keeps its slant, and so its limits' places.
    let limits = |attributes: &str| {
        let (a, b) = (space(8.0, 6.0, 0x00ff00), space(8.0, 7.0, 0x0000ff));
        let root = lay_out(&fonts, &format!("<math display='block' dir='rtl'><munderover><mo {attributes}>∫</mo>{a}{b}</munderover></math>")).rows.remove(0);
        the_box(&root, 0x0000ff).x - the_box(&root, 0x00ff00).x
    };
    assert!(limits("dir='ltr'") > 1.0);
    near(limits(""), -limits("dir='ltr'"), "the limits lean the other way");
}

/// STIX Two Math with an `rtlm` feature that has 𝑉 in place of ∫: slanted, and with no ink at the foot of
/// its left side for a subscript there to keep clear of, as in a real mirrored integral.
fn stix_with_a_mirrored_integral() -> Option<FontStack> {
    let mut data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Face::new(Arc::from(data.clone()), 0, &[]).ok()?;
    let (from, to) = (face.glyph('∫')?, face.glyph('𝑉')?);
    let mut table: Vec<u8> = Vec::new();
    let mut add = |values: &[u16]| table.extend(values.iter().flat_map(|value| value.to_be_bytes()));
    // The header, and the script DFLT with one feature.
    add(&[1, 0, 10, 30, 44, 1, 0x4446, 0x4C54, 8, 4, 0, 0, 0xFFFF, 1, 0]);
    // The feature, `rtlm`, with one lookup.
    add(&[1, 0x7274, 0x6C6D, 8, 0, 1, 0]);
    // The lookup: a single substitution, and its coverage.
    add(&[1, 4, 1, 0, 1, 8, 2, 8, 1, to, 1, 1, from]);
    let count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let record = (0..count).map(|index| 12 + 16 * index).find(|&record| &data[record..record + 4] == b"GSUB")?;
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let place = [data.len() as u32, table.len() as u32];
    data[record + 8..record + 12].copy_from_slice(&place[0].to_be_bytes());
    data[record + 12..record + 16].copy_from_slice(&place[1].to_be_bytes());
    data.extend(table);
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

/// A font's own glyph for right-to-left text is drawn rather than a reflection (Core 5.3.2). It leans the
/// other way, as what is around it shows: it stands as around the mirror image of the glyph.
#[test]
fn a_fonts_own_mirrored_glyph_leans_the_other_way() {
    let Some(fonts) = stix_with_a_mirrored_integral() else { return };
    let symbols = ["true", "false"].map(|large| format!("<mo largeop='{large}' stretchy='false' lspace='0' rspace='0'>∫</mo>"));
    // The font says where an accent goes on its own glyph, which here is no mirror image. Room on both
    // sides keeps its ink in the formula.
    let bodies = symbols.iter().flat_map(|symbol| around(symbol)).filter(|body| !body.contains("accent"));
    for body in bodies.map(|body| format!("<mspace width='1em'/>{body}<mspace width='1em'/>")) {
        for display in ["inline", "block"] {
            let left = lay_out(&fonts, &format!("<math display='{display}'>{}</math>", body.replace('∫', "𝑉"))).rows.remove(0);
            let right = lay_out(&fonts, &format!("<math display='{display}' dir='rtl'>{body}</math>")).rows.remove(0);
            assert_mirrored(&left, &right, &body);
            let (left_run, right_run) = (&runs(&left)[0].1, &runs(&right)[0].1);
            assert_eq!(left_run.glyphs, right_run.glyphs, "{body}");
            assert_eq!(right_run.reflection_width, None, "{body}");
        }
    }
}

/// The fences of `mfenced` are mirrored in a right-to-left formula (3.3.8.2), so that around
/// content as wide on both sides, `[` and `}` draw as `{` and `]` do left to right.
#[test]
fn right_to_left_mirrors_stretched_fences_around_a_table() {
    let Some(fonts) = stix() else { return };
    let cell = |color| format!("<mtr><mtd>{}</mtd></mtr>", space(20.0, 30.0, color));
    let table = format!("<mtable>{}{}</mtable>", cell(0xff0000), cell(0x00ff00));
    for (open, close, mirrored_open, mirrored_close) in [("(", ")", "(", ")"), ("[", "}", "{", "]"), ("⟨", "|", "|", "⟩")] {
        let fenced = |dir: &str, open: &str, close: &str| {
            lay_out(&fonts, &block(&format!("<mstyle dir='{dir}'><mfenced open='{open}' close='{close}'>{table}</mfenced></mstyle>")))
        };
        let right = fenced("rtl", open, close);
        let left = fenced("ltr", mirrored_open, mirrored_close);
        assert_eq!(glyphs(&right.rows[0]), glyphs(&left.rows[0]), "{open} {close}");
        assert_eq!(format!("{:.6?}", boxes(&right.rows[0])), format!("{:.6?}", boxes(&left.rows[0])), "{open} {close}");
        near(right.rows[0].width, left.rows[0].width, "width");
        // The fences are stretched: larger than around one short row.
        let short = lay_out(&fonts, &block(&format!("<mfenced open='{open}' close='{close}'>{}</mfenced>", space(20.0, 5.0, 0xff0000))));
        assert!(right.rows[0].height() > 2.0 * short.rows[0].height(), "{open}");
    }
}

/// `mpadded`'s `lspace` is the leading space (3.3.6.3): on the right in a right-to-left formula.
#[test]
fn right_to_left_padding_leads_from_the_right() {
    let Some(fonts) = stix() else { return };
    for (lspace, expected) in [("8px", 8.0), ("-3px", -3.0)] {
        let body = format!("{}<mpadded lspace='{lspace}' width='+20px'>{}</mpadded>", space(5.0, 5.0, 0x00ff00), space(10.0, 10.0, 0xff0000));
        let formula = lay_out(&fonts, &format!("<math dir='rtl'>{body}</math>"));
        near(formula.rows[0].width, 35.0, "width");
        // The padded box ends where the first space begins.
        near(the_box(&formula.rows[0], 0x00ff00).x, 30.0, "first");
        near(30.0 - the_box(&formula.rows[0], 0xff0000).max_x(), expected, lspace);
    }
}

// `mstyle` within `mstyle`: the nearest sets the value, and an element's own attribute wins
// (3.3.4). The attributes that are defaults of elements are tested in `defaults.rs`; these
// are the ones every element inherits.

#[test]
fn the_nearest_value_of_an_inherited_attribute_wins() {
    let Some(fonts) = stix() else { return };
    let token = |attributes: &str| format!("<mi {attributes}>x</mi>");
    for (name, outer, inner, own) in [
        ("mathcolor", "red", "blue", "#00ff00"),
        ("mathsize", "30px", "12px", "17px"),
        ("mathvariant", "bold", "fraktur", "normal"),
    ] {
        let (set_outer, set_inner, set_own) = (format!("{name}='{outer}'"), format!("{name}='{inner}'"), format!("{name}='{own}'"));
        let nested = math(&format!(
            "<mstyle {set_outer}><mstyle {set_inner}>{}<mrow>{}</mrow></mstyle>{}</mstyle>{}",
            token(&set_own),
            token(""),
            token(""),
            token("")
        ));
        let spelled = math(&format!("{}{}{}{}", token(&set_own), token(&set_inner), token(&set_outer), token("")));
        assert_eq!(drawn(&fonts, &nested), drawn(&fonts, &spelled), "{name}");
    }
}

#[test]
fn the_nearest_direction_wins() {
    let Some(fonts) = stix() else { return };
    let pair = |colors: [u32; 2]| format!("{}{}", space(10.0, 10.0, colors[0]), space(10.0, 10.0, colors[1]));
    let formula = lay_out(
        &fonts,
        &math(&format!(
            "<mstyle dir='rtl'><mstyle dir='ltr'><mrow dir='rtl'>{}</mrow>{}</mstyle>{}</mstyle>",
            pair([1, 2]),
            pair([3, 4]),
            pair([5, 6])
        )),
    );
    let x = |color| the_box(&formula.rows[0], color).x;
    // Outermost, right to left: 6, 5, then the left-to-right style, holding 2, 1, 3, 4.
    let order: Vec<f64> = [6, 5, 2, 1, 3, 4].into_iter().map(x).collect();
    assert_eq!(order, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
}

/// The size of an `em` in the box of `color`, one `em` wide.
fn em_at(formula: &DisplayList, color: u32) -> f64 {
    the_box(&formula.rows[0], color).width
}

fn em(color: u32) -> String {
    format!("<mspace width='1em' height='1px' mathbackground='#{color:06x}'/>")
}

/// Sets the sizes of script levels to halves, with next to no minimum, so that they are what the
/// attributes give (3.3.4.2) rather than the font's percentages.
const HALVES: &str = "scriptsizemultiplier='0.5' scriptminsize='1px'";

/// The size at a script level under `HALVES`: each level multiplies by the multiplier (3.1.6).
fn size_at(base: f64, level: i32) -> f64 {
    base * 0.5_f64.powi(level)
}

/// Signed values of `scriptlevel` add to the inherited level and unsigned ones set it (3.3.4.2).
#[test]
fn nested_script_levels_add_and_set() {
    let Some(fonts) = stix() else { return };
    for (levels, expected) in [
        (&["+1", "+1"][..], 2),
        (&["+2", "-1"], 1),
        (&["+2", "1"], 1),
        (&["2", "+1"], 3),
        (&["3", "0"], 0),
        (&["+1", "+1", "-2"], 0),
        (&["-1", "-1"], -2),
        (&["+1", ""], 1),
    ] {
        let open: String = levels.iter().map(|level| format!("<mstyle scriptlevel='{level}'>")).collect();
        let markup = format!("<math {HALVES}>{open}{}{}</math>", em(0xff0000), "</mstyle>".repeat(levels.len()));
        near(em_at(&lay_out_at(&fonts, 100.0, &markup), 0xff0000), size_at(100.0, expected), &markup);
    }
}

/// The nearest `scriptsizemultiplier` and `scriptminsize` are those of the levels set within it,
/// and on one `mstyle` they apply before `scriptlevel`, and `mathsize` after it (3.3.4.2).
/// `scriptminsize` does not limit `mathsize`.
#[test]
fn nested_script_size_attributes() {
    let Some(fonts) = stix() else { return };
    for (open, expected) in [
        ("<mstyle scriptminsize='1px' scriptsizemultiplier='0.5'><mstyle scriptsizemultiplier='0.9'><mstyle scriptlevel='+1'>", 90.0),
        ("<mstyle scriptminsize='1px' scriptsizemultiplier='0.9'><mstyle scriptlevel='+1' scriptsizemultiplier='0.5'><mstyle>", 50.0),
        ("<mstyle scriptsizemultiplier='0.5' scriptminsize='60px'><mstyle scriptminsize='20px'><mstyle scriptlevel='+2'>", 25.0),
        ("<mstyle scriptsizemultiplier='0.5' scriptminsize='20px'><mstyle scriptlevel='+2' scriptminsize='60px'><mstyle>", 60.0),
        ("<mstyle scriptlevel='+2' mathsize='40px'><mstyle><mstyle>", 40.0),
        ("<mstyle scriptminsize='1px' mathsize='40px'><mstyle scriptlevel='+1' scriptsizemultiplier='0.5'><mstyle>", 20.0),
        ("<mstyle mathsize='4px'><mstyle><mstyle>", 4.0),
    ] {
        let markup = math(&format!("{open}{}</mstyle></mstyle></mstyle>", em(0xff0000)));
        near(em_at(&lay_out_at(&fonts, 100.0, &markup), 0xff0000), expected, &markup);
    }
}

/// Asserts the size at `@` in each formula: its font size, the attributes of `math`, its content
/// and the size expected.
fn sizes_are(cases: &[(f64, &str, &str, f64)]) {
    let Some(fonts) = stix() else { return };
    for (size, attributes, body, expected) in cases {
        let markup = format!("<math {attributes}>{}</math>", body.replace('@', &em(0xff0000)));
        near(em_at(&lay_out_at(&fonts, *size, &markup), 0xff0000), *expected, &format!("{size}: {markup}"));
    }
}

const ONE: &str = "<msup><mi>x</mi>@</msup>";
const TWO: &str = "<msup><mi>x</mi><msup><mi>y</mi>@</msup></msup>";

/// Without the attributes, scripts keep 0.6 of the formula's size and at least 8 points. A
/// `scriptsizemultiplier` lets them go down to 8 points, and a `scriptminsize` decides alone.
#[test]
fn a_script_size_multiplier_lowers_the_least_size() {
    sizes_are(&[
        (40.0, "", ONE, 28.0),
        (40.0, "", TWO, 24.0),
        (12.0, "", TWO, 8.0),
        (20.0, "scriptsizemultiplier='0.4'", ONE, 8.0),
        (40.0, "scriptsizemultiplier='0.4'", ONE, 16.0),
        (40.0, "scriptsizemultiplier='0.4'", TWO, 8.0),
        (40.0, "scriptsizemultiplier='0.5'", TWO, 10.0),
        (40.0, "scriptsizemultiplier='0.71'", TWO, 40.0 * 0.71 * 0.71),
        (40.0, "scriptsizemultiplier='0.9'", TWO, 40.0 * 0.81),
        (40.0, "scriptsizemultiplier='0.9'", "<mstyle scriptlevel='5'>@</mstyle>", 40.0 * 0.9_f64.powi(5)),
        (20.0, "scriptsizemultiplier='0.4' scriptminsize='14px'", ONE, 14.0),
        (20.0, "scriptsizemultiplier='0.4' scriptminsize='2px'", TWO, 3.2),
        (20.0, "scriptminsize='14px'", "<mstyle scriptsizemultiplier='0.4'><msup><mi>x</mi>@</msup></mstyle>", 14.0),
        (20.0, "scriptsizemultiplier='0.4'", "<mstyle scriptminsize='14px'><msup><mi>x</mi>@</msup></mstyle>", 14.0),
    ]);
}

/// A multiplier that is invalid, or on an element that does not take it, is not one that is given.
#[test]
fn a_script_size_multiplier_that_is_not_used_leaves_the_least_size() {
    for value in ["", "x", "0", "-1", "0.1", "10.5", "nan", "inf"] {
        let attribute = format!("scriptsizemultiplier='{value}'");
        sizes_are(&[
            (40.0, &attribute, TWO, 24.0),
            (40.0, "", &format!("<mstack><mscarries {attribute}><mscarry>@</mscarry></mscarries><mn>1</mn></mstack>"), 24.0),
            (40.0, "scriptsizemultiplier='0.5'", &format!("<mstyle {attribute}>{TWO}</mstyle>"), 10.0),
        ]);
    }
    sizes_are(&[
        (40.0, "", &format!("<mrow scriptsizemultiplier='0.4'>{TWO}</mrow>"), 24.0),
        (40.0, "", &format!("<mrow><mstyle scriptsizemultiplier='0.4'><mi>a</mi></mstyle>{TWO}</mrow>"), 24.0),
        (20.0, "scriptsizemultiplier='0.4' scriptminsize='x'", ONE, 8.0),
    ]);
}

/// Text that is already smaller than the least size does not grow in scripts.
#[test]
fn scripts_of_small_text_are_no_larger_than_their_base() {
    for attributes in ["", "scriptsizemultiplier='0.4'", "scriptsizemultiplier='0.9'"] {
        sizes_are(&[
            (6.0, attributes, ONE, 6.0),
            (6.0, attributes, TWO, 6.0),
            (20.0, attributes, &format!("<mstyle mathsize='4px'>{TWO}</mstyle>"), 4.0),
        ]);
    }
}

/// A multiplier applies to the script levels within its element, from the size drawn there, and
/// coming back up a level never shrinks text.
#[test]
fn a_script_size_multiplier_within_scripts() {
    let within = |level: i32, multiplier: &str, inner: &str| {
        format!("<mstyle scriptlevel='{level}'><mstyle scriptsizemultiplier='{multiplier}'>{inner}</mstyle></mstyle>")
    };
    sizes_are(&[
        (40.0, "", &within(2, "0.5", "@"), 24.0),
        (40.0, "", &within(2, "0.5", ONE), 12.0),
        (40.0, "", &within(2, "0.9", ONE), 24.0 * 0.9),
        (40.0, "", &within(4, "0.9", ONE), 24.0 * 0.9),
        (40.0, "", &within(4, "0.9", TWO), 24.0 * 0.81),
        (40.0, "", &within(4, "0.9", "<mstyle scriptlevel='+1'><mstyle scriptlevel='-1'>@</mstyle></mstyle>"), 24.0 * 0.9),
        (40.0, "scriptsizemultiplier='0.4'", "<mstyle scriptlevel='3'><mstyle scriptlevel='0'>@</mstyle></mstyle>", 40.0),
        (40.0, "scriptsizemultiplier='0.4'", "<mstyle scriptlevel='3'><mstyle scriptlevel='-2'>@</mstyle></mstyle>", 16.0),
    ]);
}

/// Carries are at 0.6 of the size, which is not a multiplier that is given, unless they have a
/// `scriptsizemultiplier` or inherit one.
#[test]
fn carries_take_a_script_size_multiplier() {
    let carry = |attributes: &str, content: &str| {
        format!("<mstack><mscarries {attributes}><mscarry>{content}</mscarry></mscarries><mn>1</mn></mstack>")
    };
    sizes_are(&[
        (20.0, "", &carry("", "@"), 12.0),
        (40.0, "", &carry("", ONE), 24.0),
        (20.0, "", &carry("scriptsizemultiplier='0.4'", "@"), 8.0),
        (40.0, "", &carry("scriptsizemultiplier='0.4'", "@"), 16.0),
        (40.0, "", &carry("scriptsizemultiplier='0.5'", ONE), 10.0),
        (40.0, "scriptsizemultiplier='0.4'", &carry("", "@"), 16.0),
        (40.0, "scriptsizemultiplier='0.4'", &carry("scriptsizemultiplier='0.8'", "@"), 32.0),
        (40.0, "scriptminsize='30px'", &carry("scriptsizemultiplier='0.4'", "@"), 30.0),
    ]);
}

// `displaystyle` and `scriptlevel` through fractions, roots, scripts, limits and tables. A probe
// shows both: an `em` for the level, and a fraction, whose numerator stays at the level only in
// display style (3.3.2.1).

fn probe() -> String {
    format!("<mrow>{}<mfrac>{}<mn>1</mn></mfrac></mrow>", em(0xff0000), em(0x00ff00))
}

/// A formula with `@` where the probe goes, and the script level and display style it has there in
/// a formula in display style.
const PLACES: &[(&str, i32, bool)] = &[
    ("@", 0, true),
    // 3.3.2.1: a fraction's parts.
    ("<mfrac>@<mn>2</mn></mfrac>", 0, false),
    ("<mfrac><mfrac><mn>2</mn>@</mfrac><mn>2</mn></mfrac>", 1, false),
    // 3.3.3.1: a root's base and index.
    ("<msqrt>@</msqrt>", 0, true),
    ("<mroot>@<mn>3</mn></mroot>", 0, true),
    ("<mroot><mn>2</mn>@</mroot>", 2, false),
    // 3.4.1.1, 3.4.2.1, 3.4.3.1 and 3.4.7.2: scripts, and prescripts.
    ("<msup>@<mn>2</mn></msup>", 0, true),
    ("<msup><mn>2</mn>@</msup>", 1, false),
    ("<msub><mn>2</mn>@</msub>", 1, false),
    ("<msubsup><mn>2</mn><mn>3</mn>@</msubsup>", 1, false),
    ("<mmultiscripts>@<mn>2</mn><mn>3</mn></mmultiscripts>", 0, true),
    ("<mmultiscripts><mn>2</mn><mprescripts/><none/>@</mmultiscripts>", 1, false),
    ("<msup><mn>2</mn><msup><mn>2</mn>@</msup></msup>", 2, false),
    ("<msup><mn>2</mn><mfrac>@<mn>2</mn></mfrac></msup>", 2, false),
    ("<mfrac><msup><mn>2</mn>@</msup><mn>2</mn></mfrac>", 1, false),
    ("<msup><mn>2</mn><msqrt>@</msqrt></msup>", 1, false),
    // 3.4.4.1, 3.4.5.1 and 3.4.6.1: under- and overscripts, which keep the level as accents.
    ("<munder><mn>2</mn>@</munder>", 1, false),
    ("<munder accentunder='true'><mn>2</mn>@</munder>", 0, false),
    ("<mover><mn>2</mn>@</mover>", 1, false),
    ("<mover accent='true'><mn>2</mn>@</mover>", 0, false),
    ("<munderover accent='true'><mn>2</mn>@<mn>3</mn></munderover>", 1, false),
    ("<munderover accent='true'><mn>2</mn><mn>3</mn>@</munderover>", 0, false),
    // 3.5.1.2: a table's cells, at the table's level.
    ("<mtable><mtr><mtd>@</mtd></mtr></mtable>", 0, false),
    ("<mtable displaystyle='true'><mtr><mtd>@</mtd></mtr></mtable>", 0, true),
    ("<msup><mn>2</mn><mtable><mtr><mtd>@</mtd></mtr></mtable></msup>", 1, false),
    ("<msup><mn>2</mn><mtable displaystyle='true'><mtr><mtd>@</mtd></mtr></mtable></msup>", 1, true),
    ("<mtable displaystyle='true'><mtr><mtd><mfrac>@<mn>2</mn></mfrac></mtd></mtr></mtable>", 0, false),
    ("<mtable displaystyle='true'><mtr><mtd><mtable><mtr><mtd>@</mtd></mtr></mtable></mtd></mtr></mtable>", 0, false),
    // 3.3.4: `mstyle` sets either where it is.
    ("<msup><mn>2</mn><mstyle displaystyle='true'>@</mstyle></msup>", 1, true),
    ("<msup><mn>2</mn><mstyle scriptlevel='-1'>@</mstyle></msup>", 0, false),
    ("<mfrac><mstyle displaystyle='true'>@</mstyle><mn>2</mn></mfrac>", 0, true),
    ("<mstyle displaystyle='false'><mfrac>@<mn>2</mn></mfrac></mstyle>", 1, false),
    ("<mstyle displaystyle='false'><mstyle displaystyle='true'>@</mstyle></mstyle>", 0, true),
    ("<mtable><mtr><mtd><mstyle displaystyle='true'>@</mstyle></mtd></mtr></mtable>", 0, true),
    ("<mstyle scriptlevel='+1'><mroot><mn>2</mn>@</mroot></mstyle>", 3, false),
];

#[test]
fn display_style_and_script_level_pass_through_schemata() {
    let Some(fonts) = stix() else { return };
    for &(place, level, display) in PLACES {
        let markup = format!("<math display='block' {HALVES}>{}</math>", place.replace('@', &probe()));
        let formula = lay_out_at(&fonts, 100.0, &markup);
        near(em_at(&formula, 0xff0000), size_at(100.0, level), &format!("level: {place}"));
        let numerator = if display { level } else { level + 1 };
        near(em_at(&formula, 0x00ff00), size_at(100.0, numerator), &format!("display style: {place}"));
    }
}

/// Movable limits are scripts wherever display style is false (3.4.4.1, 3.4.6.1), whatever kind of
/// embellished operator the base is.
#[test]
fn movable_limits_follow_the_display_style_of_their_place() {
    let Some(fonts) = stix() else { return };
    let place = |place: &str, limits: &str| block(&place.replace('@', limits));
    for base in ["<mo>∑</mo>", "<mstyle><mo>∑</mo></mstyle>", "<mrow><mo>∑</mo><mspace/></mrow>", "<mpadded><mo>∑</mo></mpadded>"] {
        let limits = format!("<munderover>{base}<mi>i</mi><mi>n</mi></munderover>");
        let scripts = format!("<msubsup>{base}<mi>i</mi><mi>n</mi></msubsup>");
        for where_ in [
            "<mfrac>@<mn>2</mn></mfrac>",
            "<mtable><mtr><mtd>@</mtd></mtr></mtable>",
            "<msup><mn>2</mn>@</msup>",
            "<mstyle displaystyle='false'>@</mstyle>",
        ] {
            assert_eq!(drawn(&fonts, &place(where_, &limits)), drawn(&fonts, &place(where_, &scripts)), "{base} {where_}");
        }
        for where_ in ["@", "<msqrt>@</msqrt>", "<mtable displaystyle='true'><mtr><mtd>@</mtd></mtr></mtable>", "<mfrac><mstyle displaystyle='true'>@</mstyle><mn>2</mn></mfrac>"] {
            assert_ne!(drawn(&fonts, &place(where_, &limits)), drawn(&fonts, &place(where_, &scripts)), "{base} {where_}");
        }
    }
}

// Embellished operators (3.2.5.7.3): an `mo`, or what has one as its core.

/// Ways of embellishing `@` that draw nothing of their own.
const TRANSPARENT: &[&str] = &[
    "<mrow>@</mrow>",
    "<mstyle>@</mstyle>",
    "<mpadded>@</mpadded>",
    "<mrow><mspace/>@<mtext></mtext></mrow>",
    "<semantics>@<annotation>a</annotation></semantics>",
    "<maction actiontype='toggle'>@</maction>",
    "<mstyle><mpadded><mrow>@<mspace/></mrow></mpadded></mstyle>",
];

/// The core of an embellished operator is stretched as it would be alone (3.2.5.8), among what is
/// beside it, in a table cell, and under or over a base (3.2.5.8.2, 3.2.5.8.3).
#[test]
fn embellished_operators_stretch_as_their_core_does() {
    let Some(fonts) = stix() else { return };
    let tall = "<mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac>";
    let wide = space(120.0, 5.0, 0xff0000);
    for (place, core) in [
        (format!("<mrow>@{tall}<mi>x</mi></mrow>"), "<mo>(</mo>"),
        (format!("<mrow><mi>x</mi>{tall}@</mrow>"), "<mo>}</mo>"),
        (format!("<mtable><mtr><mtd>@</mtd><mtd>{tall}</mtd></mtr></mtable>"), "<mo>|</mo>"),
        (format!("<mover>@{wide}</mover>"), "<mo>→</mo>"),
        (format!("<mover>{wide}@</mover>"), "<mo>→</mo>"),
        (format!("<munder>{wide}@</munder>"), "<mo>⏟</mo>"),
        (format!("<munderover><mi>x</mi>@{wide}</munderover>"), "<mo>←</mo>"),
    ] {
        let bare = drawn(&fonts, &block(&place.replace('@', core)));
        // The operator is stretched: it draws unlike one that does not stretch.
        let fixed = core.replace("<mo>", "<mo stretchy='false'>");
        assert_ne!(drawn(&fonts, &block(&place.replace('@', &fixed))), bare, "{place}");
        for wrapper in TRANSPARENT {
            // Space-like neighbors stand on the baseline, so a row with them is as tall as from
            // there to an operator above or below it: under and over a base, that moves it.
            if wrapper.contains("<mspace/>") && (place.starts_with("<mover") || place.starts_with("<munder")) {
                continue;
            }
            let wrapped = wrapper.replace('@', core);
            assert_eq!(drawn(&fonts, &block(&place.replace('@', &wrapped))), bare, "{wrapper} in {place}");
        }
    }
}

/// An `mphantom` of a fence is stretched, and takes its room without drawing (3.3.7.1).
#[test]
fn a_phantom_fence_takes_the_room_of_the_stretched_one() {
    let Some(fonts) = stix() else { return };
    let tall = format!("<mfrac>{}{}</mfrac>", space(20.0, 40.0, 0xff0000), space(20.0, 40.0, 0x00ff00));
    let visible = lay_out(&fonts, &block(&format!("<mrow><mo>(</mo>{tall}<mo>)</mo></mrow>")));
    let hidden = lay_out(&fonts, &block(&format!("<mrow><mphantom><mo>(</mo></mphantom>{tall}<mo>)</mo></mrow>")));
    assert_eq!(boxes(&hidden.rows[0]), boxes(&visible.rows[0]));
    for (hidden, visible) in [(hidden.rows[0].width, visible.rows[0].width), (hidden.rows[0].ascent, visible.rows[0].ascent), (hidden.rows[0].descent, visible.rows[0].descent)] {
        near(hidden, visible, "extent");
    }
    // One of the two fences is drawn.
    let (hidden, visible) = (glyphs(&hidden.rows[0]), glyphs(&visible.rows[0]));
    assert_eq!(2 * hidden.len(), visible.len());
    assert!(hidden.iter().all(|glyph| visible.contains(glyph)));
}

/// The scripted fence stretches to what is beside the script element (3.2.5.8).
#[test]
fn a_scripted_fence_takes_the_glyph_of_the_bare_one() {
    let Some(fonts) = stix() else { return };
    let tall = format!("<mfrac>{}{}</mfrac>", space(20.0, 40.0, 0xff0000), space(20.0, 40.0, 0x00ff00));
    let script = space(4.0, 4.0, 0x0000ff);
    // The fence's glyphs and their sizes, without their places.
    let fence = |markup: &str| {
        let mut found: Vec<String> = glyphs(&lay_out(&fonts, &block(markup)).rows[0])
            .into_iter()
            .map(|glyph| format!("{} {}", glyph.split(' ').next().unwrap(), glyph.rsplit(' ').next().unwrap()))
            .collect();
        found.sort();
        found
    };
    let bare = fence(&format!("<mrow>{tall}<mo>)</mo></mrow>"));
    for wrapper in [
        "<msup>@#</msup>",
        "<msub>@#</msub>",
        "<msubsup>@##</msubsup>",
        "<mmultiscripts>@##</mmultiscripts>",
        "<mstyle><msup>@#</msup></mstyle>",
        "<mpadded><msub><mrow>@<mspace/></mrow>#</msub></mpadded>",
    ] {
        let embellished = wrapper.replace('@', "<mo>)</mo>").replace('#', &script);
        assert_eq!(fence(&format!("<mrow>{tall}{embellished}</mrow>")), bare, "{wrapper}");
    }
}

/// Embellished operators with `@` in the start tag of the core, and `#` for the rest of their
/// parts.
const EMBELLISHED: &[&str] = &[
    "<msub><mo @>+</mo>#</msub>",
    "<msup><mo @>+</mo>#</msup>",
    "<msubsup><mo @>+</mo>##</msubsup>",
    "<mmultiscripts><mo @>+</mo>##</mmultiscripts>",
    "<mfrac><mo @>+</mo>#</mfrac>",
    "<munder><mo @>+</mo>#</munder>",
    "<mover><mo @>+</mo>#</mover>",
    "<munderover><mo @>+</mo>##</munderover>",
    "<semantics><mo @>+</mo><annotation>a</annotation></semantics>",
    "<mstyle><msup><mo @>+</mo>#</msup></mstyle>",
    "<mpadded><mo @>+</mo></mpadded>",
    "<mphantom><mo @>+</mo></mphantom>",
    "<msup><msub><mo @>+</mo>#</msub>#</msup>",
    "<mrow><mspace/><msub><mo @>+</mo>#</msub></mrow>",
    "<msup><mstyle><mo @>+</mo></mstyle>#</msup>",
    "<msub><mrow><mo @>+</mo><mspace/></mrow>#</msub>",
    "<mmultiscripts><mpadded><mo @>+</mo></mpadded>##<mprescripts/>##</mmultiscripts>",
    "<mover><mrow><mo @>+</mo></mrow>#</mover>",
    "<mfrac><mstyle><mo @>+</mo></mstyle>#</mfrac>",
    "<mpadded width='60px' lspace='5px'><mo @>+</mo></mpadded>",
    "<msup><mpadded width='60px'><msub><mstyle><mo @>+</mo></mstyle>#</msub></mpadded>#</msup>",
];

/// The space of an embellished infix operator is around the whole of it (3.2.5.7.3, 3.2.5.7.5):
/// `+`'s `mediummathspace`, 4/18 em, or what its core says, and none within. The formulas are in
/// display style, so that the numerator of a fraction is at the size of what is around it.
#[test]
fn an_embellished_operators_space_is_around_the_whole() {
    let Some(fonts) = stix() else { return };
    let (a, b, part) = (space(10.0, 10.0, 0xff0000), space(7.0, 7.0, 0x00ff00), space(30.0, 4.0, 0x0000ff));
    for wrapper in EMBELLISHED {
        let found = |attributes: &str| {
            let core = wrapper.replace('@', attributes).replace('#', &part);
            let formula = lay_out(&fonts, &block(&format!("{a}{core}{b}")));
            let parts: Vec<f64> = boxes(&formula.rows[0]).into_iter().filter(|(color, _)| *color == 0xff).map(|(_, part)| part.x).collect();
            (parts, the_box(&formula.rows[0], 0x00ff00).x, formula.rows[0].width)
        };
        let (tight_parts, tight_after, tight_width) = found("lspace='0' rspace='0'");
        for (attributes, before, after) in [("", 40.0 / 9.0, 40.0 / 9.0), ("lspace='1em' rspace='3px'", 20.0, 3.0)] {
            let (parts, following, width) = found(attributes);
            near(following - tight_after, before + after, wrapper);
            near(width - tight_width, before + after, wrapper);
            for (part, tight) in parts.iter().zip(&tight_parts) {
                near(part - tight, before, wrapper);
            }
        }
    }
}

/// An operator in a numerator is the core of the fraction (3.2.5.7.3), which is spaced in its row by the
/// core's dictionary entry (3.2.5.7.5), at the core's size, though an inline fraction's numerator is a script level
/// smaller. A fraction in a script takes no space, as no operator there does.
#[test]
fn a_fraction_with_an_operator_for_numerator_is_spaced_as_an_operator() {
    let Some(fonts) = stix() else { return };
    let (a, b) = (space(10.0, 10.0, 0xff0000), space(7.0, 7.0, 0x00ff00));
    let after = |formula: &str, attributes: &str| the_box(&lay_out(&fonts, &formula.replace('@', attributes)).rows[0], 0x00ff00).x;
    let added = |formula: &str| after(formula, "") - after(formula, "lspace='0' rspace='0'");
    let full = 2.0 * 4.0 / 18.0 * 20.0;
    // STIX Two Math's script size, and the smallest that layout makes a script at 20 points.
    let (small, smallest) = (0.7 * full, 0.6 * full);
    for (core, inline) in [
        ("<mfrac><mo @>+</mo><mn>2</mn></mfrac>", small),
        ("<mfrac bevelled='true'><mo @>+</mo><mn>2</mn></mfrac>", small),
        ("<mfrac><msup><mstyle><mo @>+</mo></mstyle><mn>2</mn></msup><mn>2</mn></mfrac>", small),
        ("<msub><mfrac><mo @>+</mo><mn>2</mn></mfrac><mn>2</mn></msub>", small),
        ("<mfrac><mfrac><mo @>+</mo><mn>2</mn></mfrac><mn>2</mn></mfrac>", smallest),
        ("<mstyle displaystyle='true'><mfrac><mo @>+</mo><mn>2</mn></mfrac></mstyle>", full),
    ] {
        for (a, b) in [(a.clone(), b.clone()), (format!("<mi>x</mi>{a}"), format!("{b}<mi>x</mi>"))] {
            near(added(&math(&format!("{a}{core}{b}"))), inline, core);
            near(added(&math(&format!("<msup><mn>2</mn><mrow>{a}{core}{b}</mrow></msup>"))), 0.0, core);
        }
    }
    let core = "<mfrac><mo @>+</mo><mn>2</mn></mfrac>";
    near(added(&block(&format!("{a}{core}{b}"))), full, "display");
    // A sign before an operand has no space, nor has one after another operator.
    near(added(&math(&format!("{core}{b}<mi>x</mi>"))), 0.0, "prefix");
    near(added(&math(&format!("<mi>x</mi><mo>=</mo>{core}{b}<mi>x</mi>"))), 0.0, "after a relation");
}

/// Text is an operand to the operator beside it: a word equation has its spaces within, wherever it is.
#[test]
fn a_word_equation_keeps_its_spaces_within() {
    let Some(fonts) = stix() else { return };
    let (before, after) = (space(10.0, 10.0, 0xff0000), space(7.0, 7.0, 0x00ff00));
    let equation = |attributes: &str| format!("<mrow>{before}<mtext>a</mtext><mo {attributes}>=</mo><mtext>b</mtext>{after}</mrow>");
    for place in ["@", "<mi>x</mi>@", "<msup>@<mn>2</mn></msup>", "<mi>x</mi><msub>@<mn>2</mn></msub>", "<mfrac>@<mn>2</mn></mfrac>", "<munder>@<mn>2</mn></munder>", "<mpadded lspace='1px'>@</mpadded>"] {
        let across = |attributes: &str| {
            let root = lay_out(&fonts, &block(&place.replace('@', &equation(attributes)))).rows.remove(0);
            the_box(&root, 0x00ff00).x - the_box(&root, 0xff0000).x
        };
        // `thickmathspace` on each side, 5/18 em.
        near(across("") - across("lspace='0' rspace='0'"), 100.0 / 9.0, place);
    }
}

/// The form is that of the whole embellished operator's place, and space-like neighbors are not
/// counted (3.2.5.7.2, 3.2.7.4): an `mphantom` is space-like only when what is in it is.
#[test]
fn space_like_neighbors_do_not_change_an_embellished_operators_form() {
    let Some(fonts) = stix() else { return };
    let row = |before: &str, wrapper: &str, form: &str| {
        let core = wrapper.replace('@', form).replace('#', "<mn>2</mn>");
        drawn(&fonts, &block(&format!("<mrow>{before}{core}<mi>b</mi></mrow>")))
    };
    let space_like = [
        "<mspace/>",
        "<mtext></mtext>",
        "<mstyle><mspace/></mstyle>",
        "<mphantom><mtext></mtext></mphantom>",
        "<mpadded><mspace/></mpadded>",
        "<mrow><mspace/><mtext></mtext></mrow>",
        "<maction actiontype='toggle'><mspace/></maction>",
    ];
    // `-` is a prefix operator here, with other spacing than as an infix one.
    for wrapper in EMBELLISHED {
        let wrapper = wrapper.replace(">+<", ">−<");
        for before in space_like {
            assert_eq!(row(before, &wrapper, ""), row(before, &wrapper, "form='prefix'"), "{before} {wrapper}");
        }
        let phantom = "<mphantom><mn>1</mn></mphantom>";
        assert_eq!(row(phantom, &wrapper, ""), row(phantom, &wrapper, "form='infix'"), "{wrapper}");
        assert_ne!(row(phantom, &wrapper, ""), row(phantom, &wrapper, "form='prefix'"), "{wrapper}");
    }
}

/// An embellished operator is an accent, or movable, as its core is (3.4.4.2, 3.4.5.2).
#[test]
fn accents_come_from_the_core_of_an_embellished_script() {
    let Some(fonts) = stix() else { return };
    for (element, attribute, core) in [("mover", "accent", "<mo @>^</mo>"), ("munder", "accentunder", "<mo @>^</mo>")] {
        for wrapper in TRANSPARENT {
            for value in ["true", "false"] {
                let script = wrapper.replace('@', &core.replace('@', &format!("accent='{value}'")));
                let plain = wrapper.replace('@', &core.replace('@', ""));
                let from_core = drawn(&fonts, &block(&format!("<{element}><mi>x</mi>{script}</{element}>")));
                let from_element = drawn(&fonts, &block(&format!("<{element} {attribute}='{value}'><mi>x</mi>{plain}</{element}>")));
                assert_eq!(from_core, from_element, "{element} {value} {wrapper}");
            }
        }
    }
}

// Negative lengths beside scripts and in tables.

/// A decrement of `width`, `height` or `depth` below zero gives zero (3.3.6.2), and `width` is
/// what the following content is placed by (3.3.6.3): a script of the padded box stands there.
#[test]
fn a_script_follows_the_width_its_padded_base_gives() {
    let Some(fonts) = stix() else { return };
    let (content, script) = (space(10.0, 10.0, 0xff0000), space(4.0, 4.0, 0x0000ff));
    for (width, expected) in [("-4px", 6.0), ("-50%", 5.0), ("-30px", 0.0), ("-300%", 0.0), ("0", 0.0)] {
        for element in ["msup", "msub"] {
            let formula = lay_out(&fonts, &math(&format!("<{element}><mpadded width='{width}'>{content}</mpadded>{script}</{element}>")));
            near(the_box(&formula.rows[0], 0x0000ff).x, expected, &format!("{element} {width}"));
            near(the_box(&formula.rows[0], 0xff0000).x, 0.0, width);
        }
    }
}

/// `lspace` and `voffset` move the content of an `mpadded` and nothing else (3.3.6.3), in a base or
/// in a script.
#[test]
fn offsets_in_scripts_move_only_their_content() {
    let Some(fonts) = stix() else { return };
    let (base, script) = (space(10.0, 10.0, 0xff0000), space(4.0, 4.0, 0x0000ff));
    let padded = |content: &str, attributes: &str| format!("<mpadded {attributes}>{content}</mpadded>");
    for element in ["msup", "msub"] {
        // The first space leaves room for what overhangs to the left.
        let room = space(50.0, 1.0, 0xffff00);
        let drawn = |base: &str, script: &str| lay_out(&fonts, &math(&format!("{room}<{element}>{base}{script}</{element}>{}", space(5.0, 5.0, 0x00ff00))));
        let plain = drawn(&padded(&base, ""), &padded(&script, ""));
        for (attributes, dx, dy) in [("lspace='-6px'", -6.0, 0.0), ("voffset='-9px'", 0.0, -9.0), ("voffset='9px' lspace='2px'", 2.0, 9.0)] {
            for (formula, moved, still) in [
                (drawn(&padded(&base, attributes), &padded(&script, "")), 0xff0000, 0x0000ff),
                (drawn(&padded(&base, ""), &padded(&script, attributes)), 0x0000ff, 0xff0000),
            ] {
                let (before, after) = (the_box(&plain.rows[0], moved), the_box(&formula.rows[0], moved));
                near(after.x - before.x, dx, attributes);
                near(after.y - before.y, dy, attributes);
                for color in [still, 0x00ff00] {
                    assert_eq!(the_box(&formula.rows[0], color), the_box(&plain.rows[0], color), "{element} {attributes}");
                }
            }
        }
    }
}

/// A table's columns are as wide as their entries, and an entry is as wide as `mpadded` says
/// (3.3.6.3, 3.5.1): overprinted content does not widen its column.
#[test]
fn a_table_column_takes_the_width_a_padded_entry_gives() {
    let Some(fonts) = stix() else { return };
    let (wide, narrow) = (space(30.0, 10.0, 0xff0000), space(8.0, 10.0, 0x00ff00));
    let table = |entry: &str| {
        lay_out(&fonts, &math(&format!("<mtable columnalign='left' columnspacing='5px'><mtr><mtd>{entry}</mtd><mtd>{narrow}</mtd></mtr></mtable>")))
    };
    let next = |formula: &DisplayList| the_box(&formula.rows[0], 0x00ff00).x - the_box(&formula.rows[0], 0xff0000).x;
    near(next(&table(&wide)), 35.0, "natural");
    for (width, expected) in [("-10px", 20.0), ("0", 0.0), ("-100px", 0.0)] {
        let formula = table(&format!("<mpadded width='{width}'>{wide}</mpadded>"));
        near(next(&formula), expected + 5.0, width);
    }
    // `lspace` moves the content within its column.
    let moved = table(&format!("<mpadded lspace='-3px'>{wide}</mpadded>"));
    near(next(&moved), 38.0, "lspace");
}

/// A negative `mspace` draws what follows closer, as TeX's negative kern does: its `width` is a
/// length, which may be negative (2.1.5.2), and the specification calls it negative spacing
/// (3.1.8.2) without saying more. In a right-to-left formula it takes room back the other way
/// (3.1.5.1).
#[test]
fn a_negative_space_takes_back_room_beside_scripts_and_in_cells() {
    let Some(fonts) = stix() else { return };
    let (a, b, script) = (space(20.0, 10.0, 0xff0000), space(20.0, 10.0, 0x00ff00), space(4.0, 4.0, 0x0000ff));
    let back = "<mspace width='-6px'/>";
    // Between a script element and the next, and within a base: the script follows the base.
    for (body, script_x, next_x) in [
        (format!("<msup>{a}{script}</msup>{back}{b}"), Some(20.0), None),
        (format!("{a}{back}<msup>{b}{script}</msup>"), Some(34.0), Some(14.0)),
        (format!("<msup><mrow>{a}{back}</mrow>{script}</msup>{b}"), Some(14.0), None),
        (format!("<mtable><mtr><mtd><mrow>{a}{back}</mrow></mtd><mtd>{b}</mtd></mtr></mtable>"), None, None),
    ] {
        let plain = lay_out(&fonts, &math(&body.replace(back, "")));
        let formula = lay_out(&fonts, &math(&body));
        near(formula.rows[0].width, plain.rows[0].width - 6.0, &body);
        if let Some(x) = script_x {
            near(the_box(&formula.rows[0], 0x0000ff).x, x, &body);
        }
        if let Some(x) = next_x {
            near(the_box(&formula.rows[0], 0x00ff00).x, x, &body);
        }
        assert_mirrored(&formula.rows[0], &lay_out(&fonts, &format!("<math dir='rtl'>{body}</math>")).rows[0], &body);
    }
}

// Line breaking.

/// The picture of each line of `markup` broken to `width`, with where the line is.
fn broken(fonts: &FontStack, width: f64, markup: &str) -> Vec<(String, (Vec<String>, String))> {
    let lines = lines(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(20.0), width, None).unwrap();
    lines.rows.iter().map(|row| (format!("{:.6} {:.6}", row.origin.x, row.origin.y), picture(row))).collect()
}

/// Terms joined by `+`, each a box of its own color from `first` on.
fn sum(first: u32, terms: u32) -> String {
    (0..terms).map(|term| space(20.0, 10.0, first + term)).collect::<Vec<_>>().join("<mo>+</mo>")
}

/// Each line of a right-to-left formula is that of the left-to-right one mirrored (3.1.5.1), where
/// lines break within fences, fences in fences, table cells, fractions and scripts' bases. A table
/// or a fraction is one line, its parts broken within it.
#[test]
fn lines_of_a_right_to_left_formula_mirror_those_of_a_left_to_right_one() {
    let Some(fonts) = stix() else { return };
    for body in [
        format!("<mfenced open='[' close=']'><mrow>{}</mrow></mfenced>", sum(1, 9)),
        format!("<mfenced><mrow>{}</mrow><mfenced><mrow>{}</mrow></mfenced></mfenced>", sum(1, 3), sum(10, 6)),
        format!("<mtable><mtr><mtd><mrow>{}</mrow></mtd></mtr></mtable>", sum(1, 9)),
        format!("<mfrac><mrow>{}</mrow><mrow>{}</mrow></mfrac>", sum(1, 9), sum(10, 2)),
        format!("<msup><mrow><mo>(</mo>{}<mo>)</mo></mrow>{}</msup>", sum(1, 9), space(4.0, 4.0, 0xff)),
        format!("{}<mo>=</mo><mmultiscripts>{}{}<none/><mprescripts/>{}<none/></mmultiscripts>", sum(1, 5), space(20.0, 10.0, 20), space(4.0, 4.0, 21), space(4.0, 4.0, 22)),
    ] {
        for width in [90.0, 150.0] {
            let rows = |dir: &str| lines(&parse(format!("<math dir='{dir}'>{body}</math>").as_bytes()).unwrap(), &fonts, &Style::new(20.0), width, None).unwrap().rows;
            let (left, right) = (rows("ltr"), rows("rtl"));
            let baselines: std::collections::BTreeSet<i64> =
                left.iter().flat_map(|row| boxes(row).into_iter().map(move |(_, part)| (row.origin.y + part.y).round() as i64)).collect();
            assert!(baselines.len() > 1, "{width}: {body}");
            assert_eq!(right.len(), left.len(), "{width}: {body}");
            for (index, (left, right)) in left.iter().zip(&right).enumerate() {
                assert_mirrored(&left, &right, &format!("{width}, line {index}: {body}"));
                near(right.origin.y, left.origin.y, &body);
            }
        }
    }
}

/// `mfenced` breaks as the `mrow` it abbreviates does (3.3.8.1), in either direction.
#[test]
fn fences_in_fences_break_as_their_rows_do() {
    let Some(fonts) = stix() else { return };
    let fence = |text: &str, form: &str| format!("<mo fence='true' form='{form}'>{text}</mo>");
    let (first, second) = (sum(1, 3), sum(10, 6));
    let fenced = format!("<mfenced><mrow>{first}</mrow><mfenced open='['><mrow>{second}</mrow></mfenced></mfenced>");
    let spelled = format!(
        "<mrow>{}<mrow><mrow>{first}</mrow><mo separator='true'>,</mo><mrow>{}<mrow>{second}</mrow>{}</mrow></mrow>{}</mrow>",
        fence("(", "prefix"),
        fence("[", "prefix"),
        fence(")", "postfix"),
        fence(")", "postfix"),
    );
    for dir in ["ltr", "rtl"] {
        for width in [90.0, 150.0, 260.0] {
            let rows = |body: &str| broken(&fonts, width, &format!("<math dir='{dir}'>{body}</math>"));
            assert!(rows(&fenced).len() > 1);
            assert_eq!(rows(&fenced), rows(&spelled), "{dir} {width}");
        }
    }
}

/// `linebreak` on an operator says where and whether the line breaks at it (3.2.5.2.2), through the
/// rows that embellish it: an `mstyle` is as an `mrow`, and so is an `mpadded` with no attributes,
/// even where a line breaks (3.3.4, 3.3.6.3). The specification says nothing of an operator in a
/// script element, which is left out.
#[test]
fn a_forced_or_forbidden_break_at_an_embellished_operator() {
    let Some(fonts) = stix() else { return };
    let (a, b) = (space(20.0, 10.0, 1), space(20.0, 10.0, 2));
    for wrapper in ["<mstyle>@</mstyle>", "<mrow>@<mspace/></mrow>", "<mpadded>@</mpadded>", "<mstyle><mpadded><mrow>@</mrow></mpadded></mstyle>"] {
        let formula = |linebreak: &str, width: f64| {
            let core = wrapper.replace('@', &format!("<mo linebreak='{linebreak}'>+</mo>"));
            lines(&parse(math(&format!("{a}{core}{b}")).as_bytes()).unwrap(), &fonts, &Style::new(20.0), width, None).unwrap()
        };
        let forced = formula("newline", 1000.0);
        assert_eq!(forced.rows.len(), 2, "{wrapper}");
        // The break is before the operator, as `+` breaks by default.
        assert_eq!(boxes(&forced.rows[0]).len(), 1, "{wrapper}");
        assert_eq!(formula("auto", 40.0).rows.len(), 2, "{wrapper}");
        assert_eq!(formula("nobreak", 40.0).rows.len(), 1, "{wrapper}");
    }
}

/// The nearest `mstyle` says on which side of an infix operator a line breaks, and the operator's
/// own `linebreakstyle` wins (3.2.5.2.2, 3.3.4).
#[test]
fn the_nearest_line_break_style_wins() {
    let Some(fonts) = stix() else { return };
    let body = |own: &str| format!("{}<mo linebreak='newline' {own}>+</mo>{}", space(20.0, 10.0, 1), space(20.0, 10.0, 2));
    let style = |value: &str, body: &str| format!("<mstyle infixlinebreakstyle='{value}'>{body}</mstyle>");
    let rows = |body: &str| broken(&fonts, 1000.0, &math(body));
    let (before, after) = (rows(&body("linebreakstyle='before'")), rows(&body("linebreakstyle='after'")));
    assert_ne!(before, after);
    assert_eq!(rows(&style("after", &style("before", &body("")))), before);
    assert_eq!(rows(&style("before", &style("after", &body("")))), after);
    assert_eq!(rows(&style("after", &body("linebreakstyle='before'"))), before);
}
