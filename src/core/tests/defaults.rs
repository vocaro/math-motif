//! The defaults `mstyle` and `math` set for what is in them (MathML 3, 2.2.1 and 3.3.4), with STIX
//! Two Math at 20 points: a default draws and reads as the element's own attribute does.

use std::sync::Arc;

use math_motif::Error;
use math_motif::display::Item;
use math_motif::font::{Face, FontStack};
use math_motif::layout::{Style, layout, lines};
use math_motif::limits::Limit;
use math_motif::mathml::{Node, parse};
use math_motif::speech::{self, Catalog};

mod common;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

/// Every item `items` draw with its place, however they are grouped.
fn flattened(items: &[Item], x: f64, y: f64, result: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Group { items, at, .. } => flattened(items, x + at.x, y + at.y, result),
            item => result.push(format!("{item:?} at {x:.6} {y:.6}")),
        }
    }
}

/// What `markup` draws, and its extents.
fn drawn(fonts: &FontStack, markup: &str) -> String {
    let root = layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(20.0)).unwrap().rows.remove(0);
    let mut items = Vec::new();
    flattened(&root.items, 0.0, 0.0, &mut items);
    format!("{items:?} {:.6} {:.6} {:.6}", root.width, root.ascent, root.descent)
}

fn read(markup: &str) -> String {
    speech::read(&parse(markup.as_bytes()).unwrap(), "en", &Catalog::new([])).text
}

fn math(body: &str) -> String {
    format!("<math>{body}</math>")
}

/// An attribute, and a formula with `@` in the start tag of the element that takes it.
const CASES: &[(&str, &str)] = &[
    ("linethickness='4px'", "<mfrac @><mn>1</mn><mn>2</mn></mfrac>"),
    ("bevelled='true'", "<mfrac @><mn>1</mn><mn>2</mn></mfrac>"),
    ("numalign='left'", "<mfrac @><mn>1</mn><mn>22222</mn></mfrac>"),
    ("denomalign='right'", "<mfrac @><mn>11111</mn><mn>2</mn></mfrac>"),
    ("notation='box'", "<menclose @><mi>x</mi></menclose>"),
    ("open='['", "<mfenced @><mi>x</mi><mi>y</mi></mfenced>"),
    ("close=']'", "<mfenced @><mi>x</mi><mi>y</mi></mfenced>"),
    ("separators=';'", "<mfenced @><mi>x</mi><mi>y</mi></mfenced>"),
    ("stretchy='false'", "<mrow><mo @>(</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow>"),
    ("symmetric='false'", "<mrow><mo @>(</mo><mfrac><mn>1</mn><msup><mn>2</mn><mfrac><mn>1</mn><mn>2</mn></mfrac></msup></mfrac></mrow>"),
    ("maxsize='1'", "<mrow><mo @>(</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow>"),
    ("minsize='3'", "<mrow><mo @>(</mo><mi>x</mi></mrow>"),
    ("lspace='1em'", "<mrow><mi>a</mi><mo @>+</mo><mi>b</mi></mrow>"),
    ("rspace='1em'", "<mrow><mi>a</mi><mo @>+</mo><mi>b</mi></mrow>"),
    ("form='prefix'", "<mrow><mi>a</mi><mo @>+</mo><mi>b</mi></mrow>"),
    ("largeop='false'", "<mstyle displaystyle='true'><mo @>∑</mo></mstyle>"),
    ("movablelimits='false'", "<munder><mo @>∑</mo><mi>i</mi></munder>"),
    ("lquote='«'", "<ms @>x</ms>"),
    ("rquote='»'", "<ms @>x</ms>"),
    ("accent='true'", "<mover @><mi>x</mi><mo>→</mo></mover>"),
    ("accentunder='true'", "<munder @><mi>x</mi><mo>→</mo></munder>"),
    ("width='3em'", "<mrow><mi>a</mi><mspace @/><mi>b</mi></mrow>"),
    ("height='3em'", "<mrow><mi>a</mi><mspace @/></mrow>"),
    ("depth='3em'", "<mrow><mi>a</mi><mspace @/></mrow>"),
    ("columnalign='left'", "<mtable @><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>22222</mn></mtd></mtr></mtable>"),
    ("rowalign='top'", "<mtable @><mtr><mtd><mn>1</mn></mtd><mtd><mfrac><mn>1</mn><mn>2</mn></mfrac></mtd></mtr></mtable>"),
    ("frame='solid'", "<mtable @><mtr><mtd><mn>1</mn></mtd></mtr></mtable>"),
    ("rowlines='solid'", "<mtable @><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr></mtable>"),
    ("columnlines='solid'", "<mtable @><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr></mtable>"),
    ("columnspacing='3em'", "<mtable @><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr></mtable>"),
    ("rowspacing='3em'", "<mtable @><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr></mtable>"),
    ("stackalign='left'", "<mstack @><mn>1</mn><mn>222</mn></mstack>"),
    ("charalign='left'", "<mstack @><mn>1</mn><mi>W</mi></mstack>"),
    ("charspacing='loose'", "<mstack @><mn>12</mn></mstack>"),
    ("longdivstyle='stackedrightright'", "<mlongdiv @><mn>3</mn><mn>4</mn><mn>12</mn></mlongdiv>"),
    ("mslinethickness='thick'", "<mstack><mn>12</mn><msline @/></mstack>"),
    ("crossout='updiagonalstrike'", "<mstack><mscarries @><mn>1</mn></mscarries><mn>12</mn></mstack>"),
];

