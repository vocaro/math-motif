//! Which of the installed faces a font name in markup draws with. Each platform lists its faces in
//! its own way, and the choice among them is the same: `tests/fixtures/formulas/shared-named-faces.tsv`
//! has the cases that this and the Swift and Kotlin packages' own versions of it are tested by.

/// The least weight of a bold face.
const BOLD: f64 = 600.0;

/// What tells a face of a family from the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceStyle {
    /// From 1 to 1000, as CSS numbers weights: 400 is regular and 700 bold.
    pub weight: f64,
    /// In percent of the normal width.
    pub width: f64,
    /// Whether it is italic or oblique.
    pub is_italic: bool,
}

/// Whether two fonts' names are the same in upper or lower case, as CSS compares them.
pub fn is_same_name(name: &str, other: &str) -> bool {
    name.chars().flat_map(char::to_lowercase).eq(other.chars().flat_map(char::to_lowercase))
}

/// Of the faces that have a family's name, the one that the name alone stands for: of normal width,
/// upright and of regular weight, or the nearest to that, in this order. The first of equals.
pub fn plainest(faces: &[FaceStyle]) -> Option<usize> {
    let order = |&index: &usize| (((faces[index].width - 100.0).abs(), faces[index].is_italic), (faces[index].weight - 400.0).abs());
    (0..faces.len()).min_by(|a, b| {
        let (((width, is_italic), weight), ((other_width, other_is_italic), other_weight)) = (order(a), order(b));
        width.total_cmp(&other_width).then(is_italic.cmp(&other_is_italic)).then(weight.total_cmp(&other_weight))
    })
}

/// The face of `family` that has the styles asked for and is otherwise as `named` is: as wide, and bold
/// or italic if `named` is. `None` when `named` is to be used: it has the styles, or no face has them all.
pub fn styled(family: &[FaceStyle], named: FaceStyle, bold: bool, italic: bool) -> Option<usize> {
    let is_bold = named.weight >= BOLD;
    if (is_bold || !bold) && (named.is_italic || !italic) {
        return None;
    }
    let weight = if bold && !is_bold { 700.0 } else { named.weight };
    let distance = |index: &usize| (family[*index].weight - weight).abs();
    (0..family.len())
        .filter(|&index| {
            let face = family[index];
            face.width == named.width && face.is_italic == (italic || named.is_italic) && (face.weight >= BOLD || !(bold || is_bold))
        })
        // Of two as near, the lighter.
        .min_by(|a, b| distance(a).total_cmp(&distance(b)).then(family[*a].weight.total_cmp(&family[*b].weight)))
}
