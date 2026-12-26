//! The layout constants of an OpenType MATH table.

/// MATH constants in ems of the font size; the two script percentages and the radical degree
/// raise are percentages.
///
/// Field names follow the MathConstants table of the OpenType specification
/// (<https://learn.microsoft.com/typography/opentype/spec/math>). Fonts without a MATH table get
/// [`MathConstants::FALLBACK`], values close to Latin Modern Math's, so layout still works.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MathConstants {
    /// The size of a first-level script, as a percentage of the font size.
    pub script_percent_scale_down: f64,
    /// The size of a second-level script, as a percentage of the font size.
    pub script_script_percent_scale_down: f64,
    /// The least height at which a delimited expression counts as a sub-formula.
    pub delimited_sub_formula_min_height: f64,
    /// The least height of a large operator, such as a sum or an integral, in display style.
    pub display_operator_min_height: f64,
    /// The white space between lines of math.
    pub math_leading: f64,
    /// How far the math axis is above the baseline: where a minus sign and a fraction's bar sit.
    pub axis_height: f64,
    /// The greatest ink height of a base whose accent need not be raised.
    pub accent_base_height: f64,
    /// The greatest ink height of a base whose accent need not be flattened.
    pub flattened_accent_base_height: f64,
    /// How far a subscript's baseline is below its base's.
    pub subscript_shift_down: f64,
    /// The greatest height of a subscript's ink top; a taller subscript moves down.
    pub subscript_top_max: f64,
    /// The least drop of a subscript's baseline below the ink bottom of a base that is a box or an extended shape.
    pub subscript_baseline_drop_min: f64,
    /// How far a superscript's baseline is above its base's.
    pub superscript_shift_up: f64,
    /// How far a superscript's baseline is above its base's in cramped style.
    pub superscript_shift_up_cramped: f64,
    /// The least height of a superscript's ink bottom; a lower superscript moves up.
    pub superscript_bottom_min: f64,
    /// The greatest drop of a superscript's baseline below the ink top of a base that is a box or an extended shape.
    pub superscript_baseline_drop_max: f64,
    /// The least gap between the ink of a superscript and of the subscript under it.
    pub sub_superscript_gap_min: f64,
    /// How high a superscript's ink bottom may be pushed to widen the gap to its subscript, before the subscript moves down.
    pub superscript_bottom_max_with_subscript: f64,
    /// The white space after a subscript or a superscript.
    pub space_after_script: f64,
    /// The least gap between the ink bottom of an upper limit and the ink top of its operator.
    pub upper_limit_gap_min: f64,
    /// The least distance from the ink top of an operator up to the baseline of its upper limit.
    pub upper_limit_baseline_rise_min: f64,
    /// The least gap between the ink top of a lower limit and the ink bottom of its operator.
    pub lower_limit_gap_min: f64,
    /// The least distance from the ink bottom of an operator down to the baseline of its lower limit.
    pub lower_limit_baseline_drop_min: f64,
    /// How far the top element of a stack, a fraction without a bar, is above the baseline.
    pub stack_top_shift_up: f64,
    /// How far the top element of a stack is above the baseline in display style.
    pub stack_top_display_style_shift_up: f64,
    /// How far the bottom element of a stack is below the baseline.
    pub stack_bottom_shift_down: f64,
    /// How far the bottom element of a stack is below the baseline in display style.
    pub stack_bottom_display_style_shift_down: f64,
    /// The least gap between the ink of the two elements of a stack.
    pub stack_gap_min: f64,
    /// The least gap between the ink of the two elements of a stack in display style.
    pub stack_display_style_gap_min: f64,
    /// How far the element over a stretched operator is above the baseline.
    pub stretch_stack_top_shift_up: f64,
    /// How far the element under a stretched operator is below the baseline.
    pub stretch_stack_bottom_shift_down: f64,
    /// The least gap between the ink of a stretched operator and of the element over it.
    pub stretch_stack_gap_above_min: f64,
    /// The least gap between the ink of a stretched operator and of the element under it.
    pub stretch_stack_gap_below_min: f64,
    /// How far a numerator is above the baseline.
    pub fraction_numerator_shift_up: f64,
    /// How far a numerator is above the baseline in display style.
    pub fraction_numerator_display_style_shift_up: f64,
    /// How far a denominator is below the baseline.
    pub fraction_denominator_shift_down: f64,
    /// How far a denominator is below the baseline in display style.
    pub fraction_denominator_display_style_shift_down: f64,
    /// The least gap between the ink of a numerator and the fraction's bar.
    pub fraction_numerator_gap_min: f64,
    /// The least gap between the ink of a numerator and the fraction's bar in display style.
    pub fraction_num_display_style_gap_min: f64,
    /// The thickness of a fraction's bar.
    pub fraction_rule_thickness: f64,
    /// The least gap between the ink of a denominator and the fraction's bar.
    pub fraction_denominator_gap_min: f64,
    /// The least gap between the ink of a denominator and the fraction's bar in display style.
    pub fraction_denom_display_style_gap_min: f64,
    /// The horizontal distance between the two elements of a skewed fraction.
    pub skewed_fraction_horizontal_gap: f64,
    /// The vertical distance between the ink of the two elements of a skewed fraction.
    pub skewed_fraction_vertical_gap: f64,
    /// The gap between an overbar and the ink top of its base.
    pub overbar_vertical_gap: f64,
    /// The thickness of an overbar.
    pub overbar_rule_thickness: f64,
    /// The white space kept above an overbar.
    pub overbar_extra_ascender: f64,
    /// The gap between an underbar and the ink bottom of its base.
    pub underbar_vertical_gap: f64,
    /// The thickness of an underbar.
    pub underbar_rule_thickness: f64,
    /// The white space kept below an underbar.
    pub underbar_extra_descender: f64,
    /// The gap between the ink top of a radicand and the bar over it.
    pub radical_vertical_gap: f64,
    /// The gap between the ink top of a radicand and the bar over it in display style.
    pub radical_display_style_vertical_gap: f64,
    /// The thickness of the bar over a radicand.
    pub radical_rule_thickness: f64,
    /// The white space kept above a radical.
    pub radical_extra_ascender: f64,
    /// The space before the degree of a radical.
    pub radical_kern_before_degree: f64,
    /// The space after the degree of a radical, which is negative.
    pub radical_kern_after_degree: f64,
    /// How high the bottom of a radical's degree is, as a percentage of the height of the radical sign.
    pub radical_degree_bottom_raise_percent: f64,
}

