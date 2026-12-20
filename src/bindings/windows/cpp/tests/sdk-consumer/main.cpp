#include <math_motif.hpp>

int main() {
  const auto formula = math_motif::Node::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>");
  math_motif::Style style;
  style.font_size = 28;
  const math_motif::Layout layout(formula, style);
  return layout.width() > 0 ? 0 : 1;
}
