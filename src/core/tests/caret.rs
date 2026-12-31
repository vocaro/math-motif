use math_motif::display::Carets;
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::layout::{Links, Style, lines};
use math_motif::mathml::parse;
mod common;

fn at_width(markup: &str, width: f64) -> Carets {
    let data = std::fs::read(common::repository().join("tests/fixtures/fonts/Ahem.ttf")).unwrap();
    let fonts = FontStack::new(Face::new(data.into(), 0, &[]).unwrap().into());
    let tree = parse(markup.as_bytes()).unwrap();
    lines(&tree, &fonts, &Style::new(20.0).with_links(Links::Characters), width, None).unwrap().carets(&tree)
}

fn stops(markup: &str) -> Carets {
    at_width(markup, f64::INFINITY)
}

#[test]
fn token_boundaries_and_bias() {
    let map = stops("<math><mn>123</mn><mi>sin</mi><mtext>aé</mtext></math>");
    let stops = map.stops();
    assert_eq!(stops.iter().map(|s| (s.element,s.offset)).collect::<Vec<_>>(), [(1,0),(1,1),(1,2),(1,3),(2,0),(2,3),(3,0),(3,1),(3,3)]);
    assert_eq!(map.nearest(Point::new(10.,0.),false), Some(0));
    assert_eq!(map.nearest(Point::new(10.,0.),true), Some(1));
    assert_eq!(map.nearest(Point::new(f64::NAN,0.),true), None);
    assert_eq!(map.selection(0,3)[0].width,60.);
    assert_eq!(map.selection(3,0),map.selection(0,3));
    assert!(map.selection(2,2).is_empty());
    assert!(map.selection(0,usize::MAX).is_empty());
}

#[test]
fn rows_and_direction() {
    let map = stops(r#"<math><mi>a</mi><mo linebreak="newline">+</mo><mi>b</mi></math>"#);
    let rectangles = map.selection(0, map.stops().len() - 1);
    let rows = map.stops().iter().map(|s| s.row).collect::<Vec<_>>();
    assert_eq!(rows, [0, 0, 1, 1, 1, 1]);
    for pair in map.stops().chunks_exact(2) {
        let line = pair[0].line;
        assert!(rectangles.iter().any(|r| r.y == line.y && r.height == line.height && r.x <= line.x && r.max_x() >= pair[1].line.x));
    }
    assert!(rectangles.iter().all(|r| r.height > 0.0 && r.height < 21.0), "{rectangles:?}");
    let rtl = stops(r#"<math dir="rtl"><mi>a</mi><mi>b</mi></math>"#);
    assert!(rtl.stops()[0].line.x > rtl.stops()[3].line.x);
    assert_eq!(rtl.selection(0,3)[0].width,40.);
}

#[test]
fn text_wrap_keeps_both_visual_edges_of_one_boundary() {
    let map = at_width("<math><mtext>one two three</mtext></math>", 110.0);
    let stops = map.stops();
    let rows = stops.last().unwrap().row + 1;
    assert!(rows > 1);
    for (i, pair) in stops.windows(2).enumerate() {
        if pair[0].row != pair[1].row {
            assert_eq!(pair[0].offset, pair[1].offset);
            assert!(map.selection(i, i + 1).is_empty());
        }
    }
    assert_eq!(map.selection(0, stops.len() - 1).len(), rows);
}

#[test]
fn an_empty_slot_and_nested_fraction_have_separate_positions() {
    let map = stops("<math><mfrac><mrow/><mn>23</mn></mfrac></math>");
    assert_eq!(map.stops().iter().map(|s| s.element).collect::<Vec<_>>(), [2,3,3,3]);
    assert!(map.stops()[0].line.y > map.stops()[1].line.y);
    assert_eq!(map.selection(0,3).len(),1);
}

#[test]
fn coincident_edges_and_off_formula_points() {
    let map = stops("<math><mn>1</mn><mn>2</mn></math>");
    let shared = Point::new(20., 0.);
    assert_eq!(map.nearest(shared, false), Some(1));
    assert_eq!(map.nearest(shared, true), Some(2));
    assert_eq!(map.nearest(Point::new(500., 200.), false), Some(3));
    assert!(map.selection(1, 2).is_empty());
    let empty = Carets::default();
    assert_eq!(empty.nearest(shared, false), None);
    assert!(empty.selection(0, 0).is_empty());
}

#[test]
fn table_cells_and_scripts_follow_the_tree() {
    let map = stops("<math><mtable><mtr><mtd><msup><mi>x</mi><mn>2</mn></msup></mtd><mtd><mi>y</mi></mtd></mtr></mtable></math>");
    assert_eq!(map.stops().iter().map(|s| s.element).collect::<Vec<_>>(), [5, 5, 6, 6, 8, 8]);
    assert_eq!(map.selection(0, 5).len(), 3);
    for (i, stop) in map.stops().iter().enumerate() {
        let point = Point::new(stop.line.x, stop.line.y + stop.line.height / 2.);
        assert_eq!(map.nearest(point, false), Some(i), "{:?}", map.stops());
    }
}
