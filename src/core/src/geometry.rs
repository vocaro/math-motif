//! Geometry in points or design units, y up: points, rectangles, affine transforms and paths.
//!
//! Paths hold only moves, lines, quadratic and cubic Béziers and closes, so any renderer can
//! draw them. Rounded rectangles, ellipses and arcs are converted to cubics as they are added.
//! Points, rectangles and transforms are laid out as C does, so the C interface lends them as they are.

use std::f64::consts::FRAC_PI_2;

/// A point, or the offset from one point to another.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[repr(C)]
pub struct Point {
    /// The horizontal coordinate, which grows to the right.
    pub x: f64,
    /// The vertical coordinate, which grows upward.
    pub y: f64,
}

impl Point {
    /// The point (`x`, `y`).
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// A rectangle with its origin at the minimum corner.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[repr(C)]
pub struct Rect {
    /// The left edge.
    pub x: f64,
    /// The bottom edge.
    pub y: f64,
    /// From the left edge to the right.
    pub width: f64,
    /// From the bottom edge to the top.
    pub height: f64,
}

impl Rect {
    /// The rectangle with a corner at (`x`, `y`). A negative width or height, as hostile lengths and
    /// spacing give, reaches left or down from there: the same rectangle has its least corner there.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        let (x, width) = if width < 0.0 { (x + width, -width) } else { (x, width) };
        let (y, height) = if height < 0.0 { (y + height, -height) } else { (y, height) };
        Self { x, y, width, height }
    }

    /// The right edge.
    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    /// The top edge.
    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    /// The rectangle moved by (`dx`, `dy`).
    pub fn offset(&self, dx: f64, dy: f64) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..*self }
    }

    /// The smallest rectangle containing both.
    pub fn union(&self, other: &Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect::new(x, y, self.max_x().max(other.max_x()) - x, self.max_y().max(other.max_y()) - y)
    }
}

/// An affine transform mapping (x, y) to (a·x + c·y + tx, b·x + d·y + ty).
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(C)]
pub struct Affine {
    /// What a unit of x adds to x.
    pub a: f64,
    /// What a unit of x adds to y.
    pub b: f64,
    /// What a unit of y adds to x.
    pub c: f64,
    /// What a unit of y adds to y.
    pub d: f64,
    /// What is added to every x.
    pub tx: f64,
    /// What is added to every y.
    pub ty: f64,
}

impl Affine {
    /// The transform that leaves every point where it is.
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    /// The transform that multiplies x by `sx` and y by `sy`.
    pub const fn scale(sx: f64, sy: f64) -> Self {
        Affine { a: sx, b: 0.0, c: 0.0, d: sy, tx: 0.0, ty: 0.0 }
    }

    /// The transform that moves every point by (`tx`, `ty`).
    pub const fn translation(tx: f64, ty: f64) -> Self {
        Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx, ty }
    }

    /// Where the transform takes `p`.
    pub fn apply(&self, p: Point) -> Point {
        Point::new(self.a * p.x + self.c * p.y + self.tx, self.b * p.x + self.d * p.y + self.ty)
    }

    /// The transform that applies `self`, then `next`.
    pub fn then(&self, next: &Affine) -> Affine {
        Affine {
            a: next.a * self.a + next.c * self.b,
            b: next.b * self.a + next.d * self.b,
            c: next.a * self.c + next.c * self.d,
            d: next.b * self.c + next.d * self.d,
            tx: next.a * self.tx + next.c * self.ty + next.tx,
            ty: next.b * self.tx + next.d * self.ty + next.ty,
        }
    }
}

/// One step of a path.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathElement {
    /// Starts a subpath at a point.
    MoveTo(Point),
    /// A straight line to a point.
    LineTo(Point),
    /// A quadratic Bézier: its control point, then the point it ends at.
    QuadTo(Point, Point),
    /// A cubic Bézier: its two control points, then the point it ends at.
    CurveTo(Point, Point, Point),
    /// A straight line back to where the subpath started, which ends the subpath.
    Close,
}

/// How far a cubic's control points sit along the tangents to approximate a quarter circle.
const KAPPA: f64 = 0.552_284_749_830_793_4;

/// Subpaths of lines and Bézier curves, to stroke or to fill.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Path {
    /// The steps, in the order they are drawn.
    pub elements: Vec<PathElement>,
}

impl Path {
    /// A path with no elements.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the path has no elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Starts a subpath at `p`.
    pub fn move_to(&mut self, p: Point) {
        self.elements.push(PathElement::MoveTo(p));
    }