#[test]
fn mstyle_and_math_set_the_defaults_of_what_is_in_them() {
    let Some(fonts) = stix() else { return };
    for &(attribute, body) in CASES {
        let plain = body.replace('@', "");
        let own = drawn(&fonts, &math(&body.replace('@', attribute)));
        assert_ne!(own, drawn(&fonts, &math(&plain)), "{attribute} shows nothing");
        let styled = format!("<mstyle {attribute}><mrow>{plain}</mrow></mstyle>");
        assert_eq!(drawn(&fonts, &math(&styled)), own, "{attribute} on mstyle");
        assert_eq!(drawn(&fonts, &format!("<math {attribute}>{plain}</math>")), own, "{attribute} on math");
        assert_eq!(read(&math(&styled)), read(&math(&body.replace('@', attribute))), "{attribute} read aloud");
    }
}

/// `value` on the nearest `mstyle` and then on the element itself, over `other` around them.
#[test]
fn the_nearest_mstyle_and_the_elements_own_attribute_win() {
    let Some(fonts) = stix() else { return };
    for (name, value, other, body) in [
        ("linethickness", "4px", "0", "<mfrac @><mn>1</mn><mn>2</mn></mfrac>"),
        ("notation", "box", "circle", "<menclose @><mi>x</mi></menclose>"),
        ("lspace", "1em", "2em", "<mrow><mi>a</mi><mo @>+</mo><mi>b</mi></mrow>"),
        ("open", "[", "{", "<mfenced @><mi>x</mi></mfenced>"),
    ] {
        let (plain, set) = (body.replace('@', ""), format!("{name}='{value}'"));
        let expected = drawn(&fonts, &math(&body.replace('@', &set)));
        for markup in [
            format!("<math {name}='{other}'><mstyle {set}>{plain}</mstyle></math>"),
            format!("<math><mstyle {name}='{other}'><mstyle {set}>{plain}</mstyle></mstyle></math>"),
            format!("<math><mstyle {set}><mstyle>{plain}</mstyle></mstyle></math>"),
            format!("<math {name}='{other}'><mstyle {name}='{other}'>{}</mstyle></math>", body.replace('@', &set)),
        ] {
            assert_eq!(drawn(&fonts, &markup), expected, "{markup}");
        }
    }
    // A sibling after the `mstyle` has none of its defaults.
    let inside = "<mstyle linethickness='4px'><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle><mfrac><mn>1</mn><mn>2</mn></mfrac>";
    let own = "<mstyle><mfrac linethickness='4px'><mn>1</mn><mn>2</mn></mfrac></mstyle><mfrac><mn>1</mn><mn>2</mn></mfrac>";
    assert_eq!(drawn(&fonts, &math(inside)), drawn(&fonts, &math(own)));
}

