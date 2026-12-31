// Tests of the C++ package, which is its own test runner: it runs every test, prints each failure with
// its file and line, and returns nonzero if any failed. Sizes are those the core gives for the same
// formula and font on a Mac, through its C interface (src/capi/examples/describe.c prints them).
#include "math_motif.hpp"

#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <limits>
#include <random>
#include <set>
#include <sstream>
#include <thread>

#if defined(_WIN32)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d2d1.h>
#include <objbase.h>
#include <wincodec.h>
#endif

using namespace math_motif;

std::string read_after_windows_header();
std::string read_before_windows_header();

// MARK: Runner

namespace {

struct Test {
  const char *name;
  void (*run)();
};

std::vector<Test> &tests() {
  static std::vector<Test> all;
  return all;
}

int failures_in_test = 0;
long checks = 0;

struct Registrar {
  Registrar(const char *name, void (*run)()) { tests().push_back({name, run}); }
};

void report(const char *file, int line, const std::string &message) {
  failures_in_test++;
  std::cerr << file << ":" << line << ": " << message << std::endl;
}

template <class T>
std::string describe(const T &value) {
  std::ostringstream stream;
  stream << value;
  return stream.str();
}

template <class A, class B>
void check_equal(const char *file, int line, const A &a, const B &b, const char *expression) {
  checks++;
  if (!(a == b)) report(file, line, std::string(expression) + ": " + describe(a) + " is not " + describe(b));
}

void check_near(const char *file, int line, double a, double b, double tolerance, const char *expression) {
  checks++;
  if (!(std::fabs(a - b) <= tolerance)) report(file, line, std::string(expression) + ": " + describe(a) + " is not " + describe(b));
}

/// The exception that `work` throws, if it is an `E`; else a failure.
template <class E, class F>
std::optional<E> refused(F work, const char *file, int line, const char *expression) {
  checks++;
  try {
    work();
  } catch (const E &failure) {
    return failure;
  } catch (const std::exception &other) {
    report(file, line, std::string(expression) + " threw something else: " + other.what());
    return std::nullopt;
  }
  report(file, line, std::string(expression) + " did not throw");
  return std::nullopt;
}

}  // namespace