impl MathConstants {
    /// The constants for a font without a usable MATH table.
    pub const FALLBACK: MathConstants = MathConstants {
        script_percent_scale_down: 70.0,
        script_script_percent_scale_down: 50.0,
        delimited_sub_formula_min_height: 1.3,
        display_operator_min_height: 1.3,
        math_leading: 0.154,
        axis_height: 0.25,
        accent_base_height: 0.45,
        flattened_accent_base_height: 0.664,
        subscript_shift_down: 0.247,
        subscript_top_max: 0.344,
        subscript_baseline_drop_min: 0.2,
        superscript_shift_up: 0.363,
        superscript_shift_up_cramped: 0.289,
        superscript_bottom_min: 0.108,
        superscript_baseline_drop_max: 0.25,
        sub_superscript_gap_min: 0.16,
        superscript_bottom_max_with_subscript: 0.344,
        space_after_script: 0.056,
        upper_limit_gap_min: 0.2,
        upper_limit_baseline_rise_min: 0.111,
        lower_limit_gap_min: 0.167,
        lower_limit_baseline_drop_min: 0.6,
        stack_top_shift_up: 0.444,
        stack_top_display_style_shift_up: 0.677,
        stack_bottom_shift_down: 0.345,
        stack_bottom_display_style_shift_down: 0.686,
        stack_gap_min: 0.12,
        stack_display_style_gap_min: 0.28,
        stretch_stack_top_shift_up: 0.111,
        stretch_stack_bottom_shift_down: 0.6,
        stretch_stack_gap_above_min: 0.2,
        stretch_stack_gap_below_min: 0.167,
        fraction_numerator_shift_up: 0.394,
        fraction_numerator_display_style_shift_up: 0.677,
        fraction_denominator_shift_down: 0.345,
        fraction_denominator_display_style_shift_down: 0.686,
        fraction_numerator_gap_min: 0.04,
        fraction_num_display_style_gap_min: 0.12,
        fraction_rule_thickness: 0.04,
        fraction_denominator_gap_min: 0.04,
        fraction_denom_display_style_gap_min: 0.12,
        skewed_fraction_horizontal_gap: 0.35,
        skewed_fraction_vertical_gap: 0.096,
        overbar_vertical_gap: 0.12,
        overbar_rule_thickness: 0.04,
        overbar_extra_ascender: 0.04,
        underbar_vertical_gap: 0.12,
        underbar_rule_thickness: 0.04,
        underbar_extra_descender: 0.04,
        radical_vertical_gap: 0.05,
        radical_display_style_vertical_gap: 0.148,
        radical_rule_thickness: 0.04,
        radical_extra_ascender: 0.04,
        radical_kern_before_degree: 0.278,
        radical_kern_after_degree: -0.556,
        radical_degree_bottom_raise_percent: 60.0,
    };
}

impl Default for MathConstants {
    fn default() -> Self {
        Self::FALLBACK
    }
}
