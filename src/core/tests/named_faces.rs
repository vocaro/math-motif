//! Which face of a font family an `mglyph`'s `fontfamily` draws with, by the cases that every binding runs.

use math_motif::c_interface::{FaceStyle, plainest, styled};

#[test]
fn the_shared_cases_choose_their_faces() {
    let cases = include_str!("../../../tests/fixtures/formulas/shared-named-faces.tsv");
    assert_eq!(cases.lines().count(), 24);
    for line in cases.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, faces, named, asked, chosen] = fields[..] else { panic!("{line:?} is not a case") };
        let face = |face: &str| {
            let fields: Vec<&str> = face.split('/').collect();
            let [weight, width, slope] = fields[..] else { panic!("{id}: {face:?} is not a face") };
            FaceStyle { weight: weight.parse().unwrap(), width: width.parse().unwrap(), is_italic: slope == "italic" }
        };
        let faces: Vec<_> = faces.split(' ').map(face).collect();
        let named = if named == "family" { plainest(&faces).unwrap() } else { named.parse().unwrap() };
        let found = styled(&faces, faces[named], asked.contains("bold"), asked.contains("italic")).unwrap_or(named);
        assert_eq!(found, chosen.parse::<usize>().unwrap(), "{id}");
    }
    assert_eq!(plainest(&[]), None);
}