    /// Adds a straight line to `p`.
    pub fn line_to(&mut self, p: Point) {
        self.elements.push(PathElement::LineTo(p));
    }

    /// Adds a quadratic Bézier to `p`.
    pub fn quad_to(&mut self, control: Point, p: Point) {
        self.elements.push(PathElement::QuadTo(control, p));
    }

    /// Adds a cubic Bézier to `p`.
    pub fn curve_to(&mut self, c0: Point, c1: Point, p: Point) {
        self.elements.push(PathElement::CurveTo(c0, c1, p));
    }

    /// Ends the subpath with a straight line back to where it started.
    pub fn close(&mut self) {
        self.elements.push(PathElement::Close);
    }

    /// A closed rectangle, counterclockwise from its minimum corner.
    pub fn add_rect(&mut self, r: Rect) {
        self.move_to(Point::new(r.x, r.y));
        self.line_to(Point::new(r.max_x(), r.y));
        self.line_to(Point::new(r.max_x(), r.max_y()));
        self.line_to(Point::new(r.x, r.max_y()));
        self.close();
    }

    /// The ellipse inscribed in `r`, as four cubics.
    pub fn add_ellipse(&mut self, r: Rect) {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        let (rx, ry) = (r.width / 2.0, r.height / 2.0);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        self.move_to(Point::new(cx + rx, cy));
        self.curve_to(Point::new(cx + rx, cy + ky), Point::new(cx + kx, cy + ry), Point::new(cx, cy + ry));
        self.curve_to(Point::new(cx - kx, cy + ry), Point::new(cx - rx, cy + ky), Point::new(cx - rx, cy));
        self.curve_to(Point::new(cx - rx, cy - ky), Point::new(cx - kx, cy - ry), Point::new(cx, cy - ry));
        self.curve_to(Point::new(cx + kx, cy - ry), Point::new(cx + rx, cy - ky), Point::new(cx + rx, cy));
        self.close();
    }

    /// A rectangle with corners rounded to `radius`, clamped to half of each side.
    pub fn add_rounded_rect(&mut self, r: Rect, radius: f64) {
        let rx = radius.max(0.0).min(r.width / 2.0);
        let ry = radius.max(0.0).min(r.height / 2.0);
        if rx == 0.0 || ry == 0.0 {
            return self.add_rect(r);
        }
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        let (x0, y0, x1, y1) = (r.x, r.y, r.max_x(), r.max_y());
        self.move_to(Point::new(x0 + rx, y0));
        self.line_to(Point::new(x1 - rx, y0));
        self.curve_to(Point::new(x1 - rx + kx, y0), Point::new(x1, y0 + ry - ky), Point::new(x1, y0 + ry));
        self.line_to(Point::new(x1, y1 - ry));
        self.curve_to(Point::new(x1, y1 - ry + ky), Point::new(x1 - rx + kx, y1), Point::new(x1 - rx, y1));
        self.line_to(Point::new(x0 + rx, y1));
        self.curve_to(Point::new(x0 + rx - kx, y1), Point::new(x0, y1 - ry + ky), Point::new(x0, y1 - ry));
        self.line_to(Point::new(x0, y0 + ry));
        self.curve_to(Point::new(x0, y0 + ry - ky), Point::new(x0 + rx - kx, y0), Point::new(x0 + rx, y0));
        self.close();
    }

    /// A circular arc from `start` sweeping `delta` radians (positive is counterclockwise),
    /// joined to the current point by a line, or starting a subpath when there is none.
    pub fn add_relative_arc(&mut self, center: Point, radius: f64, start: f64, delta: f64) {
        let at = |angle: f64| Point::new(center.x + radius * angle.cos(), center.y + radius * angle.sin());
        let first = at(start);
        if self.elements.is_empty() || matches!(self.elements.last(), Some(PathElement::Close)) {
            self.move_to(first);
        } else {
            self.line_to(first);
        }
        if !delta.is_finite() || delta == 0.0 || radius <= 0.0 {
            return;
        }
        let segments = (delta.abs() / FRAC_PI_2).ceil().max(1.0) as usize;
        let step = delta / segments as f64;
        let handle = 4.0 / 3.0 * (step / 4.0).tan() * radius;
        let mut angle = start;
        for _ in 0..segments {
            let next = angle + step;
            let (p0, p3) = (at(angle), at(next));
            let c0 = Point::new(p0.x - handle * angle.sin(), p0.y + handle * angle.cos());
            let c1 = Point::new(p3.x + handle * next.sin(), p3.y - handle * next.cos());
            self.curve_to(c0, c1, p3);
            angle = next;
        }
    }

