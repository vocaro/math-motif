//! Which elements a layout has at a point: the cases of `tests/fixtures/formulas/shared-elements-at-point.tsv`,
//! which the tests of the bindings and of the C interface have too.

use common::at_point::{CASES, cases};
use math_motif::display::DisplayList;
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::layout::{Links, Style, lines};
use math_motif::mathml::parse;

mod common;

fn ahem() -> FontStack {
    let data = std::fs::read(common::repository().join("tests/fixtures/fonts/Ahem.ttf")).unwrap();
    FontStack::new(Face::new(data.into(), 0, &[]).unwrap().into())
}

fn laid_out(markup: &str, links: Links) -> DisplayList {
    lines(&parse(markup.as_bytes()).unwrap(), &ahem(), &Style::new(20.0).with_script_forms(true).with_links(links), f64::INFINITY, None).unwrap()
}

#[test]
fn shared_cases() {
    let cases = cases();
    assert_eq!(cases.len(), CASES);
    let mut wrong = Vec::new();
    for case in &cases {
        let layout = laid_out(&case.markup, case.links);
        let found = layout.elements_at(case.point(&layout), case.distance);
        let actual = found.iter().map(|found| (found.row, found.place, found.distance));
        if let Err(problem) = case.compare(&layout, actual) {
            wrong.push(problem);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every box is in the result once, for the point in the middle of it, and the result is in order.
#[test]
fn an_element_is_found_at_its_own_box() {
    let layout = laid_out("<math><mfrac><msqrt><mn>1</mn><mo>+</mo><mn>2</mn></msqrt><msup><mn>3</mn><mn>4</mn></msup></mfrac></math>", Links::Elements);
    let row = &layout.rows[0];
    for (place, element) in row.elements.iter().enumerate() {
        let middle = Point::new(row.origin.x + element.frame.x + element.frame.width / 2.0, row.origin.y + element.frame.y + element.frame.height / 2.0);
        assert!(layout.elements_at(middle, 0.0).iter().any(|found| found.place == place && found.distance == 0.0), "{element:?}");
        let all = layout.elements_at(middle, f64::INFINITY);
        assert_eq!(all.len(), row.elements.len());
        assert!(all.is_sorted_by(|a, b| a.distance <= b.distance + 1e-6), "{all:?}");
    }
}
