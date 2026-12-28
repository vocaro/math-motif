//! Tables whose cells break into lines to fit a width, with tables, frames, labels and phantoms
//! in the cells, in STIX Two Math at 20 points. Each test asserts what the Swift test it is named
//! after asserts through the binding, in `tests/apple/TableWrappingIntegrationTests.swift` and
//! `NestedTableWrappingTests.swift`, read here from the core's own layout as `common::drawn` says.

mod common;

use common::drawn::{Formula, Setting, assert_covers_ink, near};
use math_motif::Error;
use math_motif::limits::Limit;
use math_motif::mathml::Node;

const TEXT: &str = "<mtext>alpha beta gamma delta epsilon zeta eta theta</mtext>";

/// Fails unless `formula` draws something, all of it in its box.
#[track_caller]
fn assert_contains_ink(formula: &Formula, what: &str) {
    assert!(formula.ink().is_some(), "{what}");
    assert_covers_ink(formula, 0.5, what);
}

// `TableWrappingIntegrationTests.swift`

#[test]
fn grouped_phantoms_keep_geometry_without_revealing_their_ink() {
    let Some(setting) = Setting::stix() else { return };
    let number = "<maligngroup/><mn mathcolor='red'>1.25</mn>";
    let table = |first: &str| {
        format!(
            "<mtable frame='solid' groupalign='{{decimalpoint}}'><mtr><mtd>{first}</mtd></mtr>\
             <mtr><mtd><maligngroup/><mn mathcolor='lime'>12.5</mn></mtd></mtr></mtable>"
        )
    };
    let (visible, hidden) = (setting.formula(&table(number)), setting.formula(&table(&format!("<mphantom>{number}</mphantom>"))));
    near(hidden.width, visible.width, 0.001, "the width");
    near(hidden.ascent, visible.ascent, 0.001, "the ascent");
    near(hidden.descent, visible.descent, 0.001, "the descent");
    assert!(visible.inks().red.is_some());
    assert!(hidden.inks().red.is_none(), "aligning groups must preserve phantom visibility");
    assert!(hidden.inks().green.is_some());
}

#[test]
fn nested_tables_narrow_through_default_padding_and_phantom_rows() {
    let Some(setting) = Setting::stix() else { return };
    let inner = format!("<mtable frame='solid'><mtr><mtd>{TEXT}</mtd></mtr></mtable>");
    let table = |content: &str| {
        format!(
            "<mtable frame='dashed' rowalign='top'><mtr><mtd columnspan='2'>{content}</mtd><mtd>{TEXT}</mtd></mtr>\
             <mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd><mtd><mi>z</mi></mtd></mtr></mtable>"
        )
    };
    let (natural, minimum) = (setting.formula(&table(&inner)), setting.formula_at(&table(&inner), 0.0));
    for width in [(natural.width + minimum.width) / 2.0, minimum.widest_unbreakable] {
        let visible = setting.formula_at(&table(&inner), width);
        for wrapper in ["mpadded", "mphantom"] {
            let result = setting.formula_at(&table(&format!("<{wrapper}>{inner}</{wrapper}>")), width);
            assert!(result.width <= width + 0.001, "{wrapper} at {width}");
            near(result.width, visible.width, 0.001, wrapper);
            near(result.height(), visible.height(), 0.001, wrapper);
            assert_contains_ink(&result, wrapper);
        }
    }
}

#[test]
fn decorated_cells_reproduce_their_feasible_width_after_wrapping() {
    let Some(setting) = Setting::stix() else { return };
    let content = format!("{TEXT}<mspace linebreak='newline'/>{TEXT}");
    for (opening, closing) in [("merror", "merror"), ("mrow mathbackground='blue'", "mrow")] {
        let body = format!(
            "<mtable frame='solid' rowalign='bottom'><mtr><mtd><{opening}>{content}</{closing}></mtd>\
             <mtd>{TEXT}</mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>"
        );
        let (natural, minimum) = (setting.formula(&body), setting.formula_at(&body, 0.0));
        assert!(minimum.width < natural.width, "{opening}");
        let exact = setting.formula_at(&body, minimum.widest_unbreakable);
        assert!(exact.width <= minimum.widest_unbreakable + 0.001, "{opening}");
        assert!(exact.height() > natural.height(), "{opening}");
        assert_eq!(exact.rows.len(), 1, "the table remains one outer row");
        assert_contains_ink(&exact, opening);
        let decoration = if closing == "merror" { exact.inks().red } else { exact.inks().blue };
        assert!(decoration.is_some(), "decoration remains intact");
    }
}

// `NestedTableWrappingTests.swift`

fn table(content: &str, neighbor: &str, attributes: &str) -> String {
    let second = if neighbor.is_empty() { String::new() } else { format!("<mtd>{neighbor}</mtd>") };
    format!("<mtable {attributes}><mtr><mtd>{content}</mtd>{second}</mtr></mtable>")
}

