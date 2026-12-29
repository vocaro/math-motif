//! Which elements a layout has at a point.

use std::cmp::Reverse;
use std::collections::HashSet;

use super::{DisplayList, Row};
use crate::geometry::{Point, Rect};

/// An element at a point of a layout, or near it: see [`DisplayList::elements_at`].
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub struct FoundElement {
    /// Which of the layout's [`rows`](DisplayList::rows) has the box that was found.
    pub row: usize,
    /// Which of that row's [`elements`](Row::elements) it is.
    pub place: usize,
    /// How far the point is from the box, in points: 0 in it and on its edges.
    pub distance: f64,
}

impl DisplayList {
    /// The elements whose boxes are no farther than `distance` from `point`, both in the coordinates of
    /// the layout: from the left end of its first row's baseline, y up.
    ///
    /// The closest is first. Of those that are as close, the one that comes later in the document is
    /// first, so that an element is before those that hold it. An element with several boxes, as one that
    /// breaks over rows has, is there once, with its closest.
    ///
    /// These are the elements that the [`rows`](DisplayList::rows) list: the marked ones, or with
    /// [`links`](crate::layout::Style::links) every one. Nothing is found for a point that is not finite,
    /// and for a distance that is negative or not a number. An infinite distance finds them all.
    ///
    /// It looks at each box once, and sorts those that it finds.
    pub fn elements_at(&self, point: Point, distance: f64) -> Vec<FoundElement> {
        ElementBoxes::new(&self.rows).at(point, distance)
    }
}

/// Boxes whose distances differ by no more than this, in points, are as close as each other. The edges that
/// an element shares with one that holds it are added up in another order, and differ in their last digits.
const SAME_DISTANCE: f64 = 1e-6;

struct ElementBox {
    /// In the coordinates of the layout.
    rect: Rect,
    /// Which element's it is: a number that is greater for one later in the document.
    order: usize,
    row: usize,
    place: usize,
}

/// The boxes of the elements of a layout, and no more of it, to look up by a point: for a host that does not
/// keep the layout itself.
pub struct ElementBoxes(Vec<ElementBox>);

impl ElementBoxes {
    /// The boxes in `rows`, those of one layout.
    pub fn new(rows: &[Row]) -> Self {
        let boxes = rows.iter().enumerate().flat_map(|(index, row)| {
            row.elements.iter().enumerate().map(move |(place, element)| ElementBox {
                rect: element.frame.offset(row.origin.x, row.origin.y),
                order: element.order,
                row: index,
                place,
            })
        });
        ElementBoxes(boxes.collect())
    }

    /// Whether the layout has no element's box.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// As [`DisplayList::elements_at`].
    pub fn at(&self, point: Point, distance: f64) -> Vec<FoundElement> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Vec::new();
        }
        let mut near: Vec<(f64, &ElementBox)> =
            self.0.iter().map(|found| (away(&found.rect, point), found)).filter(|&(away, _)| away <= distance).collect();
        near.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut rest = near.as_mut_slice();
        while let Some(&(least, _)) = rest.first() {
            let (same, farther) = rest.split_at_mut(rest.partition_point(|&(away, _)| away <= least + SAME_DISTANCE));
            // The sort keeps the closest box of an element before its others.
            same.sort_by_key(|(_, found)| Reverse(found.order));
            let new = same.iter().filter(|(_, found)| seen.insert(found.order));
            result.extend(new.map(|&(distance, found)| FoundElement { row: found.row, place: found.place, distance }));
            rest = farther;
        }
        result
    }
}