#[test]
fn a_default_is_read_as_the_attribute_would_be() {
    let Some(fonts) = stix() else { return };
    let body = "<mfrac @><mn>1</mn><mn>2</mn></mfrac>";
    // An invalid value on the nearest `mstyle` is as one on the element.
    let markup = math(&format!("<mstyle linethickness='4px'><mstyle linethickness='wide'>{}</mstyle></mstyle>", body.replace('@', "")));
    assert_eq!(drawn(&fonts, &markup), drawn(&fonts, &math(&body.replace('@', ""))));
    // Deprecated spellings and namedspaces.
    let spaced = "<mstyle lspace='thickmathspace' veryverythinmathspace='3em'><mi>a</mi><mo>+</mo></mstyle>";
    assert_eq!(drawn(&fonts, &math(spaced)), drawn(&fonts, &math("<mi>a</mi><mo lspace='thickmathspace'>+</mo>")));
}

/// The fences and separators an `mfenced` stands for take what `mstyle` sets for operators.
#[test]
fn defaults_for_operators_reach_the_ones_mfenced_stands_for() {
    let Some(fonts) = stix() else { return };
    let fraction = "<mfrac><mn>1</mn><mn>2</mn></mfrac>";
    let fenced = format!("<mstyle stretchy='false' rspace='1em'><mfenced>{fraction}<mi>y</mi></mfenced></mstyle>");
    let spelled = format!("<mstyle stretchy='false' rspace='1em'><mrow><mo fence='true' form='prefix'>(</mo><mrow>{fraction}<mo separator='true'>,</mo><mi>y</mi></mrow><mo fence='true' form='postfix'>)</mo></mrow></mstyle>");
    assert_eq!(drawn(&fonts, &math(&fenced)), drawn(&fonts, &math(&spelled)));
    assert_ne!(drawn(&fonts, &math(&fenced)), drawn(&fonts, &math(&format!("<mfenced>{fraction}<mi>y</mi></mfenced>"))));
}

#[test]
fn what_the_specification_excludes_is_not_passed_down() {
    let Some(fonts) = stix() else { return };
    let table = "<mtable><mtr><mtd><mn>1</mn></mtd></mtr><mtr><mtd><mn>22222</mn></mtd></mtr></mtable>";
    for (attribute, body) in [
        // `width`, `height` and `depth` are only `mspace`'s, `lspace` only `mo`'s.
        ("width='9em'", "<mpadded><mi>x</mi></mpadded>"),
        ("height='9em'", "<mpadded><mi>x</mi></mpadded>"),
        ("depth='9em'", "<mpadded><mi>x</mi></mpadded>"),
        ("lspace='9em'", "<mpadded><mi>x</mi></mpadded>"),
        ("voffset='9em'", "<mpadded><mi>x</mi></mpadded>"),
        ("width='9em'", table),
        // `align` is only that of under- and overscripts.
        ("align='top'", table),
        ("align='top'", "<mstack><mn>1</mn><mn>2</mn></mstack>"),
        ("index='65' fontfamily='STIX Two Math'", "<mi><mglyph alt='a'/></mi>"),
        ("alt='b' src='b'", "<mi><mglyph alt='a'/></mi>"),
        ("actiontype='toggle'", "<maction><mi>a</mi><mi>b</mi></maction>"),
        // What only `math` has.
        ("maxwidth='1em' overflow='scroll' altimg='a.png' alttext='z'", "<mtable><mtr><mtd><mn>1</mn></mtd></mtr></mtable>"),
    ] {
        let plain = drawn(&fonts, &math(body));
        assert_eq!(drawn(&fonts, &math(&format!("<mstyle {attribute}>{body}</mstyle>"))), plain, "{attribute}: {body}");
    }
    // A table's `columnalign` is the table's: it does not pass an `mtr`'s or an `mtd`'s own by.
    let own = "<mtable columnalign='right'><mtr columnalign='left'><mtd><mn>1</mn></mtd></mtr><mtr><mtd columnalign='left'><mn>1</mn></mtd></mtr><mtr><mtd><mn>22222</mn></mtd></mtr></mtable>";
    assert_eq!(drawn(&fonts, &math(&format!("<mstyle columnalign='center'>{own}</mstyle>"))), drawn(&fonts, &math(own)));
    // `mathbackground` fills the `mstyle`'s own box, once.
    let filled = drawn(&fonts, &math("<mstyle mathbackground='red'><mi>x</mi></mstyle>"));
    assert_eq!(filled.matches("Rect(Rect").count(), 1, "{filled}");
}

