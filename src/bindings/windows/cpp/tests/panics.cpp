// Tests of a panic in the core: the call throws `InternalError`, and the library works afterwards. They are a
// program of their own, for a library that scripts/build-panic-tests.sh builds: the one that is shipped, which the
// other tests run on, cannot be made to panic.
#include "math_motif.hpp"

#include <functional>
#include <iostream>
#include <thread>

using namespace math_motif;

/// Makes one call of this thread into the core panic: the next, before it does anything, or the next that
/// parses or lays out, once it has its result (src/capi/src/hooks.rs).
extern "C" void math_motif_test_panic(bool is_after_work);

namespace {

int failures = 0;
long checks = 0;

void check(bool condition, int line, const std::string &what) {
  checks++;
  if (condition) return;
  failures++;
  std::cerr << __FILE__ << ":" << line << ": " << what << std::endl;
}

#define CHECK(condition) check((condition), __LINE__, "check failed: " #condition)

template <class E>
bool throws(const std::function<void()> &work) {
  try {
    work();
  } catch (const E &) {
    return true;
  } catch (const std::exception &other) {
    std::cerr << "threw something else: " << other.what() << std::endl;
  }
  return false;
}

const std::string xml = "<math><mfrac><mi>a</mi><msqrt><mn>2</mn></msqrt></mfrac></math>";
const std::string latex = R"(\frac{a}{\sqrt{2}})";

Style style() {
  Style result(20);
  result.font_file = std::string(MATH_MOTIF_ROOT) + "/tests/fixtures/fonts/Ahem.ttf";
  return result;
}

/// What the library makes of the formula: its tree from both parsers, its size and its reading.
struct Results {
  Node node = Node::parse(xml);
  Node latex_node = Node::parse_latex(latex);
  Layout layout{node, style()};
  std::string reading = read(node).text;

  bool operator==(const Results &other) const {
    return node == other.node && latex_node == other.latex_node && reading == other.reading && layout.width() == other.layout.width() &&
           layout.ascent() == other.layout.ascent() && layout.descent() == other.layout.descent();
  }
};

const Results &before() {
  static const Results results;
  return results;
}

void on_another_thread(const std::function<void()> &work) { std::thread(work).join(); }

/// The library gives what it gave before any panic, on this thread and on another, and an error of the markup
/// is still that error, with its own detail.
void check_works() {
  const auto work = [] {
    try {
      CHECK(Results() == before());
    } catch (const std::exception &error) {
      check(false, __LINE__, std::string("threw ") + error.what());
    }
    try {
      const Layout layout(Node("video"), style());
      check(false, __LINE__, "an unsupported element was laid out");
    } catch (const Unsupported &error) {
      CHECK(error.element() == "video");
    }
  };
  work();
  on_another_thread(work);
}

void check_internal(bool is_after_work, const std::function<void()> &work) {
  math_motif_test_panic(is_after_work);
  CHECK(throws<InternalError>(work));
}

const std::function<void()> parse = [] { static_cast<void>(Node::parse(xml)); };
const std::function<void()> parse_latex = [] { static_cast<void>(Node::parse_latex(latex)); };
const std::function<void()> lay_out = [] { static_cast<void>(Layout(before().node, style())); };

void a_panic_before_a_parse_is_an_internal_error() {
  check_internal(false, parse);
  check_internal(false, parse_latex);
  check_works();
}

void a_panic_after_a_parse_is_an_internal_error() {
  check_internal(true, parse);
  check_internal(true, parse_latex);
  check_works();
}

void a_panic_in_a_layout_is_an_internal_error() {
  check_internal(true, lay_out);
  check_works();
}

void a_panic_on_another_thread_is_an_internal_error_there() {
  on_another_thread([] { check_internal(true, lay_out); });
  check_works();
}

void the_library_works_after_many_panics() {
  for (int count = 0; count < 100; count++) check_internal(true, lay_out);
  check_works();
}

}  // namespace

int main() {
  const std::pair<const char *, void (*)()> tests[] = {
      {"a_panic_before_a_parse_is_an_internal_error", a_panic_before_a_parse_is_an_internal_error},
      {"a_panic_after_a_parse_is_an_internal_error", a_panic_after_a_parse_is_an_internal_error},
      {"a_panic_in_a_layout_is_an_internal_error", a_panic_in_a_layout_is_an_internal_error},
      {"a_panic_on_another_thread_is_an_internal_error_there", a_panic_on_another_thread_is_an_internal_error_there},
      {"the_library_works_after_many_panics", the_library_works_after_many_panics},
  };
  // The library's own checks of itself are done once, by the first call.
  CHECK(before().layout.width() > 0 && !before().reading.empty());
  int failed = failures > 0 ? 1 : 0, total = 0;
  for (const auto &[name, run] : tests) {
    failures = 0;
    run();
    total++;
    if (failures > 0) {
      failed++;
      std::cerr << "FAILED " << name << std::endl;
    }
  }
  std::cout << total - failed << " of " << total << " tests passed, " << checks << " checks" << std::endl;
  return failed == 0 ? 0 : 1;
}
