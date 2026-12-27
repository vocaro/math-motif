//! Formulas laid out and read as the Swift tests in `tests/apple` lay them out and read them
//! (`InnerBox.swift`, `RenderingSupport.swift`, `TestSupport.swift`), so that a test of the core
//! asserts what its Swift counterpart asserts: in STIX Two Math at 20 points, with what each row
//! draws flattened and placed, as a binding gets it through the C interface.
//!
//! The Swift tests find some parts by the color of their pixels in a bitmap. The core draws no
//! pixels, so the ink of the drawing commands of each color stands in for them ([`Part::inks`]):
//! the rectangle of a background, the ink bounds of a glyph run, the bounds of a path grown by
//! half its line width. An assertion keeps the tolerance it has in Swift. The bitmap has four
//! pixels to the point, so ink ends there on a quarter of a point: a test whose assertion holds
//! for that edge alone says so.

use std::sync::Arc;

use math_motif::Error;
use math_motif::display::{Color, DisplayList, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Path, PathElement, Point, Rect};
use math_motif::layout::{Images, Style, lines};
use math_motif::mathml::{Node, parse};

/// The font size the tests lay out at, so one em is 20 points.
pub const EM: f64 = 20.0;

/// The background of the element whose box a test reads, a color that no test draws otherwise.
const TRACER: &str = "#010203";

/// MathValueRecords of the MATH table's MathConstants, counted in the table's order.
pub const AXIS_HEIGHT: usize = 1;
pub const FRACTION_RULE_THICKNESS: usize = 34;

/// A glyph run: each glyph's origin, and the ink of them all, `None` for a run that draws nothing,
/// such as a space.
#[derive(Clone, PartialEq, Debug)]
pub struct Run {
    pub positions: Vec<Point>,
    pub ink: Option<Rect>,
    pub color: Color,
}

/// One thing a formula draws, where it draws it.
#[derive(Clone, PartialEq, Debug)]
pub enum Drawn {
    Glyphs(Run),
    /// A filled rectangle.
    Rect(Rect, Color),
    /// A path stroked `line_width` wide, in dashes or whole, or filled.
    Path { path: Path, line_width: f64, color: Color, dashed: bool },
    Image(Rect),
}

/// The colors that the Swift tests tell pixels apart by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shade {
    Black,
    Red,
    Green,
    Blue,
}

/// The ink of a part by color, as the Swift tests' `Rendering` has the bounds of its pixels:
/// `black` is everything that is not red, green or blue. Images are in none: their pixels are
/// the host's. [`Part::ink`] has the ink of every color and of the images.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Inks {
    pub black: Option<Rect>,
    pub red: Option<Rect>,
    pub green: Option<Rect>,
    pub blue: Option<Rect>,
}

/// A box and what is drawn in it, in drawing order, from the left end of the box's baseline, y up.
#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub items: Vec<Drawn>,
}

/// One row of a formula: its box and drawing from the left end of its own baseline, and where
/// that is from the formula's origin.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub origin: Point,
    pub part: Part,
}

/// A laid-out formula.
#[derive(Clone, PartialEq, Debug)]
pub struct Formula {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub widest_unbreakable: f64,
    pub rows: Vec<Row>,
}

/// What a test lays formulas out with.
#[derive(Clone)]
pub struct Setting {
    fonts: FontStack,
    size: f64,
    /// Display style for the whole formula: the style's, and `display="block"` on the `math`.
    display: bool,
    images: Option<Images>,
}

/// The middle of a rectangle, which the Swift tests read as `midX` and `midY`.
pub trait Middle {
    fn mid_x(&self) -> f64;
    fn mid_y(&self) -> f64;
}

impl Middle for Rect {
    fn mid_x(&self) -> f64 {
        self.x + self.width / 2.0
    }

    fn mid_y(&self) -> f64 {
        self.y + self.height / 2.0
    }
}

/// Fails unless `actual` is within `tolerance` of `expected`.
#[track_caller]
pub fn near(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!((actual - expected).abs() <= tolerance, "{what}: {actual}, not {expected}");
}