/// How far `point` is from `rect`.
fn away(rect: &Rect, point: Point) -> f64 {
    let beside = (rect.x - point.x).max(point.x - rect.max_x()).max(0.0);
    let above = (rect.y - point.y).max(point.y - rect.max_y()).max(0.0);
    beside.hypot(above)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::PlacedElement;

    fn row(origin: Point, boxes: &[(usize, Rect)]) -> Row {
        let element = |&(order, frame): &(usize, Rect)| PlacedElement { index: None, id: None, href: None, frame, order };
        let mut row = Row::default();
        (row.origin, row.elements) = (origin, boxes.iter().map(element).collect());
        row
    }

    fn found(rows: &[Row], point: Point, distance: f64) -> Vec<(usize, usize, f64)> {
        ElementBoxes::new(rows).at(point, distance).iter().map(|found| (found.row, found.place, found.distance)).collect()
    }

    #[test]
    fn the_edges_that_boxes_share_are_as_far() {
        // The outer box starts by a last digit closer to the point, as when its edge is added up otherwise.
        let start = 0.1 + 0.2;
        assert!(start > 0.3);
        let rows = [row(Point::default(), &[(0, Rect::new(0.3, 0.0, 9.0, 9.0)), (1, Rect::new(start, 0.0, 5.0, 5.0))])];
        let places: Vec<usize> = ElementBoxes::new(&rows).at(Point::new(0.0, 1.0), 3.0).iter().map(|found| found.place).collect();
        assert_eq!(places, [1, 0]);
    }

    #[test]
    fn an_element_with_several_boxes_is_found_with_its_closest() {
        let rows = [
            row(Point::new(0.0, 0.0), &[(0, Rect::new(0.0, 0.0, 10.0, 10.0)), (1, Rect::new(0.0, 0.0, 4.0, 10.0)), (1, Rect::new(6.0, 0.0, 4.0, 10.0))]),
            row(Point::new(5.0, -20.0), &[(0, Rect::new(0.0, 0.0, 10.0, 10.0))]),
        ];
        assert_eq!(found(&rows, Point::new(5.75, 5.0), 100.0), [(0, 0, 0.0), (0, 2, 0.25)]);
        assert_eq!(found(&rows, Point::new(6.0, -12.0), 100.0), [(1, 0, 0.0), (0, 2, 12.0)]);
    }

    /// Eight times the boxes take about eight times as long, where a search that compared them with each other
    /// would take 64 times.
    #[test]
    fn a_search_looks_at_each_box_once() {
        let time = |count: usize| {
            let boxes: Vec<(usize, Rect)> = (0..count).map(|index| (index, Rect::new((index * 7_919 % count) as f64, 0.0, 1.5, 1.0))).collect();
            let boxes = ElementBoxes::new(&[row(Point::default(), &boxes)]);
            let search = || {
                let start = std::time::Instant::now();
                assert_eq!(boxes.at(Point::new(5.0, 0.5), f64::INFINITY).len(), count);
                start.elapsed()
            };
            (0..5).map(|_| search()).min().unwrap()
        };
        let (few, many) = (time(10_000), time(80_000));
        assert!(many < few * 32, "{few:?} for 10,000 and {many:?} for 80,000");
    }

    #[test]
    fn what_is_no_place_finds_nothing() {
        let rows = [row(Point::default(), &[(0, Rect::new(0.0, 0.0, 10.0, 10.0))])];
        let inside = Point::new(5.0, 5.0);
        assert_eq!(found(&rows, inside, 0.0), [(0, 0, 0.0)]);
        assert_eq!(found(&rows, inside, -0.0), [(0, 0, 0.0)]);
        assert_eq!(found(&rows, Point::new(10.0, 10.0), 0.0), [(0, 0, 0.0)]);
        for distance in [-1.0, f64::MIN_POSITIVE * -1.0, f64::NEG_INFINITY, f64::NAN] {
            assert_eq!(found(&rows, inside, distance), []);
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(found(&rows, Point::new(bad, 5.0), f64::INFINITY), []);
            assert_eq!(found(&rows, Point::new(5.0, bad), f64::INFINITY), []);
        }
        // A distance too great for a number is still no farther than an infinite one.
        assert_eq!(found(&rows, Point::new(f64::MAX, -f64::MAX), f64::INFINITY), [(0, 0, f64::INFINITY)]);
        assert_eq!(found(&[], inside, f64::INFINITY), []);
    }
}