    /// The path with each of its points where `t` takes it.
    pub fn transformed(&self, t: &Affine) -> Path {
        let map = |e: &PathElement| match *e {
            PathElement::MoveTo(p) => PathElement::MoveTo(t.apply(p)),
            PathElement::LineTo(p) => PathElement::LineTo(t.apply(p)),
            PathElement::QuadTo(c, p) => PathElement::QuadTo(t.apply(c), t.apply(p)),
            PathElement::CurveTo(c0, c1, p) => PathElement::CurveTo(t.apply(c0), t.apply(c1), t.apply(p)),
            PathElement::Close => PathElement::Close,
        };
        Path { elements: self.elements.iter().map(map).collect() }
    }

    /// The exact bounds of the path's curves, or `None` for an empty path.
    pub fn bounds(&self) -> Option<Rect> {
        let mut extent = Extent::default();
        let mut current = Point::default();
        let mut start = Point::default();
        for element in &self.elements {
            match *element {
                PathElement::MoveTo(p) => {
                    extent.include(p);
                    (current, start) = (p, p);
                }
                PathElement::LineTo(p) => {
                    extent.include(p);
                    current = p;
                }
                PathElement::QuadTo(c, p) => {
                    extent.quad(current, c, p);
                    current = p;
                }
                PathElement::CurveTo(c0, c1, p) => {
                    extent.cubic(current, c0, c1, p);
                    current = p;
                }
                PathElement::Close => current = start,
            }
        }
        extent.rect()
    }
}

/// The running extent of points and the turning points of curves.
#[derive(Default, Clone, Copy)]
pub(crate) struct Extent {
    bounds: Option<(f64, f64, f64, f64)>,
}

impl Extent {
    /// Includes a point.
    pub fn include(&mut self, p: Point) {
        self.bounds = Some(match self.bounds {
            None => (p.x, p.y, p.x, p.y),
            Some((x0, y0, x1, y1)) => (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)),
        });
    }

    /// Includes a quadratic Bézier from `p0`.
    pub fn quad(&mut self, p0: Point, c: Point, p: Point) {
        let at = |t: f64, a: f64, b: f64, e: f64| {
            let u = 1.0 - t;
            u * u * a + 2.0 * u * t * b + t * t * e
        };
        for t in [quadratic_extremum(p0.x, c.x, p.x), quadratic_extremum(p0.y, c.y, p.y)].into_iter().flatten() {
            self.include(Point::new(at(t, p0.x, c.x, p.x), at(t, p0.y, c.y, p.y)));
        }
        self.include(p);
    }

    /// Includes a cubic Bézier from `p0`.
    pub fn cubic(&mut self, p0: Point, c0: Point, c1: Point, p: Point) {
        let at = |t: f64, a: f64, b: f64, c: f64, e: f64| {
            let u = 1.0 - t;
            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * e
        };
        let mut parameters = cubic_extrema(p0.x, c0.x, c1.x, p.x);
        parameters.extend(cubic_extrema(p0.y, c0.y, c1.y, p.y));
        for t in parameters {
            self.include(Point::new(at(t, p0.x, c0.x, c1.x, p.x), at(t, p0.y, c0.y, c1.y, p.y)));
        }
        self.include(p);
    }

    /// The smallest rectangle around what was included, or `None` when nothing was.
    pub fn rect(&self) -> Option<Rect> {
        self.bounds.map(|(x0, y0, x1, y1)| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// The parameter in (0, 1) where a quadratic Bézier coordinate turns, if any.
fn quadratic_extremum(p0: f64, p1: f64, p2: f64) -> Option<f64> {
    let denominator = p0 - 2.0 * p1 + p2;
    if denominator == 0.0 {
        return None;
    }
    let t = (p0 - p1) / denominator;
    (t > 0.0 && t < 1.0).then_some(t)
}

/// The parameters in (0, 1) where a cubic Bézier coordinate turns.
fn cubic_extrema(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    // The derivative's coefficients, divided by 3.
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    let mut roots = Vec::with_capacity(2);
    if a.abs() < 1e-12 {
        if b != 0.0 {
            roots.push(-c / b);
        }
    } else {
        let discriminant = b * b - 4.0 * a * c;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            roots.push((-b + root) / (2.0 * a));
            roots.push((-b - root) / (2.0 * a));
        }
    }
    roots.retain(|&t| t > 0.0 && t < 1.0);
    roots
}