/// Fails unless the box of `formula` covers everything it draws, the promise hosts clip by.
#[track_caller]
pub fn assert_covers_ink(formula: &Formula, tolerance: f64, what: &str) {
    let Some(ink) = formula.ink() else { return };
    assert!(ink.x >= -tolerance, "left of {what}: {ink:?}");
    assert!(ink.max_x() <= formula.width + tolerance, "right of {what}: {ink:?} in {}", formula.width);
    assert!(ink.max_y() <= formula.ascent + tolerance, "top of {what}: {ink:?} under {}", formula.ascent);
    assert!(ink.y >= -formula.descent - tolerance, "bottom of {what}: {ink:?} over {}", -formula.descent);
}

fn face(file: &str) -> Option<Arc<Face>> {
    Some(Arc::new(Face::new(Arc::from(super::read_system_font(file)?), 0, &[]).ok()?))
}

/// A table of a font file by its tag.
fn font_table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let number = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?) as usize);
    let count = number(4)? >> 16;
    let record = (0..count).map(|index| 12 + 16 * index).find(|&at| font.get(at..at + 4) == Some(&tag[..]))?;
    font.get(number(record + 8)?..number(record + 8)? + number(record + 12)?)
}

/// A MathValueRecord of a font's MathConstants in ems, read here from the font's bytes so that
/// a test does not take it from the engine it tests. Device and variation adjustments are left out.
fn math_constant(font: &[u8], record: usize) -> Option<f64> {
    let unsigned = |table: &[u8], at: usize| Some(u16::from_be_bytes(table.get(at..at + 2)?.try_into().ok()?));
    let units = unsigned(font_table(font, b"head")?, 18)?;
    let math = font_table(font, b"MATH")?;
    // After the four integers that the constants start with.
    let value = unsigned(math, usize::from(unsigned(math, 4)?) + 8 + 4 * record)? as i16;
    Some(f64::from(value) / f64::from(units))
}

impl Shade {
    /// The class of a color, as `Rendering.classify` has it of a pixel; `None` for one too faint
    /// to count as ink.
    fn of(color: Color) -> Option<Shade> {
        let part = |value: f64| (value * 255.0).round() as i32;
        if part(color.alpha) <= 48 {
            return None;
        }
        let (red, green, blue) = (part(color.red), part(color.green), part(color.blue));
        Some(if red > 110 && red > 2 * green && red > 2 * blue {
            Shade::Red
        } else if green > 110 && green > 2 * red && green > 2 * blue {
            Shade::Green
        } else if blue > 110 && blue > 2 * red && blue > 2 * green {
            Shade::Blue
        } else {
            Shade::Black
        })
    }
}

impl Drawn {
    fn placed(item: &Item, origin: Point) -> Option<Drawn> {
        Some(match item {
            Item::Glyphs(run) => Drawn::Glyphs(Run {
                positions: run.positions.iter().map(|position| Point::new(position.x + origin.x, position.y + origin.y)).collect(),
                ink: (run.ink.width != 0.0 || run.ink.height != 0.0).then(|| run.ink.offset(origin.x, origin.y)),
                color: run.color,
            }),
            Item::Rect(rect, color) => Drawn::Rect(rect.offset(origin.x, origin.y), *color),
            Item::Path { path, line_width, color, .. } => {
                Drawn::Path { path: path.transformed(&Affine::translation(origin.x, origin.y)), line_width: *line_width, color: *color, dashed: false }
            }
            Item::Dashes { path, line_width, color, .. } => {
                Drawn::Path { path: path.transformed(&Affine::translation(origin.x, origin.y)), line_width: *line_width, color: *color, dashed: true }
            }
            Item::Image { rect, .. } => Drawn::Image(rect.offset(origin.x, origin.y)),
            Item::Group { .. } => return None,
            other => panic!("an item these tests do not know: {other:?}"),
        })
    }