/// `mtable` sets `displaystyle` to "false" within itself unless it says otherwise (3.5.1.2).
#[test]
fn displaystyle_around_a_table_leaves_its_cells_in_text_style() {
    let Some(fonts) = stix() else { return };
    let table = "<mtable><mtr><mtd><mfrac><mn>1</mn><mn>2</mn></mfrac></mtd></mtr></mtable>";
    let plain = drawn(&fonts, &math(table));
    for markup in [
        math(&format!("<mstyle displaystyle='true'>{table}</mstyle>")),
        math(&format!("<mstyle displaystyle='true' scriptlevel='0'><mrow>{table}</mrow></mstyle>")),
        format!("<math displaystyle='true'>{table}</math>"),
    ] {
        assert_eq!(drawn(&fonts, &markup), plain, "{markup}");
    }
    let own = drawn(&fonts, &math(&table.replace("<mtable>", "<mtable displaystyle='true'>")));
    assert_ne!(own, plain);
    assert_eq!(drawn(&fonts, &math(&format!("<mstyle displaystyle='false'>{}</mstyle>", table.replace("<mtable>", "<mtable displaystyle='true'>")))), own);
}

#[test]
fn math_takes_the_script_size_attributes_of_mstyle() {
    let Some(fonts) = stix() else { return };
    let scripts = "<msup><mi>x</mi><msup><mi>y</mi><mi>z</mi></msup></msup>";
    for attributes in ["scriptsizemultiplier='0.5'", "scriptminsize='18pt'", "scriptsizemultiplier='0.3' scriptminsize='2pt'"] {
        let on_math = drawn(&fonts, &format!("<math {attributes}>{scripts}</math>"));
        assert_eq!(on_math, drawn(&fonts, &math(&format!("<mstyle {attributes}>{scripts}</mstyle>"))), "{attributes}");
        assert_ne!(on_math, drawn(&fonts, &math(scripts)), "{attributes}");
    }
}

#[test]
fn line_breaking_sees_the_defaults() {
    let Some(fonts) = stix() else { return };
    let sum = "<mfenced><mi>a</mi><mi>b</mi><mi>c</mi><mi>d</mi><mi>e</mi><mi>f</mi></mfenced>";
    let broken = |markup: &str| {
        let lines = lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0), 60.0, None).unwrap();
        lines.rows.iter().map(|row| {
            let mut items = Vec::new();
            flattened(&row.items, row.origin.x, row.origin.y, &mut items);
            items
        }).collect::<Vec<_>>()
    };
    let styled = broken(&math(&format!("<mstyle separators=';'>{sum}</mstyle>")));
    assert!(styled.len() > 1);
    assert_eq!(styled, broken(&math(&sum.replace("<mfenced>", "<mfenced separators=';'>"))));
}

#[test]
fn many_nested_mstyles_are_as_one() {
    let Some(fonts) = stix() else { return };
    let fraction = "<mfrac><mn>1</mn><mn>2</mn></mfrac>";
    let nested = math(&format!("{}{fraction}{}", "<mstyle linethickness='4px' notation='box'>".repeat(60), "</mstyle>".repeat(60)));
    assert_eq!(drawn(&fonts, &nested), drawn(&fonts, &math("<mfrac linethickness='4px'><mn>1</mn><mn>2</mn></mfrac>")));
    // A host may nest them deeper than markup can: refused, and read as far as speech goes.
    let mut node = Node::new("mn").with_text("1");
    for _ in 0..100_000 {
        node = Node::new("mstyle").with_attribute("linethickness", "4px").with_children(vec![node]);
    }
    assert!(matches!(layout(&node, &fonts, &Style::new(20.0)), Err(Error::LimitExceeded(Limit::Depth))));
    speech::read(&node, "en", &Catalog::new([]));
}

/// A long value on an `mstyle` is not copied without limit to all that is in it.
#[test]
fn what_is_passed_down_is_bounded() {
    let Some(fonts) = stix() else { return };
    let long = "a".repeat(100_000);
    let tokens = vec![Node::new("ms").with_text("x"); 1000];
    let root = Node::new("math").with_children(vec![Node::new("mstyle").with_attribute("lquote", long).with_children(tokens)]);
    assert!(matches!(layout(&root, &fonts, &Style::new(20.0)), Err(Error::LimitExceeded(Limit::MarkupBytes))));
    assert!(matches!(lines(&root, &fonts, &Style::new(20.0), 100.0, None), Err(Error::LimitExceeded(Limit::MarkupBytes))));
    speech::read(&root, "en", &Catalog::new([]));
}
