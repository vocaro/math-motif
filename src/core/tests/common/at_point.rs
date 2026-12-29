//! The cases of `tests/fixtures/formulas/shared-elements-at-point.tsv`, for the core's tests and those of the
//! C interface. The README.md beside the file says what each column means.

use math_motif::display::{DisplayList, PlacedElement};
use math_motif::geometry::Point;
use math_motif::layout::Links;

/// How many cases there are. The test of each binding has the same number.
pub const CASES: usize = 42;

pub struct Case {
    pub id: String,
    pub links: Links,
    pub markup: String,
    /// The row and the name of the element whose box `x` and `y` are parts of, unless they are lengths from the
    /// origin.
    anchor: Option<(usize, String)>,
    x: f64,
    y: f64,
    pub distance: f64,
    expected: String,
}

/// What the file calls an element: its `id`, or its index.
fn name(element: &PlacedElement) -> String {
    element.id.clone().unwrap_or_else(|| element.index.map_or("#".into(), |index| format!("#{index}")))
}

pub fn cases() -> Vec<Case> {
    let file = super::repository().join("tests/fixtures/formulas/shared-elements-at-point.tsv");
    let case = |(number, line): (usize, &str)| {
        let fields: [&str; 7] = line.split('\t').collect::<Vec<_>>().try_into().unwrap_or_else(|_| panic!("line {}: not 7 fields", number + 1));
        let [id, links, markup, anchor, place, distance, expected] = fields;
        let (x, y) = place.split_once(',').unwrap();
        Case {
            id: id.into(),
            links: match links {
                "off" => Links::Off,
                "elements" => Links::Elements,
                other => panic!("line {}: {other}", number + 1),
            },
            markup: markup.into(),
            anchor: (anchor != "-").then(|| anchor.split_once(':').map(|(row, name)| (row.parse().unwrap(), name.into())).unwrap()),
            x: x.parse().unwrap(),
            y: y.parse().unwrap(),
            distance: distance.parse().unwrap(),
            expected: expected.into(),
        }
    };
    std::fs::read_to_string(file).unwrap().lines().enumerate().map(case).collect()
}

impl Case {
    /// The point to look at, y up.
    pub fn point(&self, layout: &DisplayList) -> Point {
        let Some((row, anchor)) = &self.anchor else { return Point::new(self.x, -self.y) };
        let row = &layout.rows[*row];
        let element = row.elements.iter().find(|element| name(element) == *anchor).unwrap_or_else(|| panic!("{}: no {anchor}", self.id));
        Point::new(row.origin.x + element.frame.x + self.x * element.frame.width, row.origin.y + element.frame.max_y() - self.y * element.frame.height)
    }

    /// Compares what was found, each by its row, its place there and its distance, with what is expected.
    pub fn compare(&self, layout: &DisplayList, found: impl Iterator<Item = (usize, usize, f64)>) -> Result<(), String> {
        let actual: Vec<(String, f64)> = found.map(|(row, place, distance)| (format!("{row}:{}", name(&layout.rows[row].elements[place])), distance)).collect();
        let expected: Vec<(&str, f64)> = self.expected.split(' ').filter(|entry| *entry != "-").filter_map(|entry| {
            let (element, distance) = entry.rsplit_once(':')?;
            Some((element, distance.parse().ok()?))
        }).collect();
        let is_same = self.expected != "?" && actual.len() == expected.len() && actual.iter().zip(&expected).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= 0.01);
        let list: Vec<String> = actual.iter().map(|(element, distance)| format!("{element}:{distance:.2}")).collect();
        if is_same { Ok(()) } else { Err(format!("{}\t{}", self.id, if list.is_empty() { "-".into() } else { list.join(" ") })) }
    }
}