    fn moved(self, dx: f64, dy: f64) -> Drawn {
        match self {
            Drawn::Glyphs(run) => Drawn::Glyphs(Run {
                positions: run.positions.iter().map(|position| Point::new(position.x + dx, position.y + dy)).collect(),
                ink: run.ink.map(|ink| ink.offset(dx, dy)),
                ..run
            }),
            Drawn::Rect(rect, color) => Drawn::Rect(rect.offset(dx, dy), color),
            Drawn::Path { path, line_width, color, dashed } => Drawn::Path { path: path.transformed(&Affine::translation(dx, dy)), line_width, color, dashed },
            Drawn::Image(rect) => Drawn::Image(rect.offset(dx, dy)),
        }
    }

    /// What the item covers, as the core has the ink of a box, and the color it is drawn in.
    fn ink(&self) -> Option<(Rect, Option<Color>)> {
        match self {
            Drawn::Glyphs(run) => Some((run.ink?, Some(run.color))),
            Drawn::Rect(rect, color) => Some((*rect, Some(*color))),
            Drawn::Path { path, line_width, color, .. } => {
                let bounds = path.bounds()?;
                Some((Rect::new(bounds.x - line_width / 2.0, bounds.y - line_width / 2.0, bounds.width + line_width, bounds.height + line_width), Some(*color)))
            }
            Drawn::Image(rect) => Some((*rect, None)),
        }
    }
}

/// The union of everything `row` draws, from the left end of its baseline; `None` when nothing is.
pub fn row_ink(row: &math_motif::display::Row) -> Option<Rect> {
    let commands = row.draw_commands(Point::default());
    commands.iter().filter_map(|command| Some(Drawn::placed(command.item, command.origin)?.ink()?.0)).reduce(|ink, rect| ink.union(&rect))
}

impl Part {
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }

    /// The union of everything drawn; `None` when nothing is.
    pub fn ink(&self) -> Option<Rect> {
        self.items.iter().filter_map(|item| Some(item.ink()?.0)).reduce(|ink, rect| ink.union(&rect))
    }

    pub fn inks(&self) -> Inks {
        let mut inks = Inks::default();
        let add = |ink: &mut Option<Rect>, rect: Rect| *ink = Some(ink.map_or(rect, |ink| ink.union(&rect)));
        for (rect, color) in self.items.iter().filter_map(Drawn::ink) {
            match color.and_then(Shade::of) {
                Some(Shade::Black) => add(&mut inks.black, rect),
                Some(Shade::Red) => add(&mut inks.red, rect),
                Some(Shade::Green) => add(&mut inks.green, rect),
                Some(Shade::Blue) => add(&mut inks.blue, rect),
                None => {}
            }
        }
        inks
    }

    /// The filled rectangles whose color `wanted` takes.
    pub fn rectangles_where(&self, wanted: impl Fn(Color) -> bool) -> Vec<Rect> {
        let rectangle = |item: &Drawn| match item {
            Drawn::Rect(rect, color) if wanted(*color) => Some(*rect),
            _ => None,
        };
        self.items.iter().filter_map(rectangle).collect()
    }

    /// Every filled rectangle: backgrounds, and the rules of fractions and radicals.
    pub fn rectangles(&self) -> Vec<Rect> {
        self.rectangles_where(|_| true)
    }

    /// The filled rectangles of a color by its name in markup.
    pub fn colored(&self, color: &str) -> Vec<Rect> {
        let color = Color::parse(color).unwrap();
        self.rectangles_where(|found| found == color)
    }

    pub fn runs(&self) -> Vec<&Run> {
        fn run(item: &Drawn) -> Option<&Run> {
            match item {
                Drawn::Glyphs(run) => Some(run),
                _ => None,
            }
        }
        self.items.iter().filter_map(run).collect()
    }

    pub fn images(&self) -> Vec<Rect> {
        let image = |item: &Drawn| match item {
            Drawn::Image(rect) => Some(*rect),
            _ => None,
        };
        self.items.iter().filter_map(image).collect()
    }

    /// The paths, dashed or not.
    pub fn paths(&self) -> Vec<&Path> {
        fn path(item: &Drawn) -> Option<&Path> {
            match item {
                Drawn::Path { path, .. } => Some(path),
                _ => None,
            }
        }
        self.items.iter().filter_map(path).collect()
    }

    /// The straight segments of the paths, each from its start to its end.
    pub fn segments(&self) -> Vec<(Point, Point)> {
        let mut segments = Vec::new();
        for path in self.paths() {
            let mut previous = Point::default();
            for element in &path.elements {
                match *element {
                    PathElement::MoveTo(point) => previous = point,
                    PathElement::LineTo(point) => {
                        segments.push((previous, point));
                        previous = point;
                    }
                    _ => {}
                }
            }
        }
        segments
    }
}