#[test]
fn nested_tables_narrow_at_assigned_cell_width() {
    let Some(setting) = Setting::stix() else { return };
    let inner = table(TEXT, "", "frame=\"solid\"");
    let bodies = [
        table(&inner, TEXT, ""),
        table(&table(&inner, "<mi>x</mi>", ""), TEXT, ""),
        table(&format!("{inner}<mo>+</mo>{inner}"), TEXT, ""),
        table(&inner, &table(TEXT, "", ""), ""),
        table(&format!("{inner}<mspace linebreak=\"newline\"/>{TEXT}"), TEXT, ""),
    ];
    for body in bodies {
        let (natural, minimum) = (setting.formula(&body), setting.formula_at(&body, 0.0));
        assert!(minimum.width < natural.width * 0.8, "{body}");
        assert!(minimum.height() > natural.height(), "{body}");
        let intermediate = (natural.width + minimum.width) / 2.0;
        for width in [natural.width, intermediate, minimum.widest_unbreakable] {
            let fitted = setting.formula_at(&body, width);
            assert!(fitted.width <= width + 0.001, "{body}");
            if width == intermediate {
                assert!(fitted.height() > natural.height(), "{body}");
            }
            assert_contains_ink(&fitted, &body);
        }
    }
}

#[test]
fn nested_frames_labels_and_forced_breaks_recompute_outer_rows() {
    let Some(setting) = Setting::stix() else { return };
    let forced = "<mi>alpha</mi><mspace linebreak=\"newline\"/><mtext>beta gamma delta epsilon</mtext>";
    let labeled = format!("<mtable frame=\"dashed\" side=\"left\"><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd>{TEXT}</mtd><mtd>{forced}</mtd></mlabeledtr></mtable>");
    let body = format!("<mtable frame=\"solid\" rowlines=\"solid\"><mtr><mtd>{labeled}</mtd><mtd>{TEXT}</mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>");
    let (natural, tiny) = (setting.formula(&body), setting.formula_at(&body, 0.0));
    for width in [natural.width, (natural.width + tiny.width) / 2.0, tiny.widest_unbreakable] {
        let fitted = setting.formula_at(&body, width);
        assert!(fitted.width <= width + 0.001, "{} at {width}", fitted.width);
        assert_contains_ink(&fitted, &body);
    }
    assert!(tiny.height() > natural.height());
}

#[test]
fn genuinely_unbreakable_nested_table_keeps_its_width() {
    let Some(setting) = Setting::stix() else { return };
    let fixed = "<mspace width=\"120px\" height=\"20px\" mathbackground=\"red\"/>";
    let body = table(&table(fixed, "", "frame=\"solid\""), TEXT, "");
    let fitted = setting.formula_at(&body, 40.0);
    assert!(fitted.width > 120.0);
    assert!(fitted.widest_unbreakable > 120.0);
    let exact = setting.formula_at(&body, fitted.widest_unbreakable);
    assert!(exact.width <= fitted.widest_unbreakable + 0.001);
    assert_contains_ink(&fitted, &body);
    assert_contains_ink(&exact, &body);
}

/// The Swift test gives one table node to several parents. A tree of the core has no shared
/// nodes, so each use here is a copy, which is what the core gets from the binding.
#[test]
fn shared_table_children_retain_input_and_context_checks() {
    let Some(setting) = Setting::stix() else { return };
    let cell = Node::new("mtd").with_children(vec![Node::new("mi").with_text("x"), Node::new("mi").with_text("y")]);
    let shared = Node::new("mtable").with_children(vec![Node::new("mtr").with_children(vec![cell])]);
    let oversized = Node::new("math").with_children(vec![shared.clone(); 4_001]);
    assert!(matches!(setting.lay_out(&oversized, f64::INFINITY), Err(Error::LimitExceeded(Limit::Nodes))));
    let small = Node::new("mstyle").with_attribute("mathsize", "10px").with_children(vec![shared.clone()]);
    let large = Node::new("mstyle").with_attribute("mathsize", "30px").with_children(vec![shared]);
    // One table in two sizes of one formula is measured in each.
    let width = |children: Vec<Node>| setting.part_of(&Node::new("math").with_children(children)).width;
    near(width(vec![large.clone()]), 3.0 * width(vec![small.clone()]), 0.001, "three times the size");
    near(width(vec![small.clone(), large]), 4.0 * width(vec![small]), 0.001, "both sizes");
}

#[test]
fn nested_wrapping_retains_complete_pass_bound() {
    let Some(setting) = Setting::stix() else { return };
    let mut body = TEXT.to_string();
    for _ in 0..5 {
        body = table(&body, TEXT, "");
    }
    let fitted = setting.formula_at(&body, 120.0);
    assert!(fitted.width <= fitted.widest_unbreakable.max(120.0) + 0.001);
}
