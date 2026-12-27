//! Geometry and the display list.

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use math_motif::display::{Color, DisplayList, Item, Row};
use math_motif::geometry::{Affine, Path, PathElement, Point, Rect};

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn assert_rect(actual: Rect, expected: Rect, tolerance: f64) {
    let pairs = [(actual.x, expected.x), (actual.y, expected.y), (actual.width, expected.width), (actual.height, expected.height)];
    assert!(pairs.iter().all(|&(a, b)| close(a, b, tolerance)), "{actual:?} vs {expected:?}");
}

#[test]
fn shapes_bound_to_their_rectangles() {
    let r = Rect::new(2.0, -3.0, 10.0, 6.0);
    for add in [Path::add_rect as fn(&mut Path, Rect), Path::add_ellipse] {
        let mut path = Path::new();
        add(&mut path, r);
        assert_rect(path.bounds().unwrap(), r, 1e-9);
        assert_eq!(path.elements.last(), Some(&PathElement::Close));
    }
    for radius in [0.0, 1.5, 100.0] {
        let mut path = Path::new();
        path.add_rounded_rect(r, radius);
        assert_rect(path.bounds().unwrap(), r, 1e-9);
    }
    assert!(Path::new().bounds().is_none());
}

#[test]
fn curves_bound_by_their_extrema_not_their_controls() {
    let mut quad = Path::new();
    quad.move_to(Point::new(0.0, 0.0));
    quad.quad_to(Point::new(5.0, 10.0), Point::new(10.0, 0.0));
    // The control point is at 10; the curve peaks halfway.
    assert_rect(quad.bounds().unwrap(), Rect::new(0.0, 0.0, 10.0, 5.0), 1e-9);

    let mut cubic = Path::new();
    cubic.move_to(Point::new(0.0, 0.0));
    cubic.curve_to(Point::new(0.0, 8.0), Point::new(10.0, 8.0), Point::new(10.0, 0.0));
    assert_rect(cubic.bounds().unwrap(), Rect::new(0.0, 0.0, 10.0, 6.0), 1e-9);
}

#[test]
fn arcs_follow_the_circle() {
    let center = Point::new(1.0, 2.0);
    for (start, delta) in [(0.0, FRAC_PI_2), (-FRAC_PI_2, PI), (0.3, -2.5 * PI), (0.0, 2.0 * PI)] {
        let mut path = Path::new();
        path.add_relative_arc(center, 4.0, start, delta);
        let mut ends = Vec::new();
        for element in &path.elements {
            match element {
                PathElement::MoveTo(p) | PathElement::LineTo(p) | PathElement::CurveTo(_, _, p) => ends.push(*p),
                other => panic!("unexpected {other:?}"),
            }
        }
        for p in &ends {
            assert!(close(((p.x - center.x).powi(2) + (p.y - center.y).powi(2)).sqrt(), 4.0, 1e-9));
        }
        let last = ends.last().unwrap();
        assert!(close(last.x, center.x + 4.0 * (start + delta).cos(), 1e-9));
        assert!(close(last.y, center.y + 4.0 * (start + delta).sin(), 1e-9));
        // Each cubic is at most a quarter turn, which stays within 0.03% of the radius.
        let bounds = path.bounds().unwrap();
        assert!(bounds.x >= center.x - 4.0 * 1.0003 && bounds.max_x() <= center.x + 4.0 * 1.0003);
    }
    // A second arc joins the first with a line.
    let mut path = Path::new();
    path.add_relative_arc(center, 1.0, 0.0, PI);
    path.add_relative_arc(center, 2.0, PI, PI);
    assert!(path.elements.iter().any(|e| matches!(e, PathElement::LineTo(_))));
    // Degenerate arcs add only their start.
    let mut path = Path::new();
    path.add_relative_arc(center, 1.0, 0.0, f64::NAN);
    assert_eq!(path.elements.len(), 1);
}

#[test]
fn transforms_compose_in_order() {
    let scale = Affine::scale(2.0, -1.0);
    let move_by = Affine::translation(3.0, 4.0);
    let p = Point::new(1.0, 1.0);
    assert_eq!(scale.then(&move_by).apply(p), Point::new(5.0, 3.0));
    assert_eq!(move_by.then(&scale).apply(p), Point::new(8.0, -5.0));
    let mut path = Path::new();
    path.add_rect(Rect::new(0.0, 0.0, 1.0, 1.0));
    assert_rect(path.transformed(&scale.then(&move_by)).bounds().unwrap(), Rect::new(3.0, 3.0, 2.0, 1.0), 1e-12);
    assert_eq!(Affine::IDENTITY.apply(p), p);
}

fn row(origin: Point, items: Vec<Item>) -> Row {
    let mut row = Row::default();
    (row.origin, row.items) = (origin, Arc::new(items));
    row
}

#[test]
fn draw_commands_flatten_groups_in_order() {
    let red = Color { red: 1.0, ..Color::BLACK };
    let inner = Item::Group { items: Arc::new(vec![Item::Rect(Rect::new(0.0, 0.0, 1.0, 1.0), red)]), at: Point::new(5.0, 6.0), frames: Vec::new() };
    let outer = Item::Group { items: Arc::new(vec![inner, Item::Rect(Rect::new(0.0, 0.0, 2.0, 2.0), Color::BLACK)]), at: Point::new(1.0, 1.0), frames: Vec::new() };
    let mut list = DisplayList::default();
    list.rows = vec![
        row(Point::default(), vec![outer, Item::Rect(Rect::new(0.0, 0.0, 3.0, 3.0), Color::BLACK)]),
        row(Point::new(0.0, -20.0), vec![Item::Rect(Rect::new(0.0, 0.0, 4.0, 4.0), red)]),
    ];
    let commands = list.draw_commands(Point::new(100.0, 0.0));
    let origins: Vec<Point> = commands.iter().map(|c| c.origin).collect();
    assert_eq!(origins, vec![Point::new(106.0, 7.0), Point::new(101.0, 1.0), Point::new(100.0, 0.0), Point::new(100.0, -20.0)]);
    let widths: Vec<f64> = commands.iter().map(|c| match c.item { Item::Rect(r, _) => r.width, _ => 0.0 }).collect();
    assert_eq!(widths, vec![1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn deep_nesting_flattens_without_recursion() {
    let mut item = Item::Rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::BLACK);
    for _ in 0..200_000 {
        item = Item::Group { items: Arc::new(vec![item]), at: Point::new(1.0, 0.0), frames: Vec::new() };
    }
    let row = row(Point::default(), vec![item]);
    let commands = row.draw_commands(Point::default());
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].origin, Point::new(200_000.0, 0.0));
    // Dropping a deep chain of `Arc`s recurses; leak it rather than overflow the test's stack.
    std::mem::forget(row);
}