impl Formula {
    fn new(lines: &DisplayList) -> Formula {
        let row = |line: &math_motif::display::Row| {
            let mut commands = Vec::new();
            flatten(&line.items, Point::default(), &mut commands);
            let items = commands.iter().filter_map(|command| Drawn::placed(command.item, command.origin)).collect();
            Row { origin: line.origin, part: Part { width: line.width, ascent: line.ascent, descent: line.descent, items } }
        };
        Formula { width: lines.width, ascent: lines.ascent, descent: lines.descent, widest_unbreakable: lines.widest_unbreakable_width, rows: lines.rows.iter().map(row).collect() }
    }

    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }

    /// Everything the formula draws, from the formula's origin.
    pub fn drawn(&self) -> Part {
        let items = self.rows.iter().flat_map(|row| row.part.items.iter().map(|item| item.clone().moved(row.origin.x, row.origin.y))).collect();
        Part { width: self.width, ascent: self.ascent, descent: self.descent, items }
    }

    pub fn ink(&self) -> Option<Rect> {
        self.drawn().ink()
    }

    pub fn inks(&self) -> Inks {
        self.drawn().inks()
    }

    /// The box of the one element whose `mathbackground` is the tracer's, read from that
    /// background, with everything else the formula draws: a formula's own box grows to cover
    /// its ink, and a part's does not.
    pub fn part(&self) -> Part {
        assert_eq!(self.rows.len(), 1, "a part is on one row");
        let mut items = self.drawn().items;
        let tracer = Color::parse(TRACER).unwrap();
        let index = items.iter().position(|item| matches!(item, Drawn::Rect(_, color) if *color == tracer)).expect("the part's background");
        let Drawn::Rect(rect, _) = items.remove(index) else { unreachable!() };
        Part { width: rect.width, ascent: rect.max_y(), descent: -rect.y, items: items.into_iter().map(|item| item.moved(-rect.x, 0.0)).collect() }
    }
}

impl Setting {
    /// STIX Two Math alone at 20 points; `None` without the font.
    pub fn stix() -> Option<Setting> {
        Some(Setting { fonts: FontStack::new(face("Supplemental/STIXTwoMath.otf")?), size: EM, display: false, images: None })
    }

    /// With the font in `file` for the characters that the fonts so far lack; `None` without it.
    pub fn with_font(self, file: &str) -> Option<Setting> {
        Some(Setting { fonts: self.fonts.with_face(face(file)?), ..self })
    }

    pub fn with_images(self, images: Images) -> Setting {
        Setting { images: Some(images), ..self }
    }

    pub fn in_display(self) -> Setting {
        Setting { display: true, ..self }
    }

    /// A MATH constant of the math font, in points at `size`.
    pub fn constant(&self, record: usize, size: f64) -> f64 {
        math_constant(self.fonts.primary().data(), record).expect("a constant of the MATH table") * size
    }

    /// The `math` element with `attributes` that holds `body`.
    pub fn math(&self, attributes: &str, body: &str) -> Result<Node, Error> {
        let display = if self.display { " display=\"block\"" } else { "" };
        parse(format!("<math{display} {attributes}>{body}</math>").as_bytes())
    }