#define CHECK(condition)                                                          \
  do {                                                                            \
    checks++;                                                                     \
    if (!(condition)) report(__FILE__, __LINE__, "check failed: " #condition);    \
  } while (0)
#define CHECK_EQ(a, b) check_equal(__FILE__, __LINE__, (a), (b), #a " == " #b)
#define CHECK_NEAR(a, b, tolerance) check_near(__FILE__, __LINE__, (a), (b), (tolerance), #a " ~ " #b)
#define REFUSED(Type, expression) refused<Type>([&] { (void)(expression); }, __FILE__, __LINE__, #expression)
#define TEST(name)                          \
  static void name();                       \
  static Registrar registrar_##name(#name, name); \
  static void name()

namespace {

// MARK: Support

const std::string root = MATH_MOTIF_ROOT;
const std::string fonts_directory = root + "/tests/fixtures/fonts/";
const std::string ahem = fonts_directory + "Ahem.ttf";

Node math(const std::string &markup) { return Node::parse(markup); }

/// A style at 20 units in Ahem, as the reference values of these tests were measured: every glyph is a
/// square an em wide, from 0.2 em below the baseline to 0.8 em above. It has ASCII and no MATH table, so
/// a formula of ASCII in it is laid out the same on every system.
Style style(bool is_display = false, ImageProvider images = nullptr) {
  Style result(20);
  result.font_file = ahem;
  result.is_display = is_display;
  result.image_provider = std::move(images);
  return result;
}

Node token(const std::string &name, const std::string &text) { return Node(name, {}, {}, text); }

// MARK: Interface

TEST(the_library_has_the_interface_of_the_header) {
  CHECK_EQ(mml_abi_version(), std::uint32_t{MML_ABI_VERSION});
  detail::check_library();
}

TEST(a_library_with_another_interface_is_refused_by_both_numbers) {
  const std::uint32_t other = MML_ABI_VERSION + 41;
  const auto refusal = refused<LayoutError>([&] { detail::check_interface(other); }, __FILE__, __LINE__, "check_interface(other)");
  if (!refusal) return;
  const std::string message = refusal->what();
  CHECK(message.find("has version " + std::to_string(other) + " of") != std::string::npos);
  CHECK(message.find("for version " + std::to_string(MML_ABI_VERSION) + ";") != std::string::npos);
}

// MARK: Parser

TEST(latex_matches_mathml) {
  const Node latex = Node::parse_latex(R"(\frac{a}{b^2})");
  const Node mathml = math("<math><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>");
  CHECK(latex == mathml);
  REFUSED(InvalidMarkup, Node::parse_latex(R"(\frac{a})"));
}

/// A host's tree may be deeper than the stack: destroying it, copying it and comparing it are loops.
TEST(trees_of_any_depth_compare_copy_and_go) {
  const auto chain = [] {
    Node node = token("mi", "x");
    for (int level = 0; level < 200000; level++) {
      Node parent("mrow");
      parent.children.push_back(std::move(node));
      node = std::move(parent);
    }
    return node;
  };
  Node first = chain();
  CHECK(first == chain());
  const Node copy = first;
  CHECK(copy == first);
  Node wrapped("mrow");
  wrapped.children.push_back(chain());
  CHECK(first != wrapped);
  Node changed = chain();
  Node *deepest = &changed;
  while (!deepest->children.empty()) deepest = &deepest->children[0];
  deepest->text = "y";
  CHECK(first != changed);
}

// MARK: Layout

TEST(a_fraction_has_the_cores_size) {
  const Layout layout(math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"), style());
  CHECK_NEAR(layout.width(), 66.09, 0.01);
  CHECK_NEAR(layout.ascent(), 20.20, 0.01);
  CHECK_NEAR(layout.descent(), 10.20, 0.01);
  CHECK_EQ(layout.rows().size(), 1u);
  const Layout::Row &row = layout.rows()[0];
  CHECK_EQ(row.origin_x, 0.0f);
  CHECK_EQ(row.origin_y, 0.0f);
  CHECK_EQ(row.width, layout.width());
  CHECK_EQ(row.ascent, layout.ascent());
  CHECK_EQ(row.descent, layout.descent());
  CHECK(layout.axis_height() > 0);
}

TEST(a_radical_has_the_cores_size) {
  const Layout layout(math("<math><msqrt><mn>2</mn></msqrt><mo>=</mo><mtext>ab</mtext></math>"), style());
  CHECK_NEAR(layout.width(), 105.06, 0.01);
  CHECK_NEAR(layout.ascent(), 18.60, 0.01);
  CHECK_NEAR(layout.descent(), 4.00, 0.01);
}

const char *const sum = "<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>";

TEST(a_formula_breaks_into_rows_that_go_downward) {
  const Layout layout(math(sum), style(), 100);
  CHECK_NEAR(layout.width(), 93.33, 0.01);
  CHECK_NEAR(layout.ascent(), 16.00, 0.01);
  CHECK_NEAR(layout.descent(), 27.08, 0.01);
  CHECK_EQ(layout.rows().size(), 2u);
  CHECK_EQ(layout.rows()[0].origin_y, 0.0f);
  CHECK_NEAR(layout.rows()[1].origin_y, 23.08, 0.01);
  CHECK_NEAR(layout.rows()[0].width, 68.89, 0.01);
  CHECK_NEAR(layout.widest_unbreakable_width(), 20, 25);
  CHECK_EQ(Layout(math(sum), style()).rows().size(), 1u);
}

TEST(the_first_row_has_its_own_width) {
  const Layout layout(math(sum), style(), 100, 30.0f);
  CHECK(layout.rows().size() >= 2);
  CHECK(layout.rows()[0].width <= 30);
  CHECK(layout.rows()[1].width > 30);
}

TEST(a_row_has_the_boxes_of_its_marked_elements) {
  const Layout layout(math("<math><mn id=\"a\">1</mn><mo href=\"#plus\" linebreak=\"newline\" linebreakstyle=\"duplicate\">+</mo>"
                           "<mrow id=\"row\"><mn>2</mn><mo>+</mo><mfrac id=\"half\" href=\"half\"><mn>3</mn><mn>4</mn></mfrac></mrow>"
                           "<mphantom><mn id=\"hidden\">5</mn></mphantom></math>"),
                      style());
  using Text = std::optional<std::string>;
  // The id, the link and the box of the element at `index` of `row`, from its left and top edges.
  const auto check = [&](std::size_t row, std::size_t index, Text id, Text href, double x, double y, double width, double height) {
    const Layout::Element &element = layout.rows()[row].elements[index];
    CHECK(element.id == id);
    CHECK(element.href == href);
    CHECK_NEAR(element.frame.x, x, 0.01);
    CHECK_NEAR(element.frame.y, y, 0.01);
    CHECK_NEAR(element.frame.width, width, 0.01);
    CHECK_NEAR(element.frame.height, height, 0.01);
  };
  CHECK_EQ(layout.rows().size(), 2u);
  // The operator that breaks the line ends the first row and starts the second.
  CHECK_EQ(layout.rows()[0].elements.size(), 2u);
  check(0, 0, "a", std::nullopt, 0, -16, 20, 20);
  check(0, 1, std::nullopt, "#plus", 24.44, -16, 20, 20);
  // What is not drawn, as in an `mphantom`, has no box.
  CHECK_EQ(layout.rows()[1].elements.size(), 3u);
  check(1, 0, std::nullopt, "#plus", 0, -16, 20, 20);
  check(1, 1, "row", std::nullopt, 24.44, -20.20, 66.09, 30.40);
  check(1, 2, "half", "half", 73.33, -20.20, 17.20, 30.40);
  CHECK(Layout(math(sum), style()).rows()[0].elements.empty());
}

// The core is not handed the `annotation`, and the second `mi` keeps its place all the same.
const std::string linked =
    "<math><semantics><mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac><annotation>t</annotation></semantics>"
    "<mi>\xC3\xA9\xF0\x9D\x94\xB8x</mi><mphantom><mi>y</mi></mphantom></math>";

Style linking(Links links) {
  Style result = style();
  result.links = links;
  return result;
}

/// What each link's element or text is in the markup.
std::set<std::string> drawn_for(const Source &source, const std::string &markup, Links links) {
  std::set<std::string> found;
  const Layout layout(source.node(), linking(links));
  for (const Layout::Link &link : layout.rows()[0].links) {
    const auto range = link.text ? source.text_range(link.element, *link.text) : source.element_range(link.element);
    found.insert(std::to_string(link.element) + ":" + (range ? markup.substr(range->start, range->end - range->start) : "none"));
  }
  return found;
}

TEST(a_glyph_leads_to_its_characters_in_the_markup) {
  const Source source = Source::parse(linked);
  const std::string fraction = "2:<mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac>";
  CHECK((drawn_for(source, linked, Links::characters) ==
         std::set<std::string>{"3:&#xE9;", "3:&amp;", "4:2", fraction, "6:\xC3\xA9", "6:\xF0\x9D\x94\xB8", "6:x"}));
  CHECK((drawn_for(source, linked, Links::elements) ==
         std::set<std::string>{"3:<mi>&#xE9;&amp;</mi>", "4:<mn>2</mn>", fraction, "6:<mi>\xC3\xA9\xF0\x9D\x94\xB8x</mi>"}));
  CHECK(drawn_for(source, linked, Links::off).empty());
  CHECK(source.node() == math(linked));
}

TEST(latex_leads_to_its_commands) {
  const std::string latex = "\\frac{\xC3\xA9}{\\alpha}+\\sqrt{x}";
  std::optional<Source> source = Source::parse_latex(latex);
  const Source copy = *source;
  source.reset();
  std::set<std::string> found;
  for (const std::string &link : drawn_for(copy, latex, Links::characters)) found.insert(link.substr(link.find(':') + 1));
  CHECK((found == std::set<std::string>{"\xC3\xA9", "\\alpha", "\\frac{\xC3\xA9}{\\alpha}", "+", "x", "\\sqrt{x}"}));
  CHECK(copy.node() == Node::parse_latex(latex));
}

TEST(every_element_has_its_box_with_links) {
  const Layout layout(math(linked), linking(Links::elements));
  const Layout::Row &row = layout.rows()[0];
  // The annotation is not drawn, and nor is what the phantom holds.
  std::vector<std::size_t> indices;
  for (const Layout::Element &element : row.elements) indices.push_back(element.index.value());
  CHECK((indices == std::vector<std::size_t>{0, 1, 2, 3, 4, 6, 7}));
  for (const Layout::Link &link : row.links) {
    CHECK(std::any_of(row.elements.begin(), row.elements.end(), [&](const Layout::Element &element) {
      const Rect &box = element.frame, &part = link.frame;
      return element.index == link.element && box.x <= part.x + 0.01f && box.y <= part.y + 0.01f &&
             box.x + box.width >= part.x + part.width - 0.01f && box.y + box.height >= part.y + part.height - 0.01f;
    }));
  }
  CHECK(Layout(math(linked), style()).rows()[0].elements.empty());
  const Layout marked(math("<math><mi id=\"a\">x</mi></math>"), style());
  CHECK(!marked.rows()[0].elements[0].index);
}

// The cases that every package's tests share.
TEST(insertion_lines) {
  Style selected = linking(Links::characters);
  selected.font_file = fonts_directory + "Ahem.ttf";
  const Layout layout(math("<math><mn>123</mn></math>"), selected);
  const auto stops = layout.carets();
  CHECK_EQ(stops.size(), 4u);
  CHECK_EQ(stops.at(1).offset, 1u);
  CHECK(layout.nearest_caret(17, 90, true, 7, 90) == 1u);
  CHECK_EQ(layout.selection_rects(3, 0).at(0).width, 60.0f);
}

TEST(shared_elements_at_a_point) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-elements-at-point.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  const auto split = [](const std::string &text, char separator) {
    std::vector<std::string> parts;
    std::stringstream stream(text);
    for (std::string part; std::getline(stream, part, separator);) parts.push_back(part);
    return parts;
  };
  // What the file calls an element: its `id`, or its index.
  const auto name = [](const Layout::Element &element) {
    return element.id ? *element.id : "#" + (element.index ? std::to_string(*element.index) : std::string());
  };
  // Where the formula is drawn: no result depends on it.
  const float origin_x = 7, origin_y = 90;
  std::size_t count = 0;
  for (std::string line; std::getline(file, line); count++) {
    const std::vector<std::string> fields = split(line, '\t');
    CHECK_EQ(fields.size(), 7u);
    if (fields.size() != 7u) continue;
    Style selected = linking(fields[1] == "off" ? Links::off : Links::elements);
    selected.font_file = fonts_directory + "Ahem.ttf";
    // A copy shares what is looked up among.
    std::optional<Layout> original(std::in_place, math(fields[2]), selected);
    const Layout layout = *original;
    original.reset();
    const std::vector<std::string> place = split(fields[4], ',');
    float x = origin_x + std::stof(place[0]), y = origin_y + std::stof(place[1]);
    if (fields[3] != "-") {
      const std::vector<std::string> anchor = split(fields[3], ':');
      const Layout::Row &row = layout.rows().at(std::stoul(anchor[0]));
      const auto element = std::find_if(row.elements.begin(), row.elements.end(), [&](const Layout::Element &each) { return name(each) == anchor[1]; });
      CHECK(element != row.elements.end());
      if (element == row.elements.end()) continue;
      x = origin_x + row.origin_x + element->frame.x + std::stof(place[0]) * element->frame.width;
      y = origin_y + row.origin_y + element->frame.y + std::stof(place[1]) * element->frame.height;
    }
    const std::vector<Layout::FoundElement> found = layout.elements_at(x, y, std::stof(fields[5]), origin_x, origin_y);
    const std::vector<std::string> expected = fields[6] == "-" ? std::vector<std::string>() : split(fields[6], ' ');
    std::string names = fields[0], references = fields[0];
    for (const Layout::FoundElement &element : found) names += " " + std::to_string(element.row) + ":" + name(element.element);
    for (const std::string &reference : expected) references += " " + reference.substr(0, reference.rfind(':'));
    CHECK_EQ(names, references);
    for (std::size_t index = 0; index < std::min(found.size(), expected.size()); index++) {
      CHECK_NEAR(found[index].distance, std::stof(expected[index].substr(expected[index].rfind(':') + 1)), 0.01);
    }
  }
  CHECK_EQ(count, 42u);
}

TEST(a_fault_has_its_place) {
  const SourceError unknown = REFUSED(SourceError, Source::parse_latex("\xC3\xA9\xF0\x9D\x94\xB8\\nothing")).value();
  CHECK(unknown.offset() == std::optional<std::size_t>(6));
  CHECK_EQ(REFUSED(Unsupported, unknown.rethrow()).value().element(), "\\nothing");
  const SourceError undecoded = REFUSED(SourceError, Source::parse("<?xml version='1.0' encoding='none-such'?><math/>")).value();
  CHECK(!undecoded.offset());
  CHECK_EQ(REFUSED(InvalidMarkup, undecoded.rethrow()).value().reason(), "encoding");
  // Also an error of the layout, for a program that asks for no more.
  REFUSED(LayoutError, Source::parse("<math>"));
}

TEST(what_is_no_element_has_no_range) {
  const Source source = Source::parse(linked);
  CHECK(!source.element_range(9));
  CHECK(!source.text_range(0, TextRange{0, 1}));
  CHECK((source.element_range(0) == TextRange{0, linked.size()}));
}

TEST(a_tree_with_too_much_that_is_not_drawn_is_past_a_bound) {
  Node wide("p");
  for (int level = 0; level < 17; level++) {
    Node parent("p");
    parent.children.push_back(wide);
    parent.children.push_back(std::move(wide));
    wide = std::move(parent);
  }
  Node annotation("annotation-xml");
  annotation.children.push_back(std::move(wide));
  Node semantics("semantics");
  semantics.children.push_back(token("mi", "x"));
  semantics.children.push_back(std::move(annotation));
  CHECK_EQ(Layout(semantics, style()).rows().size(), 1u);
  CHECK(REFUSED(LimitExceeded, Layout(semantics, linking(Links::elements))).value().limit() == Limit::nodes);
}

TEST(display_style_is_the_styles) {
  const Node fraction = math("<math><mfrac><mn>2</mn><mn>3</mn></mfrac></math>");
  const Layout inline_layout(fraction, style());
  const Layout display(fraction, style(true));
  CHECK(display.ascent() + display.descent() > inline_layout.ascent() + inline_layout.descent());
  const Layout block(math(R"(<math display="block"><mfrac><mn>2</mn><mn>3</mn></mfrac></math>)"), style());
  CHECK_EQ(display.ascent(), block.ascent());
}

TEST(what_is_not_laid_out_is_refused_by_name) {
  if (auto failure = REFUSED(Unsupported, Layout(math("<math><foo/></math>"), style()))) CHECK_EQ(failure->element(), "foo");
  REFUSED(InvalidMarkup, Layout(math("<math><mfrac><mn>1</mn></mfrac></math>"), style()));
}

TEST(a_style_with_a_font_that_is_not_there_is_refused) {
  Style missing = style();
  missing.font_file = ahem + ".missing";
  REFUSED(FontUnavailable, Layout(math("<math><mn>1</mn></math>"), missing));
  // A file that is no font, and a face that the file does not have.
  missing.font_file = root + "/tests/fixtures/formulas/shared-errors.tsv";
  REFUSED(FontUnavailable, Layout(math("<math><mn>1</mn></math>"), missing));
  missing.font_file = ahem;
  missing.font_face_index = 7;
  REFUSED(FontUnavailable, Layout(math("<math><mn>1</mn></math>"), missing));
}

TEST(a_tree_of_a_hosts_is_bounded) {
  Node deep = token("mn", "1");
  for (int level = 0; level < 5000; level++) {
    Node parent("mrow");
    parent.children.push_back(std::move(deep));
    deep = std::move(parent);
  }
  CHECK(REFUSED(LimitExceeded, Layout(deep, style())).value().limit() == Limit::depth);
  // Deeper than anything the stack has room for.
  for (int level = 0; level < 195000; level++) {
    Node parent("mrow");
    parent.children.push_back(std::move(deep));
    deep = std::move(parent);
  }
  REFUSED(LimitExceeded, Layout(deep, style()));
  // Past the bounds on how many elements, each copied from the one below.
  Node wide = token("mn", "1");
  for (int level = 0; level < 17; level++) {
    Node parent("mrow");
    parent.children.push_back(wide);
    parent.children.push_back(std::move(wide));
    wide = std::move(parent);
  }
  CHECK(REFUSED(LimitExceeded, Layout(wide, style())).value().limit() == Limit::nodes);
}

TEST(a_tree_of_a_hosts_is_laid_out_as_a_parsed_one) {
  Node fraction("mfrac", {{"linethickness", "2"}});
  fraction.children.push_back(token("mn", "2"));
  fraction.children.push_back(token("mn", "3"));
  Node built("math");
  built.children.push_back(token("mn", "1"));
  built.children.push_back(token("mo", "+"));
  built.children.push_back(std::move(fraction));
  const Node parsed = math(R"(<math><mn>1</mn><mo>+</mo><mfrac linethickness="2"><mn>2</mn><mn>3</mn></mfrac></math>)");
  CHECK(parsed == built);
  CHECK_EQ(Layout(parsed, style()).descent(), Layout(built, style()).descent());
  CHECK(Layout(built, style()).descent() > 10.25f);
}

/// A layout shares what it has, so a copy is the same formula.
TEST(a_layout_is_cheap_to_copy) {
  const Layout layout(math(sum), style(), 100);
  const Layout copy = layout;
  CHECK_EQ(copy.width(), layout.width());
  CHECK_EQ(copy.rows().size(), layout.rows().size());
}

TEST(layouts_are_made_on_many_threads_at_once) {
  const Node formula = math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mi>x</mi></mfrac></math>");
  const float expected = Layout(formula, style()).width();
  std::atomic<int> same{0};
  std::vector<std::thread> threads;
  for (int index = 0; index < 8; index++) {
    threads.emplace_back([&] {
      for (int count = 0; count < 25; count++) {
        try {
          if (Layout(formula, style()).width() == expected) same++;
        } catch (...) {
        }
      }
    });
  }
  for (std::thread &thread : threads) thread.join();
  CHECK_EQ(same.load(), 200);
}

TEST(nodes_and_images_own_independent_values) {
  std::map<std::string, std::string> attributes{{"mathcolor", "red"}};
  std::vector<Node> children{token("mi", "x")};
  Node original("math", attributes, children, "", 1);
  Node copy = original;
  attributes.clear();
  children.clear();
  copy.attributes.clear();
  copy.children.clear();
  copy.token_text_offset.reset();
  CHECK_EQ(original.attributes.at("mathcolor"), "red");
  CHECK_EQ(original.children.front().text, "x");
  CHECK(original.token_text_offset == 1);
  CHECK(!copy.token_text_offset);

  auto pixels = std::make_shared<std::vector<std::uint8_t>>(16, std::uint8_t{255});
  const Image image(pixels, 4, 4, 4, true);
  const Image shared = image;
  (*pixels)[0] = 0;
  CHECK_EQ(static_cast<int>((*image.pixels())[0]), 255);
  CHECK_EQ(static_cast<int>((*shared.pixels())[0]), 255);
}

TEST(a_fonts_variations_are_the_layouts) {
  const Node formula = math("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>");
  Style light(20);
  light.font_file = fonts_directory + "MathMLVariationTest.ttf";
  light.font_variations[0x77676874] = 400;
  Style bold = light;
  bold.font_variations[0x77676874] = 900;
  // The font's AxisHeight is 200 units of its 1000, and 400 more at its greatest weight.
  CHECK_NEAR(Layout(formula, light).axis_height(), 4.0, 0.01);
  CHECK_NEAR(Layout(formula, bold).axis_height(), 12.0, 0.01);
}

TEST(a_font_file_is_read_again_after_the_cache_is_emptied) {
  const auto file = std::filesystem::temp_directory_path() / ("math-motif-cpp-" + std::to_string(std::random_device{}()) + ".ttf");
  const auto put = [&](const char *name) {
    std::filesystem::copy_file(fonts_directory + name, file, std::filesystem::copy_options::overwrite_existing);
  };
  const Node formula = math("<math><mn>1</mn></math>");
  Style own = style();
  own.font_file = file.u8string();
  // A setting that is no number is as none, and does not have the font read each time.
  own.font_variations[0x77676874] = std::numeric_limits<float>::quiet_NaN();
  put("Ahem.ttf");
  {
    const Layout before(formula, own);
    CHECK_NEAR(before.width(), 20, 0.01);
    // The layout does not keep the file open.
    CHECK(std::filesystem::remove(file));
    CHECK_NEAR(Layout(formula, own).width(), 20, 0.01);
    Layout::empty_font_cache();
    REFUSED(FontUnavailable, Layout(formula, own));
    put("MathMLVariationTest.ttf");
    CHECK(std::fabs(Layout(formula, own).width() - 20) > 1);
    CHECK_NEAR(before.width(), 20, 0.01);
#if defined(_WIN32)
    const std::vector<std::uint8_t> pixels = before.render(60, 60, 10, 30, 1, Color{1, 1, 1, 1});
    CHECK_EQ(static_cast<int>(pixels[4 * (24 * 60 + 20)]), 0);
#endif
  }
  Layout::empty_font_cache();
  CHECK(std::filesystem::remove(file));
}

TEST(the_font_cache_is_emptied_while_others_lay_out) {
  const Node formula = math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mi>x</mi></mfrac></math>");
  const float expected = Layout(formula, style()).width();
  std::atomic<int> same{0};
  std::vector<std::thread> threads;
  for (int index = 0; index < 4; index++) {
    threads.emplace_back([&] {
      for (int count = 0; count < 50; count++) {
        try {
          if (Layout(formula, style()).width() == expected) same++;
        } catch (...) {
        }
      }
    });
  }
  for (int count = 0; count < 200; count++) Layout::empty_font_cache();
  for (std::thread &thread : threads) thread.join();
  CHECK_EQ(same.load(), 200);
}

TEST(a_glyph_of_a_font_that_is_not_installed_is_its_text) {
  const Layout layout(math(R"(<math><mi><mglyph fontfamily="No Such Font" index="3" alt="ab"/></mi></math>)"), style());
  CHECK_NEAR(layout.width(), 40, 0.01);
}

#ifdef _WIN32
TEST(a_font_is_found_by_its_name_in_upper_or_lower_case) {
  const auto width = [](const std::string &name) {
    return Layout(math("<math><mtext fontfamily=\"" + name + "\">WWii</mtext></math>"), style()).width();
  };
  const auto installed = width("Courier New");
  CHECK(std::abs(installed - width("No Such Font")) > 1);
  for (const char *name : {"courier new", "COURIER NEW", "couriernewpsmt"}) CHECK_NEAR(width(name), installed, 0.01);
}
#else
// Only DirectWrite finds an installed font. Without it a style that names no file is as one whose font is not there.
TEST(without_windows_a_style_needs_a_font_file) {
  const Node formula = math("<math><mn>1</mn></math>");
  Style named(20);
  REFUSED(FontUnavailable, Layout(formula, named));
  named.font_name = "CambriaMath";
  REFUSED(FontUnavailable, Layout(formula, named));
}
#endif

// MARK: Images

std::shared_ptr<const std::vector<std::uint8_t>> solid(std::size_t count, std::uint8_t value) {
  return std::make_shared<const std::vector<std::uint8_t>>(count, value);
}

/// Blue, opaque: blue, green, red and alpha.
std::shared_ptr<const std::vector<std::uint8_t>> blue(std::uint32_t width, std::uint32_t height) {
  std::vector<std::uint8_t> pixels;
  for (std::uint32_t index = 0; index < width * height; index++) pixels.insert(pixels.end(), {255, 0, 0, 255});
  return std::make_shared<const std::vector<std::uint8_t>>(std::move(pixels));
}

TEST(an_image_is_asked_for_once_and_has_the_size_it_is_given) {
  std::vector<std::string> asked;
  const ImageProvider provider = [&asked](const std::string &source) -> std::optional<Image> {
    asked.push_back(source);
    if (source == "blue") return Image(blue(40, 20), 40, 20, 160, false, 4.0f);
    return std::nullopt;
  };
  const std::string markup =
      R"(<math><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="none" alt="1"/></mi></math>)";
  const Layout layout(math(markup), style(false, provider));
  CHECK((asked == std::vector<std::string>{"blue", "none"}));
  // The first two are 10 wide, and the one that is missing is its `alt` text.
  CHECK_NEAR(layout.width(), 40, 0.01);
  // Without a provider all three are squares of `alt` text.
  CHECK_NEAR(Layout(math(markup), style()).width(), 60, 0.01);
}

TEST(an_image_has_the_size_it_is_given_by_its_rules) {
  const auto pixels = blue(40, 20);
  CHECK_EQ(Image(pixels, 40, 20, 160, false).logical_size().width, 40.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, 2.0f).logical_size().width, 20.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, 2.0f).logical_size().height, 10.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, 0.0f).logical_size().width, 40.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, std::nanf("")).logical_size().height, 20.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, Size{12, 18}).logical_size().width, 12.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, Size{12, 18}).logical_size().height, 18.0f);
  CHECK_EQ(Image(pixels, 40, 20, 160, false, Size{0, 18}).logical_size().width, 40.0f);
  const Image measured(pixels, 40, 20, 160, false, 2.0f, ImageStretch::horizontal, 3.0f, 30.0f);
  CHECK(measured.italic_correction() == std::optional<float>(3.0f));
  CHECK(!measured.top_accent_attachment());
  CHECK(measured.stretch() == std::optional<ImageStretch>(ImageStretch::horizontal));
  CHECK(!Image(pixels, 40, 20, 160, false, 1.0f, std::nullopt, -1.0f, std::nanf("")).italic_correction());
}

