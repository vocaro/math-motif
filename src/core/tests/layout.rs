//! Layout of tokens and rows, with STIX Two Math at 20 points: what the core draws of each formula in
//! `tests/fixtures/golden/layout.json` (see doc/developer-guide.md#golden-files), and what a golden
//! file cannot say of a layout.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use math_motif::Error;
use math_motif::display::{Color, DisplayList, Item, Row, flatten};
use math_motif::font::{Face, Fallback, FontStack};
use math_motif::geometry::{PathElement, Point, Rect};
use math_motif::layout::{Image, Images, StretchDirection, Style, layout, lines};
use math_motif::limits::Limit;
use math_motif::mathml::parse;
use serde_json::{Value, json};

mod common;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?);
    Some(FontStack::new(face))
}

/// Hebrew and Arabic letters, with joining forms, 10 points wide at 20 points, and spaces of 5.
fn bidi_font() -> FontStack {
    let path = common::repository().join("tests/fixtures/fonts/MathMLBidiTest.ttf");
    FontStack::new(Arc::new(Face::new(Arc::from(std::fs::read(path).unwrap()), 0, &[]).unwrap()))
}

/// A sans-serif font with no MATH table, whose fences are drawn, and the names it answers to: Arial
/// where macOS has it, or else Liberation Sans, which `scripts/fetch-test-fonts.sh` fetches.
struct Sans {
    fonts: FontStack,
    family: &'static str,
    regular: &'static str,
}

fn sans() -> Option<Sans> {
    let (data, family, regular) = match common::read_system_font("Supplemental/Arial.ttf") {
        Some(data) => (data, "Arial", "ArialMT"),
        None => (common::read_system_font("LiberationSans-Regular.ttf")?, "Liberation Sans", "LiberationSans"),
    };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?));
    Some(Sans { fonts, family, regular })
}

fn lay_out(fonts: &FontStack, markup: &str) -> Result<DisplayList, Error> {
    layout(&parse(markup.as_bytes())?, fonts, &Style::new(20.0))
}