    /// `root` in rows no wider than `width`.
    pub fn lay_out(&self, root: &Node, width: f64) -> Result<Formula, Error> {
        let mut style = Style::new(self.size).with_display(self.display);
        style.images = self.images.as_ref();
        lines(root, &self.fonts, &style, width, None).map(|lines| Formula::new(&lines))
    }

    pub fn try_formula_in(&self, attributes: &str, body: &str, width: f64) -> Result<Formula, Error> {
        self.lay_out(&self.math(attributes, body)?, width)
    }

    pub fn try_formula(&self, body: &str, width: f64) -> Result<Formula, Error> {
        self.try_formula_in("", body, width)
    }

    /// `body` in a `math`, in rows no wider than `width`.
    pub fn formula_at(&self, body: &str, width: f64) -> Formula {
        self.try_formula(body, width).unwrap()
    }

    /// `body` in a `math`, on a line without end.
    pub fn formula(&self, body: &str) -> Formula {
        self.formula_at(body, f64::INFINITY)
    }

    /// The box of everything in `root`, a `math`, or of `root` itself when it is another element,
    /// before the formula grows it to cover its ink.
    pub fn try_part_of(&self, root: &Node) -> Result<Part, Error> {
        let traced = Node::new("mrow").with_attribute("mathbackground", TRACER);
        let mut math = Node::new("math");
        math.children = match root.name.as_str() {
            "math" => {
                math.attributes = root.attributes.clone();
                vec![traced.with_children(root.children.clone())]
            }
            _ => vec![traced.with_children(vec![root.clone()])],
        };
        Ok(self.lay_out(&math, f64::INFINITY)?.part())
    }

    pub fn part_of(&self, root: &Node) -> Part {
        self.try_part_of(root).unwrap()
    }

    pub fn try_part_in(&self, attributes: &str, body: &str) -> Result<Part, Error> {
        self.try_part_of(&self.math(attributes, body)?)
    }

    pub fn try_part(&self, body: &str) -> Result<Part, Error> {
        self.try_part_in("", body)
    }

    /// The box of `body`, as [`Setting::try_part_of`] has it of the `math` that holds it.
    pub fn part(&self, body: &str) -> Part {
        self.try_part(body).unwrap()
    }

    /// The first element of `body`.
    pub fn element(&self, body: &str) -> Node {
        self.math("", body).unwrap().children.remove(0)
    }

    /// The box of `element`, and where an alignment group around it finds its mark, from the
    /// box's left edge. The group has a second row with a mark of its own, which the element's
    /// comes to stand under.
    pub fn try_marked(&self, element: &Node, rtl: bool, display: bool) -> Result<(Part, f64), Error> {
        let row = |content: Vec<Node>| {
            let cell = Node::new("mtd").with_children([vec![Node::new("maligngroup")], content].concat());
            Node::new("mtr").with_children(vec![cell])
        };
        let space = |width: &str| Node::new("mspace").with_attribute("width", width).with_attribute("height", "1px");
        let part = Node::new("mrow").with_attribute("mathbackground", TRACER).with_children(vec![element.clone()]);
        let rows = vec![row(vec![part]), row(vec![space("500px").with_attribute("mathbackground", "#070809"), Node::new("malignmark"), space("45px")])];
        let table = Node::new("mtable")
            .with_attribute("dir", if rtl { "rtl" } else { "ltr" })
            .with_attribute("displaystyle", if display { "true" } else { "false" })
            .with_children(rows);
        let setting = Setting { display: false, ..self.clone() };
        let mut part = setting.lay_out(&Node::new("math").with_children(vec![table]), f64::INFINITY)?.part();
        let marker = Color::parse("#070809").unwrap();
        let mut mark = None;
        part.items.retain(|item| match item {
            Drawn::Rect(rect, color) if *color == marker => {
                mark = Some(if rtl { rect.x } else { rect.max_x() });
                false
            }
            _ => true,
        });
        Ok((part, mark.expect("the second row's mark")))
    }

    pub fn marked(&self, element: &Node, rtl: bool) -> (Part, f64) {
        self.try_marked(element, rtl, false).unwrap()
    }
}