TEST(pixels_that_are_too_few_are_refused) {
  REFUSED(std::invalid_argument, Image(blue(4, 4), 4, 4, 15, false));
  REFUSED(std::invalid_argument, Image(blue(4, 4), 5, 4, 20, false));
  REFUSED(std::invalid_argument, Image(nullptr, 4, 4, 16, false));
  REFUSED(std::invalid_argument, Image(blue(4, 4), 0, 4, 16, false));
  CHECK_EQ(Image(solid(400, 255), 20, 20, 20, true).logical_size().height, 20.0f);
}

TEST(an_image_stretches_by_its_direction_and_an_italic_correction_adds_to_its_advance) {
  const ImageProvider plain = [](const std::string &) -> std::optional<Image> { return Image(blue(20, 20), 20, 20, 80, false); };
  const ImageProvider corrected = [](const std::string &) -> std::optional<Image> {
    return Image(blue(20, 20), 20, 20, 80, false, 1.0f, std::nullopt, 5.0f);
  };
  const std::string markup = R"(<math><mi><mglyph src="s" alt="a"/></mi></math>)";
  const float without = Layout(math(markup), style(false, plain)).width();
  const float with = Layout(math(markup), style(false, corrected)).width();
  CHECK_NEAR(without, 20, 0.01);
  CHECK(with >= without);
}