/// The time this thread has run, without its waits for a core, which a busy host makes long.
#[cfg(unix)]
fn cpu_time() -> std::time::Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` is a valid place for the clock to write.
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) }, 0);
    std::time::Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(not(unix))]
fn cpu_time() -> std::time::Duration {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap()
}

/// Broken to `maximum_width`.
fn lay_out_lines(fonts: &FontStack, markup: &str, maximum_width: f64) -> Result<DisplayList, Error> {
    lines(&parse(markup.as_bytes())?, fonts, &Style::new(20.0), maximum_width, None)
}

/// The images of the golden file, and the color of each.
fn images(golden: &Value) -> (Images, HashMap<String, Color>) {
    let (mut images, mut colors) = (Images::new(), HashMap::new());
    for (source, entry) in golden["images"].as_object().unwrap() {
        let mut image = Image::new(entry["width"].as_f64().unwrap(), entry["height"].as_f64().unwrap());
        image.stretch_direction = entry["stretchDirection"].as_str().map(|name| if name == "horizontal" { StretchDirection::Horizontal } else { StretchDirection::Vertical });
        image.italic_correction = entry["italicCorrection"].as_f64();
        image.top_accent_attachment = entry["topAccentAttachment"].as_f64();
        images.insert(source.clone(), image);
        colors.insert(source.clone(), Color::parse(entry["color"].as_str().unwrap_or("gray")).unwrap());
    }
    (images, colors)
}

/// The rectangles of each color, of backgrounds, images, rules and strokes, in a box whose baseline starts at `origin` (y up), y
/// down as the golden file has them: (left, right, top, bottom).
fn backgrounds(root: &Row, origin: Point, images: &HashMap<String, Color>) -> Vec<(Color, [f64; 4])> {
    fn walk(items: &[Item], origin: Point, images: &HashMap<String, Color>, found: &mut Vec<(Color, [f64; 4])>) {
        for item in items {
            match item {
                Item::Rect(rect, _) | Item::Image { rect, .. } => {
                    let color = match item {
                        Item::Rect(_, color) => color,
                        Item::Image { source, .. } => &images[source],
                        _ => unreachable!(),
                    };
                    let (x, y) = (origin.x + rect.x, origin.y + rect.y);
                    found.push((*color, [x, x + rect.width, -(y + rect.height), -y]));
                }
                Item::Path { path, line_width, color, .. } | Item::Dashes { path, line_width, color, .. } => {
                    let Some(bounds) = path.bounds() else { continue };
                    let (x, y, half) = (origin.x + bounds.x, origin.y + bounds.y, line_width / 2.0);
                    found.push((*color, [x - half, x + bounds.width + half, -(y + bounds.height) - half, -y + half]));
                }
                Item::Group { items, at, .. } => walk(items, Point::new(origin.x + at.x, origin.y + at.y), images, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(&root.items, origin, images, &mut found);
    found
}

/// How a golden file names a color.
fn color_name(color: Color) -> String {
    let names = ["black", "red", "blue", "lime", "gray"];
    names.into_iter().find(|name| Color::parse(name) == Some(color)).map_or_else(
        || format!("#{}", [color.red, color.green, color.blue, color.alpha].map(|channel| format!("{:02x}", (channel * 255.0).round() as u8)).concat()),
        String::from,
    )
}

/// What the golden file records of a layout: its size, and for each row its size and place, where its
/// glyphs start in the order they are drawn, and what the backgrounds, images, rules and strokes of
/// each color cover together. Each row's own are from the left end of its baseline. All are in points,
/// y down.
fn measured(formula: &DisplayList, images: &HashMap<String, Color>) -> Value {
    let round = common::golden::rounded;
    let rows = formula.rows.iter().map(|row| {
        let mut commands = Vec::new();
        flatten(&row.items, Point::new(0.0, 0.0), &mut commands);
        let mut glyphs = Vec::new();
        for command in commands {
            let Item::Glyphs(run) = command.item else { continue };
            for position in &run.positions {
                let x = run.reflection_width.map_or(position.x, |width| width - position.x);
                glyphs.push(json!([round(command.origin.x + x), round(-(command.origin.y + position.y))]));
            }
        }
        let mut covered: BTreeMap<String, [f64; 4]> = BTreeMap::new();
        for (color, rect) in backgrounds(row, Point::new(0.0, 0.0), images) {
            if color.alpha > 0.0 {
                let all = covered.entry(color_name(color)).or_insert(rect);
                *all = [all[0].min(rect[0]), all[1].max(rect[1]), all[2].min(rect[2]), all[3].max(rect[3])];
            }
        }
        let covered: serde_json::Map<_, _> = covered
            .into_iter()
            .map(|(color, [left, right, top, bottom])| (color, json!({"left": round(left), "right": round(right), "top": round(top), "bottom": round(bottom)})))
            .collect();
        json!({
            "x": round(row.origin.x), "y": round(-row.origin.y), "width": round(row.width), "ascent": round(row.ascent), "descent": round(row.descent),
            "glyphs": glyphs, "rectangles": covered,
        })
    });
    json!({
        "width": round(formula.width), "ascent": round(formula.ascent), "descent": round(formula.descent),
        "widestUnbreakable": round(formula.widest_unbreakable_width), "rows": rows.collect::<Vec<_>>(),
    })
}

/// A case's input, and then its measurements: what a review of a change compares, line by line.
const CASE_KEYS: [&str; 4] = ["id", "font", "maximumWidth", "markup"];
const SIZE_KEYS: [&str; 4] = ["width", "ascent", "descent", "widestUnbreakable"];
const ROW_KEYS: [&str; 5] = ["x", "y", "width", "ascent", "descent"];

/// The golden file `golden` as text, with each case in a place of its own.
fn golden_text(golden: &Value) -> String {
    // The members of `object` that `keys` names, on one line.
    let members = |object: &Value, keys: &[&str]| {
        let found = keys.iter().filter_map(|key| Some(format!("\"{key}\": {}", object.get(*key)?)));
        found.collect::<Vec<_>>().join(", ")
    };
    let listed = |values: Vec<String>, separator: &str| values.join(separator);
    let fonts = golden["fonts"].as_array().unwrap().iter().map(|font| format!("  {font}")).collect();
    let images = golden["images"].as_object().unwrap().iter().map(|(name, image)| format!("  \"{name}\": {image}")).collect();
    let cases = golden["cases"].as_array().unwrap().iter().map(|case| {
        let rows = case["rows"].as_array().unwrap().iter().map(|row| {
            let mut lines = vec![format!("    {{{}", members(row, &ROW_KEYS)), format!("     \"glyphs\": {}", row["glyphs"])];
            let rectangles = row["rectangles"].as_object().unwrap();
            if rectangles.is_empty() {
                lines.push("     \"rectangles\": {}".to_string());
            } else {
                let covered = rectangles.iter().map(|(color, rect)| format!("      \"{color}\": {{{}}}", members(rect, &["left", "right", "top", "bottom"])));
                lines.push(format!("     \"rectangles\": {{\n{}}}", listed(covered.collect(), ",\n")));
            }
            format!("{}}}", listed(lines, ",\n"))
        });
        format!("  {{{},\n   {},\n   \"rows\": [\n{}]}}", members(case, &CASE_KEYS), members(case, &SIZE_KEYS), listed(rows.collect(), ",\n"))
    });
    format!(
        "{{\n \"fonts\": [\n{}\n ],\n \"images\": {{\n{}\n }},\n \"cases\": [\n{}\n ]\n}}\n",
        listed(fonts, ",\n"),
        listed(images, ",\n"),
        listed(cases.collect(), ",\n")
    )
}

/// Every case is laid out in the style that a host gets without asking for another.
#[test]
fn layout_matches_the_golden_file() {
    use common::golden;
    const FILE: &str = "layout.json";
    let Some(fonts) = stix() else {
        assert!(!golden::updating(), "{FILE} is measured with STIX Two Math");
        return;
    };
    let mut golden: Value = serde_json::from_str(&golden::read(FILE)).unwrap();
    let (images, image_colors) = images(&golden);
    let bidi = bidi_font();
    let mut differences = Vec::new();
    let mut ids = HashSet::new();
    for case in golden["cases"].as_array_mut().unwrap() {
        let id = case["id"].as_str().unwrap().to_string();
        assert!(ids.insert(id.clone()), "two cases are {id}");
        let maximum_width = case["maximumWidth"].as_f64().unwrap_or(f64::INFINITY);
        // The one other font a case names.
        let fonts = if case["font"].is_string() { &bidi } else { &fonts };
        let style = Style::new(20.0).with_images(&images);
        let formula = lines(&parse(case["markup"].as_str().unwrap().as_bytes()).unwrap(), fonts, &style, maximum_width, None).unwrap_or_else(|error| panic!("{id}: {error}"));
        let mut changed = Vec::new();
        for (key, value) in measured(&formula, &image_colors).as_object().unwrap() {
            golden::compare(&format!("{id}: {key}"), value, &case[key], 0.01, &mut changed);
        }
        // A case that still agrees keeps its numbers, so that the diff of the file has only what changed.
        if !changed.is_empty() && golden::updating() {
            case.as_object_mut().unwrap().extend(measured(&formula, &image_colors).as_object().unwrap().clone());
        }
        differences.append(&mut changed);
    }
    assert!(ids.len() > 600, "{} cases", ids.len());
    if golden::updating() {
        golden::write(FILE, &golden_text(&golden));
    } else {
        golden::review(FILE, &differences);
    }
}

/// Content MathML is laid out as the Presentation MathML it is converted to, at any width.
#[test]
fn content_markup_is_laid_out_as_presentation_markup() {
    let Some(fonts) = stix() else { return };
    let sum = |count: usize| (0..count).map(|_| "<apply><times/><ci>a</ci><ci>b</ci></apply>").collect::<String>();
    let shown = |count: usize| vec!["<mrow><mi>a</mi><mo>&#x2062;</mo><mi>b</mi></mrow>"; count].join("<mo>+</mo>");
    let (content, expected) = (format!("<math><apply><plus/>{}</apply></math>", sum(40)), format!("<math><mrow>{}</mrow></math>", shown(40)));
    let images = HashMap::new();
    for width in [150.0, f64::INFINITY] {
        let [content, expected] = [&content, &expected].map(|markup| lay_out_lines(&fonts, markup, width).unwrap());
        assert_eq!(measured(&content, &images), measured(&expected, &images), "{width}");
        assert_eq!(content.rows.len() > 1, width.is_finite());
    }
    // One without an annotation that stands for it is drawn itself.
    for annotation in ["", "<annotation-xml encoding='MathML-Content'><mi>a</mi></annotation-xml>", "<annotation-xml encoding='MathML-Presentation'/>"] {
        let content = lay_out(&fonts, &format!("<math><semantics><ci>y</ci>{annotation}</semantics></math>")).unwrap();
        assert_eq!(measured(&content, &images), measured(&lay_out(&fonts, "<math><mi>y</mi></math>").unwrap(), &images), "{annotation}");
    }
    assert_eq!(lay_out(&fonts, "<math><apply><plus/><foo/><ci>a</ci></apply></math>").err(), Some(Error::Unsupported("foo".into())));
}

/// Content that makes more than the bounds allow is refused, however little markup it is.
#[test]
fn content_markup_that_shares_without_end_is_refused() {
    let Some(fonts) = stix() else { return };
    let doubled: String = (1..40).map(|n| format!("<apply id='n{n}'><plus/><share href='#n{0}'/><share href='#n{0}'/></apply>", n - 1)).collect();
    assert_eq!(lay_out(&fonts, &format!("<math><ci id='n0'>x</ci>{doubled}</math>")).err(), Some(Error::LimitExceeded(Limit::Nodes)));
    let deep = format!("<math>{}<ci>x</ci>{}</math>", "<apply><minus/>".repeat(200), "</apply>".repeat(200));
    assert_eq!(lay_out(&fonts, &deep).err(), Some(Error::LimitExceeded(Limit::Depth)));
}

#[test]
fn unsupported_elements_and_limits() {
    let Some(fonts) = stix() else { return };
    assert_eq!(lay_out(&fonts, "<math><mlongdiv><mn>7</mn></mlongdiv></math>").err(), Some(Error::InvalidMarkup("mlongdiv".into())));
    // Fractions, roots and scripts need their number of children.
    for markup in ["<mfrac><mi>a</mi></mfrac>", "<mroot><mi>a</mi></mroot>", "<msub><mi>a</mi></msub>", "<msubsup><mi>a</mi><mi>b</mi></msubsup>", "<munderover><mi>a</mi><mi>b</mi></munderover>", "<mmultiscripts><mi>a</mi><mi>b</mi></mmultiscripts>"] {
        let name = markup[1..markup.find('>').unwrap()].to_string();
        assert_eq!(lay_out(&fonts, &format!("<math>{markup}</math>")).err(), Some(Error::InvalidMarkup(name)));
    }
    assert_eq!(lay_out(&fonts, "<math><video/></math>").err(), Some(Error::Unsupported("video".into())));
    let text = format!("<math><mtext>{}</mtext></math>", "a".repeat(50_001));
    assert_eq!(lay_out(&fonts, &text).err(), Some(Error::LimitExceeded(Limit::TextLength)));
    assert!(lay_out(&fonts, &format!("<math><mtext>{}</mtext></math>", "a".repeat(50_000))).is_ok());
}

#[test]
fn deep_trees_lay_out_on_threads_with_little_stack() {
    // Each shape as deep as the limits allow: too deep for the 512 KB of a worker thread on Apple systems.
    let shapes = [
        ("<mrow>", "</mrow>", 62), ("<mpadded>", "</mpadded>", 62), ("<mphantom mathbackground='red'>", "</mphantom>", 62), ("<msqrt>", "</msqrt>", 62),
        ("<menclose notation='box'>", "</menclose>", 62), ("<mfrac>", "<mi>y</mi></mfrac>", 62), ("<msub><mi>y</mi>", "</msub>", 62), ("<mroot>", "<mi>y</mi></mroot>", 62),
        ("<munderover>", "<mi>y</mi><mi>z</mi></munderover>", 62), ("<mlongdiv><mi>y</mi><mi>z</mi>", "</mlongdiv>", 30), ("<mtable><mtr><mtd>", "</mtd></mtr></mtable>", 20),
    ];
    let mut stacks = Vec::new();
    for size in [128 << 10, 512 << 10, 64 << 20] {
        let work = move || {
            let fonts = bidi_font();
            shapes.map(|(open, close, depth)| {
                let root = parse(format!("<math>{}<mi>x</mi>{}</math>", open.repeat(depth), close.repeat(depth)).as_bytes()).unwrap();
                [f64::INFINITY, 60.0].map(|width| {
                    let formula = lines(&root, &fonts, &Style::new(20.0), width, None).unwrap_or_else(|error| panic!("{open}: {error}"));
                    [formula.width, formula.ascent, formula.descent]
                })
            })
        };
        stacks.push(std::thread::Builder::new().stack_size(size).spawn(work).unwrap().join().unwrap());
    }
    assert!(stacks.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn operators_in_scripts_lose_their_spacing_and_phantoms_draw_nothing() {
    let Some(fonts) = stix() else { return };
    // At level 1 a relation is spaced as an operator with no spacing at all.
    let width = |markup: &str| lay_out(&fonts, markup).unwrap().rows[0].width;
    let level = |operator: &str| format!("<math><mstyle scriptlevel='1'><mi>x</mi>{operator}<mi>y</mi></mstyle></math>");
    assert_eq!(width(&level("<mo>=</mo>")), width(&level("<mo lspace='0' rspace='0'>=</mo>")));
    // At level 0 it has thick spaces, 5/18 em each side.
    let spaced = width("<math><mi>x</mi><mo>=</mo><mi>y</mi></math>");
    let unspaced = width("<math><mi>x</mi><mo lspace='0' rspace='0'>=</mo><mi>y</mi></math>");
    assert!((spaced - unspaced - 2.0 * 5.0 / 18.0 * 20.0).abs() < 1e-9);
    let phantom = lay_out(&fonts, "<math><mphantom><mi>x</mi></mphantom></math>").unwrap();
    assert!(phantom.rows[0].width > 0.0 && phantom.rows[0].items.is_empty());
}

/// What a formula of two rows draws and where, but for empty backgrounds. Where a row is assembled in
/// another order, its last bits are others, so places are rounded.
fn two_rows(fonts: &FontStack, markup: &str) -> Vec<(Item, Point)> {
    let formula = lay_out_lines(fonts, markup, f64::INFINITY).unwrap();
    assert_eq!(formula.rows.len(), 2, "{markup}");
    let mut commands = Vec::new();
    for row in &formula.rows {
        flatten(&row.items, row.origin, &mut commands);
    }
    let rounded = |value: f64| (value * 1e6).round() / 1e6;
    let place = |at: Point| Point::new(rounded(at.x), rounded(at.y));
    let item = |item: &Item| match item {
        Item::Rect(rect, color) => {
            let (from, size) = (place(Point::new(rect.x, rect.y)), place(Point::new(rect.width, rect.height)));
            Item::Rect(Rect::new(from.x, from.y, size.x, size.y), *color)
        }
        item => item.clone(),
    };
    // The background of the operator itself, which is not seen, has no width.
    let empty = |item: &Item| matches!(item, Item::Rect(rect, _) if rect.width == 0.0);
    commands.into_iter().filter(|command| !empty(command.item)).map(|command| (item(command.item), place(command.origin))).collect()
}

/// The sign that shows where a line breaks at an invisible times is drawn as an `mo` of that sign with the
/// same style is, wherever the break puts it.
#[test]
fn a_sign_shown_at_a_line_break_has_the_style_of_its_operator() {
    let Some(fonts) = stix() else { return };
    let drawn = |markup: &str| two_rows(&fonts, markup);
    let styles = [
        "", "mathcolor='red'", "color='red'", "mathbackground='yellow'", "background='yellow'", "mathsize='150%'", "fontsize='30pt'", "mathvariant='bold'",
        "fontweight='bold'", "scriptlevel='1'", "dir='rtl'", "id='sign' mathcolor='red' mathbackground='yellow' mathsize='2em' mathvariant='bold'",
    ];
    let around = [
        "<math>@</math>",
        "<math dir='rtl'>@</math>",
        "<math><mstyle mathcolor='blue' mathsize='120%'><mrow>@</mrow></mstyle></math>",
        "<math><mrow mathbackground='silver'>@</mrow></math>",
    ];
    for style in styles {
        for around in around {
            for place in ["before", "after", "duplicate"] {
                for sign in ["\u{D7}", "\u{22C5}", "x"] {
                    let formula = |operator: String| around.replace('@', &format!("<mi>a</mi>{operator}<mi>b</mi>"));
                    let breaks = format!("{style} linebreak='newline' linebreakstyle='{place}'");
                    let shown = formula(format!("<mo {breaks} linebreakmultchar='{sign}'>&#x2062;</mo>"));
                    assert_eq!(drawn(&shown), drawn(&formula(format!("<mo {breaks}>{sign}</mo>"))), "{shown}");
                    // An `mstyle` around the operator alone does the same.
                    let within = |text: &str| formula(format!("<mstyle mathcolor='green'><mo {breaks} linebreakmultchar='{sign}'>{text}</mo></mstyle>"));
                    assert_eq!(drawn(&within("&#x2062;")), drawn(&within(sign)), "{shown}");
                }
            }
        }
    }
    // The space of an operator that is not seen is not the sign's.
    let spaced = |space: &str| drawn(&format!("<math><mi>a</mi><mo {space} linebreak='newline' linebreakstyle='duplicate' linebreakmultchar='&#xD7;'>&#x2062;</mo><mi>b</mi></math>"));
    assert_eq!(spaced("lspace='0' rspace='0'"), spaced(""));
}

/// Where the operator is in other elements, the sign is drawn as if it were there in the markup: with
/// what they add to it, once for each time the sign is, and their backgrounds the size of the sign.
#[test]
fn a_sign_shown_at_a_line_break_is_in_all_that_its_operator_is_in() {
    let Some(fonts) = stix() else { return };
    let wrappers = [
        "<mrow>@</mrow>",
        "<mrow mathbackground='yellow'>@</mrow>",
        "<mrow mathbackground='yellow'><mspace width='1em'/>@</mrow>",
        "<mstyle mathbackground='yellow' mathcolor='red' mathsize='150%'>@</mstyle>",
        "<semantics>@<annotation>times</annotation></semantics>",
        "<semantics mathbackground='yellow' mathcolor='red'>@</semantics>",
        "<maction actiontype='toggle' selection='2'><mi>x</mi>@</maction>",
        "<mphantom>@</mphantom>",
        "<mphantom mathbackground='yellow'>@</mphantom>",
        "<mpadded>@</mpadded>",
        "<mpadded width='+1em' lspace='0.5em' voffset='0.2em' mathbackground='yellow'>@</mpadded>",
        "<mpadded width='3em' height='1em' depth='1em'>@</mpadded>",
        "<msub>@<mi>f</mi></msub>",
        "<msup mathbackground='yellow'>@<mi>f</mi></msup>",
        "<msubsup>@<mi>f</mi><mn>2</mn></msubsup>",
        "<mmultiscripts>@<mi>f</mi><none/><mprescripts/><none/><mi>j</mi></mmultiscripts>",
        "<munder>@<mi>f</mi></munder>",
        "<mover mathbackground='yellow'>@<mi>f</mi></mover>",
        "<mover>@<mo>&#x2192;</mo></mover>",
        "<munderover align='left'>@<mi>f</mi><mn>2</mn></munderover>",
        "<mfrac>@<mi>f</mi></mfrac>",
        "<mfrac bevelled='true'>@<mi>f</mi></mfrac>",
        "<mrow dir='rtl'>@</mrow>",
        "<mrow dir='ltr'>@</mrow>",
        "<mrow mathbackground='yellow'>@<mtext>if</mtext></mrow>",
    ];
    let check = |wrapper: &str| {
        for dir in ["ltr", "rtl"] {
            for place in ["before", "after", "duplicate"] {
                let formula = |text: &str| {
                    let operator = format!("<mo mathbackground='silver' linebreak='newline' linebreakstyle='{place}' linebreakmultchar='&#xD7;'>{text}</mo>");
                    format!("<math dir='{dir}'><mi>a</mi>{}<mi>b</mi></math>", wrapper.replace('@', &operator))
                };
                let shown = formula("&#x2062;");
                assert_eq!(two_rows(&fonts, &shown), two_rows(&fonts, &formula("&#xD7;")), "{shown}");
            }
        }
    };
    for outer in wrappers {
        check(outer);
        for inner in wrappers {
            check(&outer.replace('@', inner));
        }
    }
}

/// An operator that a line break repeats has, in both places, the background of every element that it is
/// in: one for each, the outer behind the inner, and around what the element has on that row.
#[test]
fn an_operator_repeated_at_a_line_break_is_on_all_its_backgrounds() {
    let Some(fonts) = stix() else { return };
    // `@` is the operator, the one thing that is red. What follows the element that it ends is blue. Then
    // the backgrounds of the second row in the order they are drawn, and how many of them, from the first,
    // are behind the blue too.
    let cases: [(&str, &[&str], usize); 17] = [
        ("<mrow mathbackground='yellow'><mi>a</mi>@</mrow><mi mathcolor='blue'>b</mi>", &["yellow"], 0),
        ("<mrow mathbackground='yellow'><mi>a</mi>@<mi mathcolor='blue'>b</mi></mrow>", &["yellow"], 1),
        ("<mrow mathbackground='yellow'><mi>x</mi><mrow mathbackground='lime'><mi>a</mi>@</mrow></mrow><mi mathcolor='blue'>b</mi>", &["yellow", "lime"], 0),
        ("<mrow mathbackground='yellow'><mi>x</mi><mrow mathbackground='lime'><mi>a</mi>@</mrow><mi mathcolor='blue'>b</mi></mrow>", &["yellow", "lime"], 1),
        (
            "<mrow mathbackground='silver'><mrow mathbackground='yellow'><mi>x</mi><mrow mathbackground='lime'><mi>a</mi>@</mrow></mrow><mi mathcolor='blue'>b</mi></mrow>",
            &["silver", "yellow", "lime"],
            1,
        ),
        ("<mrow mathbackground='yellow'><mstyle mathsize='150%'><mi>a</mi>@</mstyle></mrow><mi mathcolor='blue'>b</mi>", &["yellow"], 0),
        ("<mstyle mathbackground='yellow'><mi>a</mi><mrow mathbackground='lime'>@</mrow></mstyle><mi mathcolor='blue'>b</mi>", &["yellow", "lime"], 0),
        (
            "<mrow mathbackground='yellow'><semantics mathbackground='lime'><mrow><mi>a</mi>@</mrow><annotation>a</annotation></semantics></mrow><mi mathcolor='blue'>b</mi>",
            &["yellow", "lime"],
            0,
        ),
        ("<mrow mathbackground='yellow'><mpadded mathbackground='lime' width='+1em' lspace='0.5em' height='+1em'><mi>a</mi>@</mpadded></mrow><mi mathcolor='blue'>b</mi>", &["yellow", "lime"], 0),
        ("<merror mathbackground='yellow'><mi>a</mi>@</merror><mi mathcolor='blue'>b</mi>", &["yellow"], 0),
        ("<msup><mrow mathbackground='yellow'><mrow mathbackground='lime'><mi>a</mi>@</mrow><mi mathcolor='blue'>b</mi></mrow><mn>2</mn></msup>", &["yellow", "lime"], 1),
        // The letter under the first row's part is not under the operator, or its background would hold more.
        ("<munder mathbackground='yellow'><mrow mathbackground='lime'><mi>a</mi>@</mrow><mi mathcolor='blue'>n</mi></munder><mi mathcolor='blue'>b</mi>", &["yellow", "lime"], 0),
        // What starts after the operator is not behind it.
        ("<mi>a</mi>@<mrow mathbackground='yellow'><mi mathcolor='blue'>b</mi><mi>c</mi></mrow>", &["yellow"], usize::MAX),
        ("<mi>a</mi>@<mpadded mathbackground='yellow' width='+1em' lspace='0.5em'><mi mathcolor='blue'>b</mi><mi>c</mi></mpadded>", &["yellow"], usize::MAX),
        ("<mi>a</mi>@<mi mathcolor='blue'>b</mi>", &[], 0),
        // What a phantom holds is not drawn, and its background is.
        ("<mrow mathbackground='yellow'><mphantom><mi>a</mi>@</mphantom></mrow><mi mathcolor='blue'>b</mi>", &["yellow"], 0),
        ("<mphantom><mrow mathbackground='yellow'><mi>a</mi>@</mrow></mphantom><mi mathcolor='blue'>b</mi>", &[], 0),
    ];
    let contains = |outer: &Rect, inner: &Rect| outer.x <= inner.x + 1e-6 && outer.y <= inner.y + 1e-6 && outer.max_x() + 1e-6 >= inner.max_x() && outer.max_y() + 1e-6 >= inner.max_y();
    for (body, expected, shared) in cases {
        for dir in ["ltr", "rtl"] {
            for (text, sign) in [("+", ""), ("&#x2212;", ""), ("&#x2062;", "linebreakmultchar='&#xD7;'")] {
                let operator = format!("<mo mathcolor='red' linebreak='newline' linebreakstyle='duplicate' {sign}>{text}</mo>");
                let markup = format!("<math dir='{dir}'>{}</math>", body.replace('@', &operator));
                let formula = lay_out_lines(&fonts, &markup, f64::INFINITY).unwrap();
                assert_eq!(formula.rows.len(), 2, "{markup}");
                let mut commands = Vec::new();
                flatten(&formula.rows[1].items, Point::default(), &mut commands);
                let mut backgrounds = Vec::new();
                let (mut copy, mut rest) = (None, None);
                for command in &commands {
                    match command.item {
                        Item::Rect(rect, color) => backgrounds.push((*color, rect.offset(command.origin.x, command.origin.y))),
                        Item::Glyphs(run) if run.color == Color::parse("red").unwrap() => copy = Some(run.ink.offset(command.origin.x, command.origin.y)),
                        Item::Glyphs(run) if run.color == Color::parse("blue").unwrap() => rest = Some(run.ink.offset(command.origin.x, command.origin.y)),
                        _ => {}
                    }
                }
                let colors: Vec<Color> = expected.iter().map(|name| Color::parse(name).unwrap()).collect();
                assert_eq!(backgrounds.iter().map(|(color, _)| *color).collect::<Vec<_>>(), colors, "{markup}");
                assert_eq!(copy.is_none(), markup.contains("mphantom"), "{markup}");
                let rest = rest.unwrap();
                for (index, (_, rect)) in backgrounds.iter().enumerate() {
                    let apart = |ink: &Rect| if dir == "ltr" { rect.max_x() <= ink.x + 1.0 || ink.max_x() <= rect.x } else { ink.max_x() <= rect.x + 1.0 || rect.max_x() <= ink.x };
                    if let Some(copy) = &copy {
                        assert!(if shared == usize::MAX { apart(copy) } else { contains(rect, copy) }, "{markup}: {rect:?} and the operator at {copy:?}");
                    }
                    assert!(if index < shared { contains(rect, &rest) } else { apart(&rest) }, "{markup}: {rect:?} and the rest at {rest:?}");
                    if index > 0 {
                        assert!(contains(&backgrounds[index - 1].1, rect), "{markup}: {backgrounds:?}");
                    }
                }
            }
        }
    }
}

/// An operator that a break repeats and the sign of one that starts the next row are each on the
/// backgrounds of the elements they are in, and no other's.
#[test]
fn a_repeated_operator_and_a_sign_beside_it_keep_their_own_backgrounds() {
    let Some(fonts) = stix() else { return };
    for dir in ["ltr", "rtl"] {
        let markup = format!(
            "<math dir='{dir}'><mrow mathbackground='yellow'><mi>a</mi><mo linebreak='newline' linebreakstyle='duplicate'>+</mo></mrow>\
             <mrow mathbackground='lime'><mo linebreak='newline' linebreakmultchar='&#xD7;'>&#x2062;</mo><mi>b</mi></mrow></math>"
        );
        let formula = lay_out_lines(&fonts, &markup, f64::INFINITY).unwrap();
        assert_eq!(formula.rows.len(), 2, "{markup}");
        let mut commands = Vec::new();
        flatten(&formula.rows[1].items, Point::default(), &mut commands);
        let mut glyphs: Vec<Rect> = commands.iter().filter_map(|command| if let Item::Glyphs(run) = command.item { Some(run.ink.offset(command.origin.x, command.origin.y)) } else { None }).collect();
        glyphs.sort_by(|a, b| if dir == "ltr" { a.x.total_cmp(&b.x) } else { b.x.total_cmp(&a.x) });
        assert_eq!(glyphs.len(), 3, "{markup}");
        for (color, on) in [("yellow", [true, false, false]), ("lime", [false, true, true])] {
            let color = Color::parse(color).unwrap();
            let found: Vec<Rect> = commands.iter().filter_map(|command| if let Item::Rect(rect, fill) = command.item { (*fill == color).then(|| rect.offset(command.origin.x, command.origin.y)) } else { None }).collect();
            assert_eq!(found.len(), 1, "{markup}");
            for (glyph, on) in glyphs.iter().zip(on) {
                let middle = glyph.x + glyph.width / 2.0;
                assert_eq!(found[0].x < middle && middle < found[0].max_x(), on, "{markup}: {glyph:?} on {:?}", found[0]);
            }
        }
    }
}

/// The copies of operators cost no more than what they are in, with many rows, and with many
/// elements around each.
#[test]
fn repeated_operators_in_many_backgrounds_take_little_time() {
    let Some(fonts) = stix() else { return };
    for (count, depth) in [(400, 1), (40, 40), (4, 60)] {
        for breaks in ["linebreak='newline'", "linebreak='goodbreak'"] {
            let group = format!("{}<mi>a</mi><mo {breaks} linebreakstyle='duplicate'>+</mo>{}", "<mrow mathbackground='yellow'>".repeat(depth), "</mrow>".repeat(depth));
            let markup = format!("<math>{}<mi>b</mi></math>", group.repeat(count));
            let start = cpu_time();
            lay_out_lines(&fonts, &markup, 200.0).unwrap();
            assert!((cpu_time() - start).as_secs_f64() < 5.0, "{count} in {depth}, {breaks}");
        }
    }
}

/// The width of a table that still has room to wrap is not its minimum.
#[test]
fn wrapped_tables_report_their_narrowest_width() {
    let Some(fonts) = stix() else { return };
    let golden: Value = serde_json::from_str(&common::golden::read("layout.json")).unwrap();
    for id in ["wrap-table", "wrap-table-aligned", "wrap-table-fit", "wrap-table-nested"] {
        let case = golden["cases"].as_array().unwrap().iter().find(|case| case["id"] == id).unwrap();
        let markup = case["markup"].as_str().unwrap();
        let wrapped = lay_out_lines(&fonts, markup, case["maximumWidth"].as_f64().unwrap()).unwrap();
        let minimum = lay_out_lines(&fonts, markup, 0.0).unwrap().width;
        let reported = wrapped.widest_unbreakable_width;
        assert!(minimum < lay_out_lines(&fonts, markup, f64::INFINITY).unwrap().width, "{id}");
        assert!((reported - minimum).abs() < 0.002, "{id}: reported {reported}, minimum {minimum}");
        let exact = lay_out_lines(&fonts, markup, reported).unwrap();
        assert!(exact.width <= reported + 0.002, "{id}: {} at {reported}", exact.width);
    }
}

/// A row has the width that breaking counted for it, where the sign with what is around it takes the place
/// of what is around the operator alone.
#[test]
fn rows_with_signs_in_other_elements_fit_their_line() {
    let Some(fonts) = stix() else { return };
    for wrapper in ["<msub>@<mi>f</mi></msub>", "<mmultiscripts>@<mprescripts/><none/><mi>f</mi></mmultiscripts>", "<mpadded width='2em' lspace='-1em'>@</mpadded>", "<mover>@<mi>j</mi></mover>"] {
        for dir in ["ltr", "rtl"] {
            for place in ["before", "after", "duplicate"] {
                let operator = wrapper.replace('@', &format!("<mo linebreakstyle='{place}' linebreakmultchar='&#xD7;'>&#x2062;</mo>"));
                let markup = format!("<math dir='{dir}'><mi>f</mi>{}</math>", format!("{operator}<mi>j</mi>").repeat(6));
                let least = lay_out_lines(&fonts, &markup, 0.0).unwrap().widest_unbreakable_width;
                for step in 0..20 {
                    let width = least + f64::from(step) * 5.0;
                    let formula = lay_out_lines(&fonts, &markup, width).unwrap();
                    assert!(formula.width <= width + 0.002, "{markup} at {width}: {}", formula.width);
                }
                assert!(lay_out_lines(&fonts, &markup, least).unwrap().rows.len() > 1);
            }
        }
    }
}

/// A sign is laid out once for each element around it, however deep they and their scripts are.
#[test]
fn a_sign_deep_in_scripts_of_signs_takes_no_more_than_its_depth() {
    let Some(fonts) = stix() else { return };
    let operator = "<mo linebreak='newline' linebreakmultchar='&#xD7;'>&#x2062;</mo>";
    let mut markup = "<mi>x</mi>".to_string();
    for _ in 0..28 {
        markup = format!("<msub>{operator}<mrow><mi>a</mi>{markup}</mrow></msub>");
    }
    let start = cpu_time();
    lay_out_lines(&fonts, &format!("<math><mi>a</mi>{markup}<mi>b</mi></math>"), 100.0).unwrap();
    assert!((cpu_time() - start).as_secs_f64() < 2.0);
}

/// Large operators use the uncorrected glyph advance, and their lower scripts tuck
/// in by the italic correction. Spaces isolate the advance from corner kerns.
#[test]
fn large_operator_scripts_use_the_glyph_advance() {
    let Some(fonts) = stix() else { return };
    let face = fonts.primary();
    let table = face.math_table(None).unwrap();
    let scale = 20.0 / face.units_per_em();
    let near = |actual: f64, expected: f64| assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
    for operator in ['∫', '∮', '∬', '∑', '∏'] {
        for display in ["inline", "block"] {
            let base = format!("<mo lspace='0' rspace='0' mathbackground='red'>{operator}</mo>");
            let wrap = |formula: &str| format!("<math display='{display}'>{formula}</math>");
            let bare = lay_out(&fonts, &wrap(&base)).unwrap();
            let glyph = face.glyph(operator).unwrap();
            let glyph = if display == "block" {
                table.construction(glyph, true, None).unwrap().variants.last().unwrap().glyph
            } else {
                glyph
            };
            let advance = face.advance(glyph).unwrap() * scale;
            let italic = table.italics_correction(glyph, None).unwrap_or(0.0) * scale;
            near(bare.rows[0].width, advance);

            let sub = "<mspace width='1em' height='1ex' mathbackground='blue'/>";
            let sup = "<mspace width='1em' height='1ex' mathbackground='green'/>";
            for expression in [
                format!("<msub>{base}{sub}</msub>"),
                format!("<msup>{base}{sup}</msup>"),
                format!("<msubsup>{base}{sub}{sup}</msubsup>"),
                format!("<mmultiscripts><mrow>{base}</mrow>{sub}{sup}</mmultiscripts>"),
                format!("<msubsup>{base}<mrow>{sub}</mrow><mrow>{sup}</mrow></msubsup>"),
            ] {
                let formula = lay_out(&fonts, &wrap(&expression)).unwrap();
                let rects = backgrounds(&formula.rows[0], Point::new(0.0, 0.0), &HashMap::new());
                let left = |name| rects.iter().find(|(color, _)| *color == Color::parse(name).unwrap()).map(|(_, rect)| rect[0]);
                let origin = left("red").unwrap();
                if expression.contains(sub) {
                    near(left("blue").unwrap() - origin, advance - italic);
                }
                if expression.contains(sup) {
                    near(left("green").unwrap() - origin, advance);
                }
            }
        }
    }
}

/// A sign after a product is a sign, and a product with nothing before it has no space, as with a sum
/// (TeX's rule 5), though MathML Core gives a product less space than a sum.
#[test]
fn signs_follow_products_as_they_follow_sums() {
    let Some(fonts) = stix() else { return };
    let width = |children: &str| lay_out(&fonts, &format!("<math>{children}</math>")).unwrap().rows[0].width;
    let em = 20.0 / 18.0;
    let space = |before: &str, operator: &str, after: &str| {
        let operator = |attributes: &str| format!("{before}<mo{attributes}>{operator}</mo>{after}");
        width(&operator("")) - width(&operator(" lspace='0' rspace='0'"))
    };
    let near = |value: f64, eighteenths: f64, what: &str| assert!((value - eighteenths * em).abs() < 1e-9, "{what}: {value}");
    for (operator, each) in [("+", 4.0), ("×", 3.0), ("⋅", 3.0), ("÷", 4.0)] {
        near(space("<mi>a</mi>", operator, "<mi>b</mi>"), 2.0 * each, operator);
        near(space("", operator, "<mi>b</mi>"), 0.0, &format!("leading {operator}"));
        near(space(&format!("<mi>a</mi><mo>{operator}</mo>"), "−", "<mi>b</mi>"), 0.0, &format!("minus after {operator}"));
    }
    // A percent sign ends an operand: the minus after it takes away.
    near(space("<mn>5</mn><mo>%</mo>", "−", "<mi>b</mi>"), 8.0, "minus after a percentage");
}

/// An even number of bars within one pair of brackets are absolute values; an odd one divides.
#[test]
fn bars_pair_within_their_brackets() {
    let Some(fonts) = stix() else { return };
    // One letter for each child: `<` and `>` are bars that open and close, `:` one that divides, and
    // `|` one whose form the row is to find.
    let measure = |row: &str| {
        let children: String = row
            .chars()
            .map(|c| match c {
                '<' => "<mo form='prefix'>|</mo>".to_string(),
                '>' => "<mo form='postfix'>|</mo>".to_string(),
                ':' => "<mo form='infix'>|</mo>".to_string(),
                '/' => "<mfrac><mi>p</mi><mi>q</mi></mfrac>".to_string(),
                '2' => "<mn>2</mn>".to_string(),
                'a'..='z' => format!("<mi>{c}</mi>"),
                _ => format!("<mo>{c}</mo>"),
            })
            .collect();
        let root = lay_out(&fonts, &format!("<math><mrow>{children}</mrow></math>")).unwrap().rows.remove(0);
        (root.width, root.ascent, root.descent)
    };
    for (row, meant) in [
        ("|x|+|y|", "<x>+<y>"),
        ("2|x|", "2<x>"),
        ("|x|-2", "<x>-2"),
        ("a+|/|+b", "a+</>+b"),
        ("||x||", "<>x<>"),
        ("{x|x=2}", "{x:x=2}"),
        ("{/|x=2}", "{/:x=2}"),
        ("p(a|b)=p(b|a)", "p(a:b)=p(b:a)"),
        ("|p(a|b)|", "<p(a:b)>"),
        ("{x||x|=2}", "{x::x:=2}"),
    ] {
        assert_eq!(measure(row), measure(meant), "{row}");
    }
    // A bar with a script closes; one with a form or spacing of its own is left as it is, uncounted.
    let width = |children: &str| lay_out(&fonts, &format!("<math><mrow>{children}</mrow></math>")).unwrap().rows[0].width;
    let squared = |open: &str, close: &str| format!("<mn>2</mn><mo{open}>|</mo><mi>x</mi><msup><mo{close}>|</mo><mn>2</mn></msup><mo>+</mo><mi>y</mi>");
    assert_eq!(width(&squared("", "")), width(&squared(" form='prefix'", " form='postfix'")));
    let spaced = |bar: &str| format!("<mi>x</mi><mo lspace='1em' rspace='1em'>|</mo><mi>y</mi>{bar}<mi>z</mi>");
    assert_eq!(width(&spaced("<mo>|</mo>")), width(&spaced("<mo form='infix'>|</mo>")));
}

#[test]
fn colors_lengths_and_variants() {
    use math_motif::internals::length::{Length, Unit, flag};
    use math_motif::internals::variant::Variant;
    let rgba = |value: &str| Color::parse(value).map(|c| [c.red, c.green, c.blue, c.alpha].map(|channel| (channel * 255.0).round() as u8));
    assert_eq!(rgba("#c00"), Some([0xCC, 0, 0, 0xFF]));
    assert_eq!(rgba("#11223344"), Some([0x11, 0x22, 0x33, 0x44]));
    assert_eq!(rgba(" Navy "), Some([0, 0, 0x80, 0xFF]));
    assert_eq!(rgba("transparent"), Some([0, 0, 0, 0]));
    assert_eq!(rgba("#ff08"), Some([0xFF, 0xFF, 0, 0x88]));
    for invalid in ["#12", "#12345", "#1234567", "#123456789", "#ggg", "ff0000", "# f00", "#f 0", "#+ff", "#-0000000", "#+123", "red;", "", "#"] {
        assert_eq!(rgba(invalid), None, "{invalid:?}");
    }

    let points = |value: &str| Length::parse(value).and_then(|length| length.resolve(20.0, 10.0, Some(50.0), None));
    assert_eq!(points("2em"), Some(40.0));
    assert_eq!(points("1ex"), Some(10.0));
    assert_eq!(points("12pt"), Some(16.0));
    assert_eq!(points("1in"), Some(96.0));
    assert_eq!(points("50%"), Some(25.0));
    assert_eq!(points("2"), Some(100.0));
    assert!((points("thickmathspace").unwrap() - 20.0 * 5.0 / 18.0).abs() < 1e-12);
    assert!((points("negativethinmathspace").unwrap() + 20.0 * 3.0 / 18.0).abs() < 1e-12);
    assert_eq!(points("1e3em"), None);
    assert_eq!(points("1..2em"), None);
    assert_eq!(points("100000em"), Some(20_000.0), "bounded to 1000 em");
    assert_eq!(Length::parse("0").unwrap().resolve(20.0, 10.0, None, None), Some(0.0));
    assert_eq!(Length::parse("2").unwrap().resolve(20.0, 10.0, None, None), None);
    let relative = Length::parse("+50%width").unwrap();
    assert_eq!((relative.unit, relative.relative, relative.value), (Unit::Width, true, 0.5));
    assert_eq!(flag(Some(" TRUE ")), Some(true));
    assert_eq!(flag(Some("yes")), None);

    for (value, expected) in [
        ("1px", 1.0), ("3pt", 4.0), ("1pc", 16.0), ("2.54cm", 96.0), ("25.4mm", 96.0), ("101.6q", 96.0), (".5em", 10.0), ("1EM", 20.0),
        (" 1em ", 20.0), ("0px", 0.0), ("+1em", 20.0), ("-1em", -20.0), ("-25%", -12.5), ("veryverythinmathspace", 20.0 / 18.0),
        ("veryverythickmathspace", 140.0 / 18.0), ("negativeveryverythickmathspace", -140.0 / 18.0),
    ] {
        assert!((points(value).unwrap_or(f64::NAN) - expected).abs() < 1e-9, "{value}");
    }
    for invalid in [
        "", " ", "em", "px", "1 2em", "1e3px", "1,5em", "--1em", "+-1em", "+ 1em", ".", "1furlong", "0x10px", "\u{661}em", "1em;", "calc(1em)", "NaN",
        "infinity",
    ] {
        assert!(Length::parse(invalid).is_none(), "{invalid:?}");
    }
    assert!(Length::parse(&format!("{}px", "1".repeat(64))).is_none());
    // A percentage and a pseudo-unit are nothing without what they are of, zero or not.
    for value in ["50%", "0%", "0width", "0height", "0depth", "2width"] {
        assert_eq!(Length::parse(value).unwrap().resolve(20.0, 9.0, None, None), None, "{value}");
    }
    let content = math_motif::internals::length::Content { width: 10.0, height: 6.0, depth: 4.0 };
    for (value, expected) in [
        ("2width", 20.0), ("0.5height", 3.0), ("3depth", 12.0), ("50%width", 5.0), ("150%height", 9.0), ("25% depth", 1.0), ("+50%width", 5.0),
        ("-2width", -20.0),
    ] {
        assert_eq!(Length::parse(value).unwrap().resolve(20.0, 9.0, Some(100.0), Some(content)), Some(expected), "{value}");
    }
    assert_eq!([Some("false"), Some("1"), Some(""), None].map(flag), [Some(false), None, None, None]);

    // Latin, Greek and digits, with the Letterlike holes.
    assert_eq!(Variant::Italic.apply("ah\u{3B1}\u{2202}\u{131}2"), "\u{1D44E}\u{210E}\u{1D6FC}\u{1D715}\u{1D6A4}2");
    assert_eq!(Variant::DoubleStruck.apply("R1z"), "\u{211D}\u{1D7D9}\u{1D56B}");
    assert_eq!(Variant::from_attribute(" Bold-Fraktur "), Some(Variant::BoldFraktur));
    assert_eq!(Variant::from_attribute("bold fraktur"), None);
    // Arabic, which MathML Core maps to the Mathematical Alphabetic Symbols block.
    assert_eq!(Variant::Initial.apply("\u{628}"), "\u{1EE21}");
    assert_eq!(Variant::Looped.apply("\u{627}"), "\u{1EE80}");
    assert_eq!(Variant::DoubleStruck.apply("\u{628}"), "\u{1EEA1}");
    assert_eq!(Variant::Tailed.apply("x"), "x");
}

/// The generated tables agree with the layout of Unicode's Mathematical Alphanumeric Symbols: each style's
/// letters in order from its first, but for the holes that Letterlike Symbols fill.
#[test]
fn generated_variants_agree_with_the_order_of_the_block() {
    use math_motif::internals::variant::Variant;
    let styles: [(Variant, Option<u32>, Option<u32>, Option<u32>); 13] = [
        (Variant::Bold, Some(0x1D400), Some(0x1D6A8), Some(0x1D7CE)),
        (Variant::Italic, Some(0x1D434), Some(0x1D6E2), None),
        (Variant::BoldItalic, Some(0x1D468), Some(0x1D71C), None),
        (Variant::Script, Some(0x1D49C), None, None),
        (Variant::BoldScript, Some(0x1D4D0), None, None),
        (Variant::Fraktur, Some(0x1D504), None, None),
        (Variant::DoubleStruck, Some(0x1D538), None, Some(0x1D7D8)),
        (Variant::BoldFraktur, Some(0x1D56C), None, None),
        (Variant::SansSerif, Some(0x1D5A0), None, Some(0x1D7E2)),
        (Variant::BoldSansSerif, Some(0x1D5D4), Some(0x1D756), Some(0x1D7EC)),
        (Variant::SansSerifItalic, Some(0x1D608), None, None),
        (Variant::SansSerifBoldItalic, Some(0x1D63C), Some(0x1D790), None),
        (Variant::Monospace, Some(0x1D670), None, Some(0x1D7F6)),
    ];
    let holes: [(u32, u32); 24] = [
        (0x1D455, 0x210E), (0x1D49D, 0x212C), (0x1D4A0, 0x2130), (0x1D4A1, 0x2131), (0x1D4A3, 0x210B), (0x1D4A4, 0x2110),
        (0x1D4A7, 0x2112), (0x1D4A8, 0x2133), (0x1D4AD, 0x211B), (0x1D4BA, 0x212F), (0x1D4BC, 0x210A), (0x1D4C4, 0x2134),
        (0x1D506, 0x212D), (0x1D50B, 0x210C), (0x1D50C, 0x2111), (0x1D515, 0x211C), (0x1D51D, 0x2128), (0x1D53A, 0x2102),
        (0x1D53F, 0x210D), (0x1D545, 0x2115), (0x1D547, 0x2119), (0x1D548, 0x211A), (0x1D549, 0x211D), (0x1D551, 0x2124),
    ];
    let greek = |value: u32| -> Option<u32> {
        match value {
            0x391..=0x3A9 if value != 0x3A2 => Some(value - 0x391),
            0x3F4 => Some(17),
            0x2207 => Some(25),
            0x3B1..=0x3C9 => Some(26 + value - 0x3B1),
            0x2202 => Some(51),
            0x3F5 => Some(52),
            0x3D1 => Some(53),
            0x3F0 => Some(54),
            0x3D5 => Some(55),
            0x3F1 => Some(56),
            0x3D6 => Some(57),
            _ => None,
        }
    };
    let mut checked = 0;
    let mut extras = Vec::new();
    for (variant, latin, greek_start, digits) in styles {
        for value in (0x30..0x7B).chain(0x391..0x3FF).chain([0x131, 0x237, 0x2202, 0x2207]) {
            let mapped = match value {
                0x41..=0x5A => latin.map(|start| start + value - 0x41),
                0x61..=0x7A => latin.map(|start| start + 26 + value - 0x61),
                0x30..=0x39 => digits.map(|start| start + value - 0x30),
                0x131 if variant == Variant::Italic => Some(0x1D6A4),
                0x237 if variant == Variant::Italic => Some(0x1D6A5),
                _ => greek(value).and_then(|index| greek_start.map(|start| start + index)),
            };
            let expected = mapped.map(|mapped| holes.iter().find(|&&(hole, _)| hole == mapped).map_or(mapped, |&(_, filled)| filled));
            let character = char::from_u32(value).unwrap();
            let actual = variant.apply_char(character);
            match expected.and_then(char::from_u32) {
                Some(expected) => assert_eq!(actual, expected, "{variant:?} U+{value:04X}"),
                // Core also maps the bold digammas, which stand apart from the other Greek letters.
                None if actual != character => extras.push((variant, character, actual)),
                None => {}
            }
            checked += 1;
        }
    }
    assert!(checked > 1000);
    assert_eq!(extras, [(Variant::Bold, '\u{3DC}', '\u{1D7CA}'), (Variant::Bold, '\u{3DD}', '\u{1D7CB}')]);
}

#[test]
fn stretching_bounds_and_drawn_fences() {
    let Some(fonts) = stix() else { return };
    let height = |markup: &str| {
        let root = lay_out(&fonts, markup).unwrap().rows.remove(0);
        root.ascent + root.descent
    };
    // MathML Core 3.2.4.3: a maxsize below the minsize is the minsize.
    let lone = height("<math><mo minsize='3em' maxsize='1em'>(</mo></math>");
    assert!(lone >= 60.0, "{lone}");
    // However tall the content, a fence is no more than 200 em.
    let huge = height("<math><mo>(</mo><mspace height='100000pt'/><mo>)</mo></math>");
    assert!(huge <= 100_000.0 + 1.0);

    // A font with no MATH table draws its fences, as tall as their content.
    let Some(Sans { fonts, .. }) = sans() else { return };
    let root = lay_out(&fonts, "<math><mo>(</mo><mspace width='10pt' height='30pt' depth='10pt'/><mo>]</mo><mo>&#x2191;</mo></math>").unwrap().rows.remove(0);
    fn paths(items: &[Item], count: &mut usize) {
        for item in items {
            match item {
                Item::Path { .. } => *count += 1,
                Item::Group { items, .. } => paths(items, count),
                _ => {}
            }
        }
    }
    let mut count = 0;
    paths(&root.items, &mut count);
    assert_eq!(count, 3);
    assert!(root.ascent + root.descent >= 40.0 * 0.901, "{} {}", root.ascent, root.descent);
}

#[test]
fn enclosures_and_errors_draw_their_frames() {
    let Some(fonts) = stix() else { return };
    let paths = |markup: &str| {
        let formula = lay_out(&fonts, markup).unwrap();
        let mut found = Vec::new();
        fn walk(items: &[Item], found: &mut Vec<(Color, f64)>) {
            for item in items {
                match item {
                    Item::Path { path, color, .. } => found.push((*color, path.bounds().unwrap().width)),
                    Item::Group { items, .. } => walk(items, found),
                    _ => {}
                }
            }
        }
        walk(&formula.rows[0].items, &mut found);
        (formula.rows[0].width, found)
    };
    // A box's stroke is centered half a stroke inside the box's edges.
    let (width, found) = paths("<math><menclose notation='box'><mi>x</mi></menclose></math>");
    assert_eq!(found.len(), 1);
    assert!(found[0].0 == Color::BLACK && found[0].1 < width && found[0].1 > width - 2.0);
    let (_, found) = paths("<math><merror><mi>x</mi></merror></math>");
    assert_eq!(found.len(), 1);
    assert!(found[0].0.red > 0.8 && found[0].0.green == 0.0);
    // Unknown notations draw nothing and leave the content unpadded.
    let (width, found) = paths("<math><menclose notation='no-such-notation'><mi>x</mi></menclose></math>");
    assert!(found.is_empty() && width == lay_out(&fonts, "<math><mi>x</mi></math>").unwrap().rows[0].width);
}

/// A formula at 100 points, with the ends of each of its stroked lines, their thickness, and the heights of its bars.
struct Struck {
    root: Row,
    lines: Vec<(Vec<Point>, f64)>,
    bars: Vec<(f64, f64)>,
}

fn struck(fonts: &FontStack, body: &str) -> Struck {
    let root = layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), fonts, &Style::new(100.0)).unwrap().rows.remove(0);
    let (mut commands, mut lines, mut bars) = (Vec::new(), Vec::new(), Vec::new());
    flatten(&root.items, Point::new(0.0, 0.0), &mut commands);
    for command in &commands {
        match command.item {
            Item::Path { path, line_width, .. } => {
                let ends = path.elements.iter().filter_map(|element| match element {
                    PathElement::MoveTo(at) | PathElement::LineTo(at) => Some(Point::new(at.x + command.origin.x, at.y + command.origin.y)),
                    PathElement::Close => None,
                    other => panic!("{other:?}"),
                });
                lines.push((ends.collect(), *line_width));
            }
            Item::Rect(rect, _) if rect.width > 0.0 => bars.push((command.origin.y + rect.y, command.origin.y + rect.max_y())),
            _ => {}
        }
    }
    Struck { root, lines, bars }
}

#[test]
fn diagonal_strikes_pass_their_content() {
    let Some(fonts) = stix() else { return };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let strike = |content: &str| {
        let found = struck(&fonts, &format!("<menclose notation='updiagonalstrike'>{content}</menclose>")).lines;
        let [(ends, thickness)] = &found[..] else { panic!("{found:?}") };
        (ends[1].x - ends[0].x, ends[1].y - ends[0].y, *thickness)
    };
    // One character, in any grouping: 0.2 em more above and below, and no more at the sides.
    for content in ["<mi>x</mi>", "<mn>1</mn>", "<mrow><mstyle><mi>x</mi></mstyle></mrow>"] {
        let (plain, (run, rise, thickness)) = (struck(&fonts, content).root, strike(content));
        let (width, height) = (plain.width, plain.height());
        assert!(run <= width && run > width - 10.0, "{content} {run} {width}");
        assert!(rise > height + 30.0 && rise <= height + 40.0, "{content} {rise} {height}");
        assert!(near(thickness, 4.6), "{thickness}");
    }
    // Anything wider: 0.2 em more at each end, on the slope of its corners.
    let (run, rise, _) = strike("<mspace width='3em' height='4em'/>");
    assert!(near(run, 300.0 + 24.0 - 6.8) && near(rise, 400.0 + 32.0 - 6.8), "{run} {rise}");
    // A frame's corners, or an arrow's ends, are the strike's ends too.
    for other in ["box", "updiagonalarrow"] {
        let found = struck(&fonts, &format!("<menclose notation='updiagonalstrike {other}'><mspace width='3em' height='4em'/></menclose>")).lines;
        let ends = &found.last().unwrap().0;
        let (run, rise) = (ends[1].x - ends[0].x, ends[1].y - ends[0].y);
        let pad = if other == "box" { 2.0 * 20.4 } else { 0.0 };
        assert!(near(run, 300.0 + pad - 6.8) && near(rise, 400.0 + pad - 6.8), "{other} {run} {rise}");
    }
}

#[test]
fn strikes_leave_room_above_and_below_and_do_not_move_their_neighbors() {
    let Some(fonts) = stix() else { return };
    let strike = |content: &str| format!("<menclose notation='updiagonalstrike downdiagonalstrike'>{content}</menclose>");
    let group = "<mrow><mo>(</mo><mi>x</mi><mo>−</mo><mn>1</mn><mo>)</mo></mrow>";
    for content in ["<mi>x</mi>", "<mn>25</mn>", group] {
        // Between two spaces wide enough for the ends.
        let between = |content: &str| struck(&fonts, &format!("<mspace width='1em'/>{content}<mspace width='1em'/>")).root;
        let (plain, struck_out) = (between(content), between(&strike(content)));
        assert!((plain.width - struck_out.width).abs() < 1e-6, "{content}");
        assert!(struck_out.ascent > plain.ascent && struck_out.descent > plain.descent, "{content}");
        // In a fraction the strikes stay clear of the bar.
        let fraction = struck(&fonts, &format!("<mfrac>{0}{0}</mfrac>", strike(content)));
        let ([(over, _), (under, _)], [(bottom, top)]) = (&fraction.lines[..], &fraction.bars[..]) else { panic!("{content}") };
        assert!(over.iter().all(|end| end.y > top + 2.3) && under.iter().all(|end| end.y < bottom - 2.3), "{content}");
    }
}

#[test]
fn a_strike_on_the_base_of_scripts_stays_out_of_them() {
    let Some(fonts) = stix() else { return };
    let group = "<mrow><mo>(</mo><mi>x</mi><mo>−</mo><mn>1</mn><mo>)</mo></mrow>";
    let space = "<mspace width='1em' height='0.5em' mathbackground='red'/>";
    for content in ["<mi>x</mi>", "<mn>25</mn>", group] {
        let base = format!("<menclose notation='updiagonalstrike downdiagonalstrike'>{content}</menclose>");
        let width = struck(&fonts, content).root.width;
        for base in [base.clone(), format!("<mrow><mstyle>{base}</mstyle></mrow>")] {
            for formula in [format!("<msup>{base}{space}</msup>"), format!("<msub>{base}{space}</msub>"), format!("<msubsup>{base}{space}{space}</msubsup>"),
                            format!("<mmultiscripts>{base}{space}{space}</mmultiscripts>")] {
                let found = struck(&fonts, &formula);
                let ends = &found.lines[0].0;
                assert!(ends.len() == 4 && ends.iter().all(|end| end.x > 0.0 && end.x < width), "{formula} {ends:?}");
            }
        }
        // Scripts inside the strike are struck with the rest, past their far side.
        let whole = format!("<msup>{content}{space}</msup>");
        let plain = struck(&fonts, &whole).root.width;
        let ends = struck(&fonts, &format!("<menclose notation='updiagonalstrike'>{whole}</menclose>")).lines[0].0.clone();
        assert!(ends[1].x - ends[0].x > plain + 10.0, "{content}");
    }
}

#[test]
fn all_strikes_are_thin() {
    // Latin Modern Math's own lines are thinner still.
    for (file, thickness) in [("Supplemental/STIXTwoMath.otf", 4.6), ("latinmodern-math.otf", 4.0)] {
        let Some(data) = common::read_system_font(file) else { continue };
        let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
        for notation in ["updiagonalstrike", "downdiagonalstrike", "horizontalstrike", "verticalstrike"] {
            for body in [format!("<menclose notation='{notation}'><mi>x</mi></menclose>"),
                         format!("<mstack><mscarries crossout='{notation}'><mn>1</mn></mscarries><mn>2</mn></mstack>")] {
                let found = struck(&fonts, &body).lines;
                assert!(found.iter().any(|(_, width)| (width - thickness).abs() < 1e-6), "{body} {found:?}");
            }
        }
    }
}

#[test]
fn northeast_arrows_and_phasor_angles() {
    let Some(fonts) = stix() else { return };
    let lay = |notation: &str, content: &str, rtl: bool| {
        let dir = if rtl { " dir='rtl'" } else { "" };
        lay_out(&fonts, &format!("<math{dir}><menclose notation='{notation}'>{content}</menclose></math>")).unwrap().rows.remove(0)
    };
    fn strokes(items: &[Item], found: &mut Vec<PathElement>) {
        for item in items {
            match item {
                Item::Path { path, .. } => found.extend(path.elements.iter().cloned()),
                Item::Group { items, .. } => strokes(items, found),
                _ => {}
            }
        }
    }
    let drawn = |root: &Row| {
        let mut found = Vec::new();
        strokes(&root.items, &mut found);
        format!("{} {} {} {found:?}", root.width, root.ascent, root.descent)
    };
    for rtl in [false, true] {
        for names in ["northeastarrow", "updiagonalarrow northeastarrow", "northeastarrow northeastarrow"] {
            assert_eq!(drawn(&lay(names, "<mi>x</mi>", rtl)), drawn(&lay("updiagonalarrow", "<mi>x</mi>", rtl)), "{names} {rtl}");
        }
        // Content of no size, ordinary content and content far taller than it is wide.
        for (width, height) in [(0.0, 0.0), (40.0, 10.0), (10.0, 400.0)] {
            let root = lay("phasorangle", &format!("<mspace width='{width}pt' height='{height}pt'/>"), rtl);
            let mut found = Vec::new();
            strokes(&root.items, &mut found);
            let [PathElement::MoveTo(top), PathElement::LineTo(vertex), PathElement::LineTo(end)] = found[..] else { panic!("{found:?}") };
            // Distances from the leading edge, which is at the right in a right-to-left formula.
            let from_leading = |x: f64| if rtl { root.width - x } else { x };
            let (top_x, vertex_x, end_x) = (from_leading(top.x), from_leading(vertex.x), from_leading(end.x));
            assert!(vertex.y == end.y && vertex.y < 0.0 && top.y > height, "{found:?}");
            assert!(vertex_x > 0.0 && vertex_x < top_x && top_x < end_x && end_x < root.width, "{found:?}");
            assert!(top.y - vertex.y >= 10.0 && top_x - vertex_x <= 15.0, "{found:?}");
            // The content starts past the whole slanted side and ends inside the line under it.
            // The padding after the content is three strokes or 0.12 em, as before it.
            let stroke = 2.0 * (root.width - end_x);
            let content_start = root.width - (3.0 * stroke).max(2.4) - width;
            assert!(content_start - (top_x + stroke / 2.0) > 1.0, "{content_start} {top_x}");
        }
        // The angle is added to what a frame draws, and the arrow keeps it in one box.
        for names in ["phasorangle box", "phasorangle circle", "phasorangle northeastarrow", "longdiv phasorangle"] {
            let (both, alone) = (lay(names, "<mi>x</mi>", rtl), lay("phasorangle", "<mi>x</mi>", rtl));
            assert!(both.width >= alone.width, "{names}");
        }
    }
    let (left, right) = (lay("phasorangle", "<mi>x</mi>", false), lay("phasorangle", "<mi>x</mi>", true));
    assert_eq!((left.width, left.ascent, left.descent), (right.width, right.ascent, right.descent));
}

#[test]
fn table_lines_frames_and_limits() {
    let Some(fonts) = stix() else { return };
    // (solid subpaths, dashed subpaths) of a table's own lines.
    let lines = |markup: &str| {
        let formula = lay_out(&fonts, markup).unwrap();
        let mut counts = (0, 0);
        fn walk(items: &[Item], counts: &mut (usize, usize)) {
            for item in items {
                match item {
                    Item::Path { path, .. } => counts.0 += path.elements.iter().filter(|e| matches!(e, math_motif::geometry::PathElement::MoveTo(_))).count(),
                    Item::Dashes { path, lengths, .. } => {
                        assert_eq!(lengths.len(), 2);
                        counts.1 += path.elements.iter().filter(|e| matches!(e, math_motif::geometry::PathElement::MoveTo(_))).count();
                    }
                    Item::Group { items, .. } => walk(items, counts),
                    _ => {}
                }
            }
        }
        walk(&formula.rows[0].items, &mut counts);
        counts
    };
    let grid = "<mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr>";
    assert_eq!(lines(&format!("<math><mtable>{grid}</mtable></math>")), (0, 0));
    assert_eq!(lines(&format!("<math><mtable rowlines='dashed' columnlines='solid' frame='solid'>{grid}</mtable></math>")), (2, 1));
    // A cell spanning both rows interrupts the line between them: it runs only beside the span.
    let spanned = "<mtr><mtd rowspan='2'><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>d</mi></mtd></mtr>";
    assert_eq!(lines(&format!("<math><mtable rowlines='solid'>{spanned}</mtable></math>")), (1, 0));
    // Spans beyond the bounds are refused; a row span past the table is clipped to it.
    assert_eq!(lay_out(&fonts, "<math><mtable><mtr><mtd columnspan='20001'><mi>a</mi></mtd></mtr></mtable></math>").err(), Some(Error::LimitExceeded(Limit::TableWork)));
    assert!(lay_out(&fonts, "<math><mtable><mtr><mtd rowspan='20000'><mi>a</mi></mtd></mtr></mtable></math>").is_ok());
}

#[test]
fn line_widths_and_whole_formulas() {
    let Some(fonts) = stix() else { return };
    let sum = "<math><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi><mo>+</mo><mi>e</mi><mo>+</mo><mi>f</mi></math>";
    let broken = |markup: &str, width: f64, first: Option<f64>| lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0), width, first).unwrap();
    let whole = layout(&parse(sum.as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().rows.remove(0);
    // Without a limit, and with one no formula reaches, a formula is its one unbroken row.
    for width in [f64::INFINITY, f64::MAX, f64::NAN] {
        let unbroken = broken(sum, width, None);
        assert_eq!(unbroken.rows.len(), 1);
        assert!((unbroken.width - whole.width).abs() < 1e-9);
    }
    // A narrow first row takes less of the formula than the rows after it.
    let narrow_first = broken(sum, 80.0, Some(30.0));
    assert!(narrow_first.rows[0].width <= 30.0 + 1e-3);
    assert!(narrow_first.rows[1].width > 30.0);
    // Rows go down: each baseline is below the one before.
    assert!(narrow_first.rows.windows(2).all(|pair| pair[1].origin.y < pair[0].origin.y));
    // `linebreak="nobreak"` keeps a formula whole, however narrow the line: it overflows, and its
    // widest unit is all of it.
    let kept = broken(&sum.replace("<math>", "<math><mstyle linebreak='nobreak'>").replace("</math>", "</mstyle></math>"), 30.0, None);
    assert_eq!(kept.rows.len(), 1);
    assert!((kept.widest_unbreakable_width - kept.width).abs() < 1e-9 && kept.width > 30.0);
    // A width of zero puts each stretch that can stand alone on a row of its own.
    assert_eq!(broken(sum, 0.0, None).rows.len(), 6);
    // `maxwidth` narrows the host's width; it never widens it.
    let authored = sum.replace("<math>", "<math maxwidth='50%'>");
    assert_eq!(broken(&authored, 160.0, None).rows.len(), broken(sum, 80.0, None).rows.len());
    assert_eq!(broken(&sum.replace("<math>", "<math maxwidth='100em'>"), 40.0, None).rows.len(), broken(sum, 40.0, None).rows.len());
}

/// Left-to-right text keeps its words in reading order on every row of a right-to-left formula.
#[test]
fn text_keeps_its_order_in_a_right_to_left_formula() {
    let Some(fonts) = stix() else { return };
    let markup = "<math dir='rtl'><mtext dir='ltr'>i MMMM i MMMM i MMMM</mtext></math>";
    let formula = lay_out_lines(&fonts, markup, 90.0).unwrap();
    assert!(formula.rows.len() > 1);
    fn runs(items: &[Item], x: f64, found: &mut Vec<(f64, usize)>) {
        for item in items {
            match item {
                Item::Glyphs(run) => found.push((x + run.positions[0].x, run.glyphs.len())),
                Item::Group { items, at, .. } => runs(items, x + at.x, found),
                _ => {}
            }
        }
    }
    let mut first = Vec::new();
    runs(&formula.rows[0].items, 0.0, &mut first);
    first.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(first[0].1, 1, "the row starts at the left with its first word: {first:?}");
}

/// Thousands of groups and marks, and groups wider than any formula may be, end quickly.
#[test]
fn alignment_of_hostile_tables_is_bounded() {
    let Some(fonts) = stix() else { return };
    let table = |cell: String| format!("<math><mtable><mtr><mtd>{cell}</mtd></mtr><mtr><mtd><maligngroup/><mi>x</mi></mtd></mtr></mtable></math>");
    let started = cpu_time();
    assert!(lay_out(&fonts, &table("<maligngroup/>".repeat(4000))).is_ok());
    assert!(lay_out(&fonts, &table(format!("<maligngroup/>{}", "<malignmark/><mi>a</mi>".repeat(2000)))).is_ok());
    let nested = format!("{}<maligngroup/><mi>x</mi><malignmark/><mi>y</mi>{}", "<mrow mathbackground='red'>".repeat(50), "</mrow>".repeat(50));
    assert!(lay_out(&fonts, &table(nested)).is_ok());
    let space = "<mspace width='50000px'/>".repeat(3);
    let wide = format!("<math><mtable><mtr><mtd><maligngroup/>{space}<malignmark/></mtd></mtr><mtr><mtd><maligngroup/><malignmark/>{space}</mtd></mtr></mtable></math>");
    let refused = lay_out(&fonts, &wide);
    assert!(matches!(refused, Err(Error::LimitExceeded(Limit::Extent))));
    let spent = cpu_time() - started;
    assert!(spent.as_secs() < 20, "{spent:?}");
}

/// Attributes that count columns cost an author nothing: a stack spans no more of them than a
/// formula may have nodes, and all its stacks together no more either.
#[test]
fn stacks_are_bounded() {
    let Some(fonts) = stix() else { return };
    let started = cpu_time();
    let past = |limit: Limit, body: &str| assert_eq!(lay_out(&fonts, &format!("<math>{body}</math>")).err(), Some(Error::LimitExceeded(limit)), "{}", &body[..body.len().min(80)]);
    let refused = |body: &str| past(Limit::Nodes, body);
    refused("<mstack><mn>1</mn><msrow position='99999999'><mn>1</mn></msrow></mstack>");
    refused("<mstack><mn>1</mn><msline length='9223372036854775807'/></mstack>");
    refused(&format!("<mstack>{}<mn>1</mn><mn>2</mn>{}</mstack>", "<msgroup position='-2147483648' shift='-2147483648'>".repeat(40), "</msgroup>".repeat(40)));
    refused(&"<mstack><mn>1</mn><msline length='15000'/></mstack>".repeat(2));
    refused(&format!("<mstack><mn>{}</mn></mstack>", "1".repeat(20_001)));
    past(Limit::Depth, &format!("{}<mn>1</mn>{}", "<mstack>".repeat(40), "</mstack>".repeat(40)));
    let fits = |body: &str| assert!(lay_out(&fonts, &format!("<math>{body}</math>")).is_ok(), "{}", &body[..body.len().min(80)]);
    // A number too large to read counts as none.
    fits("<mstack><mn>1</mn><msrow position='99999999999999999999'><mn>1</mn></msrow></mstack>");
    fits(&format!("{}<mn>1</mn>{}", "<mstack>".repeat(25), "</mstack>".repeat(25)));
    fits(&format!("<mstack>{}</mstack>", "<mscarries location='w' crossout='updiagonalstrike'><mn>1</mn></mscarries><mn>2</mn>".repeat(2_000)));
    fits(&format!("<mlongdiv longdivstyle='stackedrightright'><mn>1</mn><mn>2</mn>{}</mlongdiv>", "<mn>3</mn><msline/>".repeat(4_000)));
    for empty in ["<mstack/>", "<mstack><msgroup/><msrow/><mscarries/></mstack>", "<mlongdiv><none/><none/></mlongdiv>", "<msline/>", "<mscarry/>"] {
        fits(empty);
    }
    let spent = cpu_time() - started;
    assert!(spent.as_secs() < 20, "{spent:?}");
}

/// The Arabic decimal separator is one without being named, as "." is: numbers align on it.
#[test]
fn arabic_decimals_align_in_stacks() {
    let Some(fonts) = stix() else { return };
    let width = |attributes: &str| lay_out(&fonts, &format!("<math><mstack charspacing='0' {attributes}><mn>12\u{66B}3</mn><mn>4.56</mn></mstack></math>")).unwrap().rows[0].width;
    // On the point, the two numbers span a column more than either does.
    assert!(width("") > width("stackalign='right'") + 5.0);
    assert_eq!(width("decimalpoint=','"), width("stackalign='right'"));
}

#[test]
fn images_are_sized_bounded_and_named() {
    let Some(fonts) = stix() else { return };
    let correction = |italic, accent| Image::new(20.0, 10.0).with_italic_correction(italic).with_top_accent_attachment(accent);
    let images = Images::from([
        ("g".to_string(), Image::new(40.0, 20.0)),
        ("corrected".to_string(), correction(5.0, 10.0)),
        ("wrong".to_string(), correction(21.0, f64::NAN)),
        ("flat".to_string(), Image::new(0.0, 10.0)),
        ("endless".to_string(), Image::new(f64::INFINITY, 10.0)),
        ("extreme".to_string(), Image::new(f64::MAX, f64::MIN_POSITIVE)),
    ]);
    let lay_out = |markup: &str| layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), &fonts, &Style::new(20.0).with_images(&images));
    fn drawn(items: &[Item], found: &mut Vec<(String, f64, f64, f64)>) {
        for item in items {
            match item {
                Item::Image { source, rect, .. } => found.push((source.clone(), rect.width, rect.height, rect.y)),
                Item::Group { items, .. } => drawn(items, found),
                _ => {}
            }
        }
    }
    let shown = |markup: &str| {
        let root = lay_out(markup).unwrap().rows.remove(0);
        let mut found = Vec::new();
        drawn(&root.items, &mut found);
        (root.width, found)
    };
    assert_eq!(shown("<mi><mglyph src='g' width='20px' valign='-3px'/></mi>"), (20.0, vec![("g".to_string(), 20.0, 10.0, -3.0)]));
    assert_eq!(shown("<mi><mglyph src='corrected'/></mi>").0, 25.0);
    // Metrics outside the image are ignored, and an image of no finite size is empty.
    assert_eq!(shown("<mi><mglyph src='wrong'/></mi>").0, 20.0);
    for source in ["flat", "endless"] {
        assert_eq!(shown(&format!("<mi><mglyph src='{source}' alt='a'/></mi>")), (0.0, vec![]));
    }
    // A larger image is scaled down whole, whatever its size or its lengths.
    let (width, found) = shown("<mi><mglyph src='g' width='1000em' height='1000em'/><mglyph src='g' height='1000000pt'/></mi>");
    assert!(width <= 100_000.0 && found.iter().all(|image| image.1 <= 50_000.0 && image.2 <= 50_000.0), "{found:?}");
    let (width, _) = shown("<mi><mglyph src='extreme' height='1px'/></mi>");
    assert!(width.is_finite() && width <= 50_000.0);

    // A src the host has no image for is its alt, or a box without one, as with no images at all.
    let plain = |markup: &str| lay_out(markup).unwrap().rows[0].width;
    assert_eq!(plain("<mtext>a<mglyph src='G' alt='b'/></mtext>"), plain("<mtext>ab</mtext>"));
    assert_eq!(plain("<mi><mglyph/></mi>"), plain("<mtext>\u{25AF}</mtext>"));
    // Their text counts as a token's does, with a background or without.
    for background in ["", " mathbackground='red'"] {
        let long = format!("<mi><mglyph alt='{}'{background}/></mi>", "a".repeat(30_000));
        assert!(lay_out(&long).is_ok());
        assert_eq!(lay_out(&long.repeat(2)).err(), Some(Error::LimitExceeded(Limit::TextLength)));
    }

    // fontfamily asks for a font by its whole name, in upper or lower case, never for another in its place.
    struct Installed(Arc<Face>);
    impl Fallback for Installed {
        fn face_for(&self, _: char) -> Option<Arc<Face>> {
            None
        }
        fn face_named(&self, name: &str, bold: bool, _: bool) -> Option<Arc<Face>> {
            (bold && self.0.is_named(name)).then(|| self.0.clone())
        }
    }
    let Some(sans) = sans() else { return };
    let face = sans.fonts.primary().clone();
    let (family, lower) = (sans.family, sans.family.to_lowercase());
    assert!(face.is_named(family) && face.is_named(sans.regular) && face.is_named(&lower));
    assert!(!face.is_named(&lower[1..]) && !face.is_named(&format!("{lower} ")));
    // The index is a character code, not the glyph's number.
    let index = u32::from('W');
    let glyph = face.glyph('W').unwrap();
    assert_ne!(u32::from(glyph), index);
    let advance = face.advance(glyph).unwrap() * 20.0 / face.units_per_em();
    let fonts = fonts.clone().with_fallback(Arc::new(Installed(face)));
    let width = |variant: &str, name: &str| {
        let markup = format!("<math><mi mathvariant='{variant}'><mglyph fontfamily='{name}' index='{index}' alt=''/></mi></math>");
        layout(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().rows[0].width
    };
    assert!((width("bold", family) - advance).abs() < 0.5, "{} {advance}", width("bold", family));
    assert_eq!(width("bold", &lower), width("bold", family));
    let missing = width("bold", "Nowhere");
    assert_eq!(width("normal", family), missing);
    assert_eq!(width("script", family), missing);
}

/// A formula asks for 64 fonts by name, installed or not, and any after them is as one that is missing.
#[test]
fn a_formula_names_a_bounded_number_of_fonts() {
    fn fixture(name: &str) -> Arc<Face> {
        let path = common::repository().join("tests/fixtures/fonts").join(name);
        Arc::new(Face::new(Arc::from(std::fs::read(path).unwrap()), 0, &[]).unwrap())
    }
    #[derive(Default)]
    struct Asked(Mutex<Vec<String>>);
    impl Fallback for Asked {
        fn face_for(&self, _: char) -> Option<Arc<Face>> {
            None
        }
        fn face_named(&self, name: &str, _: bool, _: bool) -> Option<Arc<Face>> {
            self.0.lock().unwrap().push(name.to_string());
            Some(fixture("Ahem.ttf"))
        }
    }
    let asked = Arc::new(Asked::default());
    let fonts = FontStack::new(fixture("MathMLVariationTest.ttf")).with_fallback(asked.clone());
    let glyph = |number: usize| format!("<mglyph fontfamily='F{number}' index='65' alt=''/>");
    let width = |glyphs: String| {
        let markup = format!("<math><mtext>{glyphs}</mtext></math>");
        layout(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().rows[0].width
    };
    let none = width("<mglyph alt=''/>".to_string());
    assert!((width((0..64).map(glyph).collect()) - 64.0 * 20.0).abs() < 1e-6);
    asked.0.lock().unwrap().clear();
    // The names that were found are found again.
    let more = width((0..1_000).chain(0..64).map(glyph).collect());
    assert!((more - 128.0 * 20.0 - 936.0 * none).abs() < 1e-6, "{more} {none}");
    assert_eq!(*asked.0.lock().unwrap(), (0..64).map(|number| format!("F{number}")).collect::<Vec<_>>());
}

#[cfg(feature = "system-fonts")]
#[test]
fn system_fonts_are_found_by_their_names() {
    use math_motif::font::SystemFonts;
    // A family each system has that is not a MATH font, and the PostScript names of its regular and
    // bold faces: Arial on Apple systems and Windows, Roboto on Android, and Liberation Sans, from
    // Debian's `fonts-liberation`, elsewhere. Android's Roboto is one variable font, so its bold face
    // has its regular face's name, at another weight.
    let (family, regular, bold) = if cfg!(any(target_os = "macos", target_os = "ios", windows)) {
        ("Arial", "ArialMT", "Arial-BoldMT")
    } else if cfg!(target_os = "android") {
        ("Roboto", "Roboto-Regular", "Roboto-Regular")
    } else {
        ("Liberation Sans", "LiberationSans", "LiberationSans-Bold")
    };
    let fonts = SystemFonts::new();
    let regular_face = fonts.face_named(family, false, false).unwrap_or_else(|| panic!("{family} is not installed"));
    let bold_face = fonts.face_named(family, true, false).unwrap();
    assert_eq!((regular_face.postscript_name().as_deref(), bold_face.postscript_name().as_deref()), (Some(regular), Some(bold)));
    // The bold face is bold: its letters are wider.
    let advance = |face: &Face| face.advance(face.glyph('n').unwrap()).unwrap();
    assert!(advance(&bold_face) > advance(&regular_face));
    // A PostScript or a full name is one face, whose family has the others.
    assert!(Arc::ptr_eq(&regular_face, &fonts.face_named(family, false, false).unwrap()));
    let found = |name: &str, bold, italic| {
        let face = fonts.face_named(name, bold, italic).unwrap_or_else(|| panic!("{name} is not installed"));
        (face.postscript_name().unwrap(), advance(&face))
    };
    assert_eq!(found(regular, false, false), (regular.to_string(), advance(&regular_face)));
    assert_eq!(found(regular, true, false), (bold.to_string(), advance(&bold_face)));
    if regular != bold {
        let full = format!("{family} Bold");
        for name in [bold, &full] {
            assert_eq!(found(name, false, false).0, bold);
            assert_eq!(found(name, true, false).0, bold);
            assert!(found(name, false, true).0.contains("BoldItalic"), "the bold face's own italic");
        }
        assert!(found(regular, true, true).0.contains("BoldItalic"));
    }
    for name in [family, regular] {
        assert_eq!(found(&name.to_lowercase(), false, false), found(name, false, false));
        assert_eq!(found(&name.to_uppercase(), true, false), found(name, true, false));
    }
    assert!(fonts.face_named("No Such Font", false, false).is_none());
}

/// Each row of `text` in an `mtext` broken to `width`, as its glyphs from left to right: letters as
/// themselves, and an Arabic letter's joining form by its name.
fn bidi_rows(text: &str, width: f64, direction: &str) -> Vec<String> {
    // The font's glyphs in order, after `.notdef`.
    let mut names: Vec<String> = " ABCDEF1234().-+אבגדהוبت".chars().map(String::from).collect();
    for letter in ["b", "t"] {
        names.extend(["isol", "init", "medi", "fina"].map(|form| format!("<{letter} {form}>")));
    }
    fn walk(items: &[Item], x: f64, found: &mut Vec<(f64, u16)>) {
        for item in items {
            match item {
                Item::Glyphs(run) => found.extend(run.positions.iter().zip(&run.glyphs).map(|(position, &glyph)| (x + position.x, glyph))),
                Item::Group { items, at, .. } => walk(items, x + at.x, found),
                _ => {}
            }
        }
    }
    let fonts = bidi_font();
    let formula = lay_out_lines(&fonts, &format!("<math dir='{direction}'><mtext>{text}</mtext></math>"), width).unwrap();
    let row = |row: &math_motif::display::Row| {
        let mut found = Vec::new();
        walk(&row.items, 0.0, &mut found);
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A directional control draws the space's glyph, or none, with no advance.
        let drawn: String = found.iter().filter_map(|&(_, glyph)| names.get(usize::from(glyph).checked_sub(1)?)).cloned().collect();
        drawn.trim().to_string()
    };
    formula.rows.iter().map(row).collect()
}

/// The rows of text that runs right to left hold its words in logical order, each row drawn in
/// visual order.
#[test]
fn right_to_left_text_breaks_in_logical_order() {
    assert_eq!(bidi_rows("אב גד הו", 45.0, "ltr"), ["דג בא", "וה"]);
    assert_eq!(bidi_rows("אב 12 גד EF", 70.0, "rtl"), ["דג 12 בא", "EF"]);
    assert_eq!(bidi_rows("אב - AB", 100.0, "rtl"), ["AB - בא"]);
    assert_eq!(bidi_rows("אב - AB", 100.0, "ltr"), ["בא - AB"]);
    assert_eq!(bidi_rows("אב (12)", 100.0, "rtl"), ["(12) בא"]);
    // Arabic letters join within each word on each row.
    let joined = "<t fina><b init>";
    assert_eq!(bidi_rows("بت تب بت", 45.0, "ltr"), [format!("<b fina><t init> {joined}"), joined.to_string()]);
    // No break at a no-break space.
    assert_eq!(bidi_rows("אב\u{a0}גד הו", 1.0, "rtl").len(), 2);
}

/// An override or isolate that begins on one row still says how the next one runs.
#[test]
fn directional_controls_reach_the_rows_after_them() {
    assert_eq!(bidi_rows("אב \u{202e}AB CD\u{202c} גד", 20.0, "rtl"), ["בא", "BA", "DC", "דג"]);
    assert_eq!(bidi_rows("אב \u{2066}AB CD\u{2069} גד", 20.0, "rtl"), ["בא", "AB", "CD", "דג"]);
}

/// Shaped text is kept for the next pass, and for the same text elsewhere in the formula only when that is
/// drawn the same: not in another color, size or direction.
#[test]
fn the_same_text_keeps_its_own_color_size_and_direction() {
    let fonts = bidi_font();
    let styles = ["", "mathcolor='red'", "mathsize='200%'", "dir='rtl'", "mathcolor='red'"];
    let cell = |style: &str| format!("<mtable><mtr><mtd><mtext {style}>אב 12 גד EF הו</mtext></mtd></mtr></mtable>");
    let draw = |cells: &str| {
        fn walk(items: &[Item], found: &mut Vec<(u64, Color, Vec<u16>)>) {
            for item in items {
                match item {
                    Item::Glyphs(run) => found.push((run.size.to_bits(), run.color, run.glyphs.clone())),
                    Item::Group { items, .. } => walk(items, found),
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        for row in lines(&parse(format!("<math>{cells}</math>").as_bytes()).unwrap(), &fonts, &Style::new(20.0), 60.0, None).unwrap().rows {
            walk(&row.items, &mut found);
        }
        found
    };
    let apart: Vec<_> = styles.iter().flat_map(|style| draw(&cell(style))).collect();
    let together = draw(&styles.map(cell).join("<mo linebreak='newline'>+</mo>"));
    let letters: Vec<_> = together.into_iter().filter(|(_, _, glyphs)| glyphs != &draw("<mo>+</mo>")[0].2).collect();
    assert!(apart.iter().any(|run| run.1 != apart[0].1) && apart.iter().any(|run| run.0 != apart[0].0));
    assert_eq!(letters, apart);
}

/// Every row tried shapes its text again, so the work is bounded apart from the text's length.
#[test]
fn breaking_right_to_left_text_is_bounded() {
    let fonts = bidi_font();
    let broken = |words: usize, width: f64| {
        let markup = format!("<math><mtext>{}</mtext></math>", "אב ".repeat(words));
        lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(1.0), width, None)
    };
    assert!(broken(200, 10.0).is_ok());
    assert_eq!(broken(2_000, 0.5).err(), Some(Error::LimitExceeded(Limit::TextWork)));
}

/// A function's name has a thin space after it at every size, as in TeX, and what the markup gives
/// instead of it.
#[test]
fn a_function_name_is_apart_from_its_argument() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    let width = |space: &str, body: &str| {
        let function = format!("<mrow><mi>sin</mi><mo {space}>\u{2061}</mo>{body}</mrow>");
        [function.clone(), format!("<msup><mi>e</mi>{function}</msup>"), format!("<msub><mi>x</mi><msup><mi>e</mi>{function}</msup></msub>")]
            .map(|markup| layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().rows[0].width)
    };
    let letter = "<mi>t</mi>";
    for (index, plain) in width("", letter).into_iter().enumerate() {
        let of = |space: &str| width(space, letter)[index];
        assert!((plain - of("rspace='thinmathspace'")).abs() < 1e-6, "{index}");
        assert!(plain > of("rspace='0em'") + 1.0 && of("rspace='1em'") > plain + 5.0, "{index}: {plain}");
        // None before a bracket.
        let fence = "<mo>(</mo><mi>t</mi><mo>)</mo>";
        assert!((width("", fence)[index] - width("rspace='0em'", fence)[index]).abs() < 1e-6, "{index}");
    }
}