// MARK: Speech

TEST(a_formula_is_read_in_english) {
  CHECK_EQ(read(math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>")).text, "x squared plus 1");
  CHECK_EQ(read(math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>")).text, "1 plus 2 over 3");
}

TEST(a_locale_selects_its_vocabulary) {
  const Node formula = math("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn><mo>)</mo></math>");
  const Reading french = read(formula, "fr-FR");
  CHECK_EQ(french.text, "parenthèse ouvrante x au carré plus 1 parenthèse fermante");
  CHECK_EQ(french.language, "fr");
  CHECK_EQ(read(formula, "de").language, "de");
  const Reading british = read(formula, "en-GB");
  CHECK_EQ(british.text, "open round bracket x squared plus 1 close round bracket");
  CHECK_EQ(british.language, "en-GB");
  const Reading other = read(formula, "ja-JP");
  CHECK_EQ(other.text, "open paren x squared plus 1 close paren");
  CHECK_EQ(other.language, "en");
  CHECK_EQ(read(formula, "").language, "en");
}

TEST(a_blank_has_its_place_and_the_words_of_the_host) {
  const auto blank = [](const std::string &id) { return "<mpadded id='" + id + "' width='2em' height='1em' depth='0.25em'><mi/></mpadded>"; };
  const Node formula = math("<math><mn>3</mn><mo>+</mo>" + blank("a") + "<mo>=</mo>" + blank("b") + "</math>");
  CHECK_EQ(read(formula).text, "3 plus blank equals blank");
  const Reading reading = read(formula, "en", VocabularyCatalog::standard(), {{"a", "première réponse"}, {"b", ""}, {"c", "none"}});
  CHECK_EQ(reading.text, "3 plus première réponse equals blank");
  const Layout layout(formula, style());
  const auto &elements = layout.rows()[0].elements;
  CHECK_EQ(elements.size(), 2u);
  CHECK(elements[0].id == "a" && elements[1].id == "b");
  for (const Layout::Element &element : elements) {
    CHECK_NEAR(element.frame.y, -20, 0.01);
    CHECK_NEAR(element.frame.width, 40, 0.01);
    CHECK_NEAR(element.frame.height, 25, 0.01);
  }
}

TEST(the_built_in_languages_are_listed) {
  const std::vector<std::string> locales = supported_locales();
  CHECK_EQ(locales.size(), 6u);
  CHECK_EQ(std::set<std::string>(locales.begin(), locales.end()).size(), 6u);
  for (const char *tag : {"en", "fr", "de", "es", "it", "en-GB"}) CHECK(std::find(locales.begin(), locales.end(), tag) != locales.end());
}

// A small JSON reader for the fixture: objects, arrays, strings and the rest as text.
struct Json {
  enum class Kind { other, string, array, object } kind = Kind::other;
  std::string string;
  std::vector<Json> array;
  std::vector<std::pair<std::string, Json>> object;

  const Json *member(const std::string &key) const {
    for (const auto &entry : object) {
      if (entry.first == key) return &entry.second;
    }
    return nullptr;
  }
};

class JsonReader {
 public:
  explicit JsonReader(const std::string &text) : text_(text) {}

  Json value() {
    space();
    Json result;
    const char first = peek();
    if (first == '{') {
      result.kind = Json::Kind::object;
      place_++;
      space();
      if (peek() == '}') {
        place_++;
        return result;
      }
      while (true) {
        space();
        std::string key = string();
        space();
        expect(':');
        result.object.emplace_back(std::move(key), value());
        space();
        if (peek() == ',') {
          place_++;
          continue;
        }
        expect('}');
        return result;
      }
    }
    if (first == '[') {
      result.kind = Json::Kind::array;
      place_++;
      space();
      if (peek() == ']') {
        place_++;
        return result;
      }
      while (true) {
        result.array.push_back(value());
        space();
        if (peek() == ',') {
          place_++;
          continue;
        }
        expect(']');
        return result;
      }
    }
    if (first == '"') {
      result.kind = Json::Kind::string;
      result.string = string();
      return result;
    }
    // A number, true, false or null.
    const std::size_t start = place_;
    while (place_ < text_.size() && std::string(",]} \t\r\n").find(text_[place_]) == std::string::npos) place_++;
    result.string = text_.substr(start, place_ - start);
    return result;
  }

 private:
  char peek() const { return place_ < text_.size() ? text_[place_] : '\0'; }

  void space() {
    while (place_ < text_.size() && (text_[place_] == ' ' || text_[place_] == '\t' || text_[place_] == '\r' || text_[place_] == '\n')) place_++;
  }

  void expect(char expected) {
    if (peek() != expected) throw std::runtime_error(std::string("JSON: expected ") + expected);
    place_++;
  }

  static void append(std::string &out, std::uint32_t scalar) {
    if (scalar < 0x80) {
      out += static_cast<char>(scalar);
    } else if (scalar < 0x800) {
      out += static_cast<char>(0xC0 | scalar >> 6);
      out += static_cast<char>(0x80 | (scalar & 0x3F));
    } else if (scalar < 0x10000) {
      out += static_cast<char>(0xE0 | scalar >> 12);
      out += static_cast<char>(0x80 | (scalar >> 6 & 0x3F));
      out += static_cast<char>(0x80 | (scalar & 0x3F));
    } else {
      out += static_cast<char>(0xF0 | scalar >> 18);
      out += static_cast<char>(0x80 | (scalar >> 12 & 0x3F));
      out += static_cast<char>(0x80 | (scalar >> 6 & 0x3F));
      out += static_cast<char>(0x80 | (scalar & 0x3F));
    }
  }

  std::uint32_t unit() {
    if (place_ + 4 > text_.size()) throw std::runtime_error("JSON: short escape");
    const std::uint32_t result = static_cast<std::uint32_t>(std::stoul(text_.substr(place_, 4), nullptr, 16));
    place_ += 4;
    return result;
  }

  std::string string() {
    expect('"');
    std::string out;
    while (place_ < text_.size() && text_[place_] != '"') {
      const char character = text_[place_++];
      if (character != '\\') {
        out += character;
        continue;
      }
      const char escape = text_.at(place_++);
      switch (escape) {
        case 'b': out += '\b'; break;
        case 'f': out += '\f'; break;
        case 'n': out += '\n'; break;
        case 'r': out += '\r'; break;
        case 't': out += '\t'; break;
        case 'u': {
          std::uint32_t scalar = unit();
          if (scalar >= 0xD800 && scalar < 0xDC00 && text_.compare(place_, 2, "\\u") == 0) {
            place_ += 2;
            const std::uint32_t low = unit();
            scalar = 0x10000 + ((scalar - 0xD800) << 10) + (low - 0xDC00);
          }
          append(out, scalar);
          break;
        }
        default: out += escape;
      }
    }
    expect('"');
    return out;
  }

  const std::string &text_;
  std::size_t place_ = 0;
};

Node tree_of(const Json &value) {
  Node node(value.member("name")->string);
  if (const Json *attributes = value.member("attributes")) {
    for (const auto &entry : attributes->object) node.attributes[entry.first] = entry.second.string;
  }
  if (const Json *children = value.member("children")) {
    for (const Json &child : children->array) node.children.push_back(tree_of(child));
  }
  if (const Json *text = value.member("text")) node.text = text->string;
  return node;
}

/// Every formula of the core's speech fixture, in every vocabulary, as the file says.
TEST(the_fixtures_formulas_read_as_the_core_reads_them) {
  // The built-in adapters must forward every table and composition without changing a reading.
  std::vector<std::shared_ptr<const Vocabulary>> built_ins;
  for (const auto &locale : supported_locales()) built_ins.push_back(std::make_shared<BuiltInVocabulary>(locale));
  const VocabularyCatalog inherited(built_ins);
  std::ifstream file(root + "/tests/fixtures/golden/speech.jsonl", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  int count = 0;
  while (std::getline(file, line)) {
    if (line.empty()) continue;
    const Json fixture = JsonReader(line).value();
    const Node node = tree_of(*fixture.member("tree"));
    for (const auto &entry : fixture.member("readings")->object) {
      const Reading reading = read(node, entry.first);
      if (reading.text != entry.second.string || reading.language != entry.first) {
        report(__FILE__, __LINE__, "reading in " + entry.first + " of " + line.substr(0, 200) + ": " + reading.text + " (" + reading.language + ")");
      }
      const Reading forwarded = read(node, entry.first, inherited);
      if (forwarded.text != reading.text || forwarded.language != reading.language)
        report(__FILE__, __LINE__, "built-in adapter for " + entry.first + " of " + line.substr(0, 200) + ": " + forwarded.text);
      count++;
    }
  }
  CHECK_EQ(count, 6 * 864);
}

std::string word_text(Word word) {
  switch (word) {
    case Word::plus: return "plus";
    case Word::accent_vector: return "accent_vector";
    default: return "word" + std::to_string(static_cast<int>(word));
  }
}

/// A vocabulary whose words are their names, and whose phrases show what they were given.
class Named : public Vocabulary {
 public:
  explicit Named(std::string tag, bool misses_plus = false, std::string fourth = "fourth")
      : tag_(std::move(tag)), misses_plus_(misses_plus), fourth_(std::move(fourth)) {}

  std::string language() const override { return tag_; }

  std::map<Word, std::string> words() const override {
    std::map<Word, std::string> all;
    for (std::size_t index = 0; index < word_count; index++) {
      const Word word = static_cast<Word>(index);
      if (!(misses_plus_ && word == Word::plus)) all[word] = word_text(word);
    }
    return all;
  }

  std::set<Word> accents_before() const override { return {Word::accent_vector}; }

  std::map<std::string, std::string> ordinal_roots() const override { return {{"4", fourth_}}; }

  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const override {
    std::string joined;
    for (const std::string &part : parts) {
      if (phrase == Phrase::join) {
        if (!part.empty()) joined += (joined.empty() ? "" : " ") + part;
      } else {
        joined += (joined.empty() ? "" : ", ") + part;
      }
    }
    if (phrase == Phrase::join) return joined;
    const char *name = phrase == Phrase::squared ? "squared" : phrase == Phrase::ordinal_root ? "ordinal_root" : phrase == Phrase::accent ? "accent" : "phrase";
    return std::string(name) + "(" + joined + "; " + std::to_string(number) + "; " + (flag ? "true" : "false") + ")";
  }

 private:
  std::string tag_;
  bool misses_plus_;
  std::string fourth_;
};

TEST(a_hosts_vocabulary_reads_in_its_own_words) {
  const VocabularyCatalog catalog({std::make_shared<Named>("tlh"), std::make_shared<Named>("vo", true), std::make_shared<Named>("eo", false, "")});
  // The one with a word missing is left out, and so is the one with an empty ordinal.
  std::vector<std::string> expected{"tlh"};
  for (const std::string &tag : supported_locales()) expected.push_back(tag);
  CHECK((catalog.languages() == expected));
  const Node formula = math(
      "<math><msup><mi>\U0001D538</mi><mn>2</mn></msup><mo>+</mo><mroot><mi>é</mi><mn>4</mn></mroot><mo>+</mo>"
      "<mover><mi>v</mi><mo>→</mo></mover></math>");
  const Reading reading = read(formula, "tlh", catalog);
  CHECK_EQ(reading.language, "tlh");
  CHECK_EQ(reading.text,
           "squared(\U0001D538; 0; false) plus ordinal_root(é, fourth; 0; false) plus accent(accent_vector, v; 0; true)");
  // Other locales read as they do without it.
  CHECK_EQ(read(formula, "fr", catalog).language, "fr");
  CHECK_EQ(read(formula, "vo", catalog).language, "en");
  // A catalog is copied cheaply, and the copy outlives the original.
  const VocabularyCatalog *original = new VocabularyCatalog(catalog);
  const VocabularyCatalog copy = *original;
  delete original;
  CHECK_EQ(read(formula, "tlh", copy).language, "tlh");
}

/// A vocabulary written before there were words past `Word::end_long_division`, which has none of them.
class WithoutFurtherWords : public Named {
 public:
  WithoutFurtherWords() : Named("tlh") {}

  std::map<Word, std::string> words() const override {
    auto all = Named::words();
    all.erase(all.upper_bound(Word::end_long_division), all.end());
    return all;
  }
};

/// Says a further accent before its base.
class AcuteBefore : public Named {
 public:
  AcuteBefore() : Named("vo") {}
  std::set<Word> accents_before() const override { return {Word::accent_acute}; }
};

TEST(a_vocabulary_need_not_have_the_further_words) {
  const VocabularyCatalog catalog({std::make_shared<WithoutFurtherWords>(), std::make_shared<AcuteBefore>()});
  const Node formula = math("<math><mi>A</mi><mo>⊕</mo><mover accent='true'><mi>x</mi><mo>´</mo></mover><mover accent='true'><mi>x</mi><mo>`</mo></mover></math>");
  const Reading without = read(formula, "tlh", catalog);
  CHECK_EQ(without.language, "tlh");
  CHECK_EQ(without.text, "A ⊕ phrase(x, ´; 0; false) phrase(x, `; 0; false)");
  const std::string plus = word_text(Word::circled_plus), acute = word_text(Word::accent_acute), grave = word_text(Word::accent_grave);
  CHECK_EQ(read(formula, "vo", catalog).text, "A " + plus + " accent(" + acute + ", x; 0; true) accent(" + grave + ", x; 0; false)");
  // The built-in ones have every word.
  for (const auto &locale : supported_locales()) {
    const auto words = BuiltInVocabulary(locale).words();
    CHECK_EQ(words.size(), word_count);
    for (const auto &entry : words) CHECK(!entry.second.empty());
  }
}

/// A vocabulary written before there were phrases past `Phrase::result`, which says nothing for them.
class WithoutLastPhrases : public Named {
 public:
  WithoutLastPhrases() : Named("vo") {}
  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const override {
    return phrase > Phrase::result ? std::string() : Named::compose(phrase, parts, number, flag);
  }
};

TEST(a_vocabulary_need_not_have_the_last_phrases) {
  const VocabularyCatalog catalog({std::make_shared<Named>("tlh"), std::make_shared<WithoutLastPhrases>()});
  const Node formula = math(
      "<math><mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mo>(</mo><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mtd></mlabeledtr>"
      "<mtr><mtd><menclose notation='updiagonalstrike'><mi>x</mi></menclose></mtd><mtd><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac></mtd></mtr></mtable></math>");
  CHECK_EQ(read(formula, "tlh", catalog).text,
           "phrase(; 1; false) phrase(n, k; 0; true) , phrase(1; 0; false) phrase(; 2; false) phrase(x; 0; true) , phrase(n, k; 0; true)");
  const Reading without = read(formula, "vo", catalog);
  CHECK_EQ(without.language, "vo");
  CHECK_EQ(without.text, "phrase(; 1; false) " + word_text(Word::open_paren) + " phrase(n, k; 0; true) " + word_text(Word::close_paren) +
                             " , 1 phrase(; 2; false) x , phrase(n, k; 0; true)");
  const Node cases = math(
      "<math><mrow><mo>{</mo><mtable columnalign='left'><mtr><mtd><menclose notation='box'><mi>x</mi></menclose></mtd><mtd><mi>y</mi></mtd></mtr></mtable></mrow>"
      "<munderover><mrow><mi>x</mi><mi>y</mi></mrow><mi>k</mi><mi>n</mi></munderover><munder><mi>max</mi><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable></munder></math>");
  CHECK_EQ(read(cases, "tlh", catalog).text,
           "phrase(phrase(; 1; false) phrase(x; 0; true) , y; 1; false) phrase(phrase(phrase(x y; 0; false), k; 0; false), n; 0; false) phrase(max, phrase(x , y; 0; false); 0; false)");
  CHECK_EQ(read(cases, "vo", catalog).text,
           word_text(Word::open_brace) + " phrase(; 1; false) phrase(; 1; false) x , y phrase(phrase(x y, k; 0; false), n; 0; false) phrase(max, x , y; 0; false)");
}

class RegionalTestVocabulary : public RegionalVocabulary {
 public:
  RegionalTestVocabulary() : RegionalVocabulary("en-AU", std::make_shared<BuiltInVocabulary>("en-GB"), {{Word::plus, "regional plus"}}) {}
  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const override {
    return phrase == Phrase::squared ? "regional square " + parts.at(0) : RegionalVocabulary::compose(phrase, parts, number, flag);
  }
};

TEST(regional_vocabulary_inherits_words_and_phrases) {
  const auto region = std::make_shared<RegionalTestVocabulary>();
  const VocabularyCatalog catalog({region, std::make_shared<RegionalVocabulary>("en-NZ", region),
                                  std::make_shared<RegionalVocabulary>("tlh-AU", std::make_shared<Named>("tlh"))});
  const Node formula = math("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mtext>plus</mtext><mo>)</mo></math>");
  const std::string expected = "open round bracket regional square x regional plus plus close round bracket";
  CHECK_EQ(read(formula, "en-AU", catalog).text, expected);
  CHECK_EQ(read(formula, "en-NZ", catalog).text, expected);
  CHECK_EQ(read(formula, "en-NZ", catalog).language, "en-NZ");
  CHECK_EQ(read(formula, "en-CA", catalog).language, "en");
  const Node root_formula = math("<math><mroot><mi>x</mi><mn>4</mn></mroot></math>");
  CHECK_EQ(read(root_formula, "en-AU", catalog).text, read(root_formula, "en-GB").text);
  CHECK_EQ(read(root_formula, "tlh-AU", catalog).text, "ordinal_root(x, fourth; 0; false)");
  std::atomic<int> same{0};
  std::vector<std::thread> threads;
  for (int i = 0; i < 4; i++) threads.emplace_back([&] {
    for (int count = 0; count < 20; count++) if (read(formula, "en-AU", catalog).text == expected) same++;
  });
  for (auto &thread : threads) thread.join();
  CHECK_EQ(same.load(), 80);
}

/// Composes as it is told to.
class Composing : public Named {
 public:
  explicit Composing(std::function<void(Phrase)> work) : Named("tlh"), work_(std::move(work)) {}

  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t, bool) const override {
    work_(phrase);
    std::string joined;
    for (const std::string &part : parts) joined += (joined.empty() ? "" : " ") + part;
    return joined;
  }

 private:
  std::function<void(Phrase)> work_;
};

struct NoWords : std::runtime_error {
  using std::runtime_error::runtime_error;
};

TEST(a_vocabulary_that_throws_ends_the_reading_with_its_exception) {
  const Node formula = math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></math>");
  bool is_failing = true;
  int calls = 0;
  const VocabularyCatalog catalog({std::make_shared<Composing>([&](Phrase phrase) {
    if (!is_failing) return;
    calls++;
    if (phrase == Phrase::squared) throw NoWords("no words");
  })});
  const auto failure = REFUSED(NoWords, read(formula, "tlh", catalog));
  CHECK(failure && std::string(failure->what()) == "no words");
  // The first is the one, and nothing is composed after it.
  CHECK_EQ(calls, 1);
  // The catalog and the thread read as before.
  is_failing = false;
  CHECK_EQ(read(formula, "tlh", catalog).text, "x plus y");
}

TEST(a_vocabulary_that_throws_in_a_deep_formula_ends_the_reading) {
  Node deep = math("<math><msup><mi>x</mi><mn>2</mn></msup></math>");
  for (int level = 0; level < 50; level++) {
    Node parent("mrow");
    parent.children.push_back(std::move(deep));
    deep = std::move(parent);
  }
  const VocabularyCatalog catalog({std::make_shared<Composing>([](Phrase) { throw NoWords("no words"); })});
  CHECK(REFUSED(NoWords, read(deep, "tlh", catalog)).has_value());
}

TEST(a_vocabulary_may_read_another_formula_and_catch_its_exception) {
  const Node square = math("<math><msup><mi>x</mi><mn>2</mn></msup></math>");
  const VocabularyCatalog inner({std::make_shared<Composing>([](Phrase) { throw NoWords("inner"); })});
  int caught = 0;
  const VocabularyCatalog outer({std::make_shared<Composing>([&](Phrase phrase) {
    if (phrase != Phrase::squared) return;
    try {
      read(square, "tlh", inner);
    } catch (const NoWords &) {
      caught++;
    }
  })});
  CHECK_EQ(read(square, "tlh", outer).text, "x");
  CHECK_EQ(caught, 1);
}

TEST(an_image_provider_that_throws_ends_the_layout_with_its_exception) {
  int calls = 0;
  const ImageProvider provider = [&calls](const std::string &) -> std::optional<Image> {
    calls++;
    throw NoWords("no image");
  };
  const Node formula = math("<math><mi><mglyph src='a' alt='a'/></mi><mi><mglyph src='b' alt='b'/></mi></math>");
  const auto failure = REFUSED(NoWords, Layout(formula, style(false, provider)));
  CHECK(failure && std::string(failure->what()) == "no image");
  CHECK_EQ(calls, 1);
}

TEST(a_reading_says_what_bound_it_is_past) {
  CHECK(!read(token("mn", "7")).exceeded_limit);
  CHECK(read(token("mtext", std::string(50001, 'a'))) == (Reading{"", "en", Limit::text_length}));
  Node deep = token("mn", "7");
  for (int level = 0; level < 5000; level++) {
    Node parent("mrow");
    parent.children.push_back(token("mn", "1"));
    parent.children.push_back(std::move(deep));
    deep = std::move(parent);
  }
  CHECK(read(deep).exceeded_limit == Limit::depth);
  // More than is handed over, in what is not read aloud: the tree alone knows of it.
  Node hidden("mphantom");
  hidden.children.resize(100000, token("mn", "7"));
  CHECK(read(hidden).exceeded_limit == Limit::nodes);
}

TEST(the_header_compiles_before_and_after_that_of_windows) {
  CHECK_EQ(read_after_windows_header(), "x");
  CHECK_EQ(read_before_windows_header(), "x");
}

TEST(a_catalog_of_nothing_is_the_built_in_one) {
  const VocabularyCatalog empty;
  CHECK((empty.languages() == supported_locales()));
  CHECK_EQ(read(math("<math><mn>1</mn></math>"), "fr", empty).language, "fr");
  const VocabularyCatalog with_null({nullptr});
  CHECK((with_null.languages() == supported_locales()));
}

TEST(vocabularies_are_called_from_many_threads) {
  const VocabularyCatalog catalog({std::make_shared<Named>("tlh")});
  const Node formula = math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>");
  const std::string expected = read(formula, "tlh", catalog).text;
  std::atomic<int> same{0};
  std::vector<std::thread> threads;
  for (int index = 0; index < 4; index++) {
    threads.emplace_back([&] {
      for (int count = 0; count < 50; count++) {
        try {
          if (read(formula, "tlh", catalog).text == expected) same++;
        } catch (...) {
        }
      }
    });
  }
  for (std::thread &thread : threads) thread.join();
  CHECK_EQ(same.load(), 200);
}

TEST(a_deep_tree_of_a_hosts_is_read_as_far_as_the_bounds) {
  Node deep = token("mn", "7");
  for (int level = 0; level < 5000; level++) {
    Node parent("mrow");
    parent.children.push_back(token("mn", "1"));
    parent.children.push_back(std::move(deep));
    deep = std::move(parent);
  }
  const std::string reading = read(deep).text;
  CHECK(reading.compare(0, 5, "1 1 1") == 0 && reading.find('7') == std::string::npos);
}

// MARK: Encodings

// By Windows, and elsewhere by the core's tables, which scripts/build-windows.sh selects there.
TEST(a_legacy_encoding_is_decoded) {
  const std::string latin = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mtext>\xE9\xD7</mtext></math>";
  CHECK_EQ(Node::parse(latin).children.at(0).text, "\xC3\xA9\xC3\x97");
  const std::string japanese = "<?xml version=\"1.0\" encoding=\"Shift_JIS\"?><math><mtext>\x90\x94\x8A\x77</mtext></math>";
  CHECK_EQ(Node::parse(japanese).children.at(0).text, "\xE6\x95\xB0\xE5\xAD\xA6");
}

TEST(an_encoding_that_is_not_one_is_refused) {
  if (auto failure = REFUSED(InvalidMarkup, math(R"(<?xml version="1.0" encoding="no-such-encoding"?><math/>)"))) {
    CHECK_EQ(failure->reason(), "encoding");
  }
}

// MARK: Windows

#if defined(_WIN32)

/// The pixels of a render, which are blue, green, red and alpha.
struct Picture {
  std::vector<std::uint8_t> pixels;
  std::uint32_t width;

  const std::uint8_t *at(std::uint32_t x, std::uint32_t y) const { return &pixels[(std::size_t{y} * width + x) * 4]; }

  bool is_white(std::uint32_t x, std::uint32_t y) const {
    const std::uint8_t *pixel = at(x, y);
    return pixel[0] == 255 && pixel[1] == 255 && pixel[2] == 255;
  }

  /// The box of the pixels that are not white: left, top, right and bottom, the last two past the ink. All zero for none.
  std::array<std::uint32_t, 4> ink(std::uint32_t height) const {
    std::uint32_t left = width, top = height, right = 0, bottom = 0;
    for (std::uint32_t y = 0; y < height; y++) {
      for (std::uint32_t x = 0; x < width; x++) {
        if (is_white(x, y)) continue;
        left = x < left ? x : left;
        top = y < top ? y : top;
        right = x + 1 > right ? x + 1 : right;
        bottom = y + 1 > bottom ? y + 1 : bottom;
      }
    }
    if (right == 0) return {0, 0, 0, 0};
    return {left, top, right, bottom};
  }
};

Picture render(const Layout &layout, float x, float y, std::uint32_t width, std::uint32_t height) {
  return Picture{layout.render(width, height, x, y, 1.0f, Color{1, 1, 1, 1}), width};
}

TEST(the_default_font_lays_out) {
  const Layout layout(math("<math><msqrt><mfrac><mn>1</mn><mn>2</mn></mfrac></msqrt></math>"), Style(20));
  CHECK(layout.width() > 0);
  CHECK(layout.ascent() > 10);
}

/// Ahem's glyph at 20 units is a square from 16 above the baseline to 4 below.
TEST(a_glyph_is_rendered_where_the_layout_says) {
  const Layout layout(math("<math><mn>1</mn></math>"), style());
  const Picture picture = render(layout, 10, 30, 60, 60);
  const std::array<std::uint32_t, 4> box = picture.ink(60);
  CHECK_EQ(box[0], 10u);
  CHECK_EQ(box[1], 14u);
  CHECK_EQ(box[2], 30u);
  CHECK_EQ(box[3], 34u);
  const std::uint8_t *center = picture.at(20, 24);
  CHECK(center[0] == 0 && center[1] == 0 && center[2] == 0 && center[3] == 255);
}

TEST(text_of_other_scripts_lays_out) {
  for (const char *text : {"数学", "שלום", "مرحبا", "\U0001F600"}) {
    const Layout layout(math(std::string("<math><mtext>") + text + "</mtext></math>"), style());
    CHECK(layout.width() > 0);
  }
}

TEST(an_image_is_drawn_at_its_size) {
  const ImageProvider provider = [](const std::string &source) -> std::optional<Image> {
    if (source == "blue") return Image(blue(40, 20), 40, 20, 160, false, 4.0f);
    return std::nullopt;
  };
  const Layout layout(math(R"(<math><mi><mglyph src="blue" alt="b"/></mi></math>)"), style(false, provider));
  const Picture picture = render(layout, 0, 30, 60, 50);
  // The image is 10 by 5 on the baseline.
  const std::uint8_t *inside = picture.at(5, 27);
  CHECK(inside[0] > 200 && inside[1] < 50 && inside[2] < 50);
  CHECK(picture.is_white(5, 20));
}

/// An image that is only alpha is a shape, filled with its token's color.
TEST(a_mask_takes_its_tokens_color) {
  const ImageProvider provider = [](const std::string &) -> std::optional<Image> { return Image(solid(400, 255), 20, 20, 20, true); };
  const Layout layout(math(R"(<math><mi mathcolor="red"><mglyph src="m" alt="m"/></mi></math>)"), style(false, provider));
  const Picture picture = render(layout, 0, 30, 40, 40);
  const std::uint8_t *inside = picture.at(10, 20);
  CHECK(inside[0] < 50 && inside[1] < 50 && inside[2] > 200);
}

TEST(copied_layout_retains_resources_for_repeated_rendering) {
  auto pixels = std::make_shared<std::vector<std::uint8_t>>(16, std::uint8_t{255});
  const Image image(pixels, 4, 4, 4, true);
  const Layout copy = [&] {
    Layout layout(math(R"(<math><mi>x</mi><mi><mglyph src="m"/></mi></math>)"),
                  style(false, [&](const std::string &) { return image; }));
    return Layout(layout);
  }();
  const auto expected = copy.render(100, 80, 10, 40, 1, Color{1, 1, 1, 1});
  std::fill(pixels->begin(), pixels->end(), std::uint8_t{0});
  std::atomic<int> same{0};
  std::vector<std::thread> threads;
  for (int index = 0; index < 4; index++) {
    threads.emplace_back([&] {
      try {
        if (copy.render(100, 80, 10, 40, 1, Color{1, 1, 1, 1}) == expected) same++;
      } catch (...) {
      }
    });
  }
  for (auto &thread : threads) thread.join();
  CHECK_EQ(same.load(), 4);
}

template <class T>
struct Owned {
  T *pointer = nullptr;
  Owned() = default;
  Owned(const Owned &) = delete;
  Owned &operator=(const Owned &) = delete;
  ~Owned() {
    if (pointer) pointer->Release();
  }
  T **out() { return &pointer; }
};

TEST(a_formula_is_drawn_into_a_render_target) {
  CHECK(SUCCEEDED(CoInitializeEx(nullptr, COINIT_MULTITHREADED)));
  Owned<ID2D1Factory> factory;
  CHECK(SUCCEEDED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, __uuidof(ID2D1Factory), nullptr, reinterpret_cast<void **>(factory.out()))));
  Owned<IWICImagingFactory> imaging;
  CHECK(SUCCEEDED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, __uuidof(IWICImagingFactory),
                                   reinterpret_cast<void **>(imaging.out()))));
  if (!factory.pointer || !imaging.pointer) return;
  Owned<IWICBitmap> bitmap;
  CHECK(SUCCEEDED(imaging.pointer->CreateBitmap(60, 60, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand, bitmap.out())));
  if (!bitmap.pointer) return;
  Owned<ID2D1RenderTarget> target;
  CHECK(SUCCEEDED(factory.pointer->CreateWicBitmapRenderTarget(bitmap.pointer, D2D1::RenderTargetProperties(), target.out())));
  if (!target.pointer) return;

  const Layout layout(math("<math><mn>1</mn></math>"), style());
  target.pointer->BeginDraw();
  target.pointer->Clear(D2D1::ColorF(D2D1::ColorF::White));
  layout.draw(target.pointer, 10, 30);
  CHECK(SUCCEEDED(target.pointer->EndDraw()));

  std::vector<std::uint8_t> pixels(60 * 60 * 4);
  CHECK(SUCCEEDED(bitmap.pointer->CopyPixels(nullptr, 60 * 4, static_cast<UINT>(pixels.size()), pixels.data())));
  const Picture picture{pixels, 60};
  const std::uint8_t *center = picture.at(20, 24);
  CHECK(center[0] == 0 && center[1] == 0 && center[2] == 0);
  CHECK(picture.is_white(5, 5));

  // The whole layout and its rows one by one give what `render` gives.
  const Layout rows(math("<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>"), style(), 60);
  CHECK(rows.rows().size() > 1);
  const auto drawn = [&](const std::function<void()> &draw) {
    target.pointer->BeginDraw();
    target.pointer->Clear(D2D1::ColorF(D2D1::ColorF::White));
    target.pointer->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    target.pointer->SetTransform(D2D1::Matrix3x2F::Scale(0.5f, 0.5f));
    draw();
    CHECK(SUCCEEDED(target.pointer->EndDraw()));
    CHECK(SUCCEEDED(bitmap.pointer->CopyPixels(nullptr, 60 * 4, static_cast<UINT>(pixels.size()), pixels.data())));
    return pixels;
  };
  const auto expected = rows.render(60, 60, 10, 30, 0.5f, Color{1, 1, 1, 1});
  CHECK(drawn([&] { rows.draw(target.pointer, 10, 30); }) == expected);
  CHECK(drawn([&] {
          for (std::size_t index = 0; index < rows.rows().size(); index++)
            rows.draw_row(index, target.pointer, 10 + rows.rows()[index].origin_x, 30 + rows.rows()[index].origin_y);
        }) == expected);

  // A pointer to an object of another kind, which only a cast can make.
  const auto refused = [&](ID2D1RenderTarget *other, HRESULT with) {
    for (const bool is_whole : {true, false}) {
      try {
        if (is_whole) rows.draw(other, 0, 0);
        else rows.draw_row(0, other, 0, 0);
        CHECK(false);
      } catch (const std::system_error &error) {
        CHECK_EQ(error.code().value(), static_cast<int>(with));
      }
    }
  };
  refused(reinterpret_cast<ID2D1RenderTarget *>(bitmap.pointer), E_NOINTERFACE);
  refused(nullptr, E_INVALIDARG);
}

#endif

#include "shared_layout.inc"

}  // namespace

int main() {
  int failed = 0;
  for (const Test &test : tests()) {
    failures_in_test = 0;
    try {
      test.run();
    } catch (const std::exception &error) {
      report(__FILE__, __LINE__, std::string(test.name) + " threw: " + error.what());
    } catch (...) {
      report(__FILE__, __LINE__, std::string(test.name) + " threw something that is no exception");
    }
    if (failures_in_test > 0) {
      failed++;
      std::cerr << "FAILED " << test.name << " (" << failures_in_test << " failures)" << std::endl;
    }
  }
  std::cout << tests().size() - static_cast<std::size_t>(failed) << " of " << tests().size() << " tests passed, " << checks << " checks" << std::endl;
  return failed == 0 ? 0 : 1;
}
