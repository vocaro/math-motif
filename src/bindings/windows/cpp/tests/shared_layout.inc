// Included by the package test runner, using its checks and Windows bitmap helpers.
std::vector<std::string> split_fixture(std::string text, char separator) {
  std::vector<std::string> fields;
  std::stringstream stream(std::move(text));
  std::string field;
  while (std::getline(stream, field, separator)) fields.push_back(field);
  return fields;
}

TEST(shared_layout_geometry_and_rendering) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-layout.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t count = 0;
  while (std::getline(file, line)) {
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 7u);
    if (fields.size() != 7u) continue;
    Style selected = style();
    selected.font_file = fonts_directory + fields[1];
    if (fields[2] != "-") selected.font_variations = {{0x77676874u, std::stof(fields[2])}};
    selected.image_provider = [](const std::string &source) -> std::optional<Image> {
      if (source != "shared-icon") return std::nullopt;
      auto pixels = std::make_shared<std::vector<std::uint8_t>>(8 * 4 * 4, std::uint8_t{0});
      for (std::size_t alpha = 3; alpha < pixels->size(); alpha += 4) (*pixels)[alpha] = 255;
      return Image(pixels, 8, 4, 32, false, 1.0f, ImageStretch::horizontal, 2.0f, 4.0f);
    };
    const float maximum = fields[3] == "-" ? std::numeric_limits<float>::infinity() : std::stof(fields[3]);
    const std::optional<float> first = fields[4] == "-" ? std::nullopt : std::optional<float>(std::stof(fields[4]));
    const Layout layout(math(fields[5]), selected, maximum, first);
    const auto expected = split_fixture(fields[6], ';');
    std::vector<std::array<float, 5>> actual = {{layout.width(), layout.ascent(), layout.descent(), layout.axis_height(), layout.widest_unbreakable_width()}};
    for (const auto &row : layout.rows()) actual.push_back({row.origin_x, row.origin_y, row.width, row.ascent, row.descent});
    CHECK_EQ(expected.size(), actual.size());
    for (std::size_t row = 0; row < std::min(expected.size(), actual.size()); row++) {
      const auto reference = split_fixture(expected[row], ',');
      CHECK_EQ(reference.size(), actual[row].size());
      for (std::size_t i = 0; i < std::min(reference.size(), actual[row].size()); i++) {
        check_near(__FILE__, __LINE__, actual[row][i], std::stof(reference[i]), 0.01, fields[0].c_str());
      }
    }
#if defined(_WIN32)
    const auto width = static_cast<std::uint32_t>(std::ceil(layout.width() + 32));
    const auto height = static_cast<std::uint32_t>(std::ceil(layout.ascent() + layout.descent() + 32));
    const float baseline = layout.ascent() + 16;
    const Picture bitmap = render(layout, 16, baseline, width, height);
    const auto ink = bitmap.ink(height);
    CHECK(ink[2] > ink[0] && ink[3] > ink[1]);
    CHECK(ink[0] >= 14 && static_cast<float>(ink[2]) <= 18 + layout.width());
    CHECK(ink[1] >= 14 && static_cast<float>(ink[3]) <= 18 + layout.ascent() + layout.descent());
    CHECK(bitmap.pixels == render(layout, 16, baseline, width, height).pixels);
#endif
    count++;
  }
  CHECK_EQ(count, 29u);
  std::cout << "Shared layout fixture: " << count << " geometry cases" << std::endl;
}

TEST(shared_external_corpus_is_bounded_and_repeatable) {
  std::size_t accepted = 0, rejected = 0;
  for (const std::string dataset : {"openstax-precalculus", "sre-mathspeak"}) {
    std::ifstream file(root + "/tests/fixtures/corpora/" + dataset + "/manifest.json", std::ios::binary);
    CHECK(static_cast<bool>(file));
    std::ostringstream buffer;
    buffer << file.rdbuf();
    const std::string text = buffer.str();
    const Json manifest = JsonReader(text).value();
    const Json *cases = manifest.member("cases");
    CHECK(cases != nullptr);
    if (!cases) continue;
    for (const Json &sample : cases->array) {
      const std::string id = sample.member("id")->string;
      const Json *expected = sample.member("expectedInvalidMarkup");
      try {
        const Node formula = math(sample.member("markup")->string);
        Style selected = style();
        selected.font_size = std::stof(sample.member("fontSize")->string);
        const Layout first(formula, selected), second(formula, selected);
        const std::array<float, 3> bounds = {first.width(), first.ascent(), first.descent()};
        CHECK((bounds == std::array<float, 3>{second.width(), second.ascent(), second.descent()}));
        for (float dimension : bounds) {
          if (!(std::isfinite(dimension) && dimension >= 0 && dimension <= 50000)) report(__FILE__, __LINE__, id + " is out of bounds");
        }
        CHECK(expected == nullptr);
        accepted++;
      } catch (const InvalidMarkup &failure) {
        if (!expected || failure.reason() != expected->string) report(__FILE__, __LINE__, id + ": " + failure.what());
        rejected++;
      } catch (const LayoutError &failure) {
        report(__FILE__, __LINE__, id + ": " + failure.what());
      }
    }
  }
  CHECK_EQ(accepted, 393u);
  CHECK_EQ(rejected, 3u);
  std::cout << "Shared external corpus: " << accepted << " layouts, " << rejected << " expected rejections" << std::endl;
}

TEST(shared_trees) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-trees.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t layouts = 0, refusals = 0;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 12u);
    if (fields.size() != 12u) continue;
    const auto repeated = [&fields](std::size_t text, std::size_t count) {
      std::string result;
      const std::size_t repeat = std::stoul(fields[count]);
      result.reserve(repeat * fields[text].size());
      for (std::size_t i = 0; i < repeat; i++) result += fields[text];
      return result;
    };
    Node leaf(fields[6]);
    leaf.text = repeated(7, 8);
    if (fields[9] != "-") leaf.attributes[fields[9]] = repeated(10, 11);
    // One leaf, as often as the case says.
    Node body(fields[4]);
    body.children.assign(std::stoul(fields[5]), leaf);
    for (std::size_t level = std::stoul(fields[3]); level > 0; level--) {
      Node parent("mrow");
      parent.children.push_back(std::move(body));
      body = std::move(parent);
    }
    Node tree("math");
    tree.children.push_back(std::move(body));
    std::string outcome;
    try {
      const Layout layout(tree, style());
      outcome = "layout";
      layouts++;
    } catch (const InvalidMarkup &) {
      outcome = "invalid";
      refusals++;
    } catch (const LimitExceeded &) {
      outcome = "limit";
      refusals++;
    } catch (const Unsupported &) {
      outcome = "unsupported";
      refusals++;
    }
    if (fields[1] != outcome) report(__FILE__, __LINE__, fields[0] + ": expected " + fields[1] + ", got " + outcome);
    if (fields[2] != "-") {
      const std::string reading = read(tree).text;
      if (fields[2] != reading) report(__FILE__, __LINE__, fields[0] + ": read as \"" + reading + "\", not \"" + fields[2] + "\"");
    }
  }
  CHECK_EQ(layouts, 7u);
  CHECK_EQ(refusals, 8u);
  std::cout << "Shared tree fixture: " << layouts << " layouts, " << refusals << " typed refusals" << std::endl;
}

TEST(shared_adversarial_markup) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-adversarial.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t layouts = 0, refusals = 0;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 7u);
    if (fields.size() != 7u) continue;
    std::string markup = fields[3];
    const std::size_t repeat = std::stoul(fields[6]);
    markup.reserve(markup.size() + repeat * fields[4].size() + fields[5].size());
    for (std::size_t i = 0; i < repeat; i++) markup += fields[4];
    markup += fields[5];
    std::string outcome;
    try {
      const Node node = fields[1] == "xml" ? math(markup) : Node::parse_latex(markup);
      CHECK_EQ(read(node).text, read(node).text);
      const Layout layout(node, style());
      for (float value : {layout.width(), layout.ascent(), layout.descent()}) {
        CHECK(std::isfinite(value) && value >= 0 && value <= 50000);
      }
#if defined(_WIN32)
      render(layout, 8, 24, 64, 64);
#endif
      outcome = "layout";
      layouts++;
    } catch (const InvalidMarkup &) {
      outcome = "invalid";
      refusals++;
    } catch (const LimitExceeded &) {
      outcome = "limit";
      refusals++;
    } catch (const Unsupported &) {
      outcome = "unsupported";
      refusals++;
    }
    if (fields[2] != "bounded" && fields[2] != outcome) {
      report(__FILE__, __LINE__, fields[0] + ": expected " + fields[2] + ", got " + outcome);
    }
  }
  CHECK_EQ(layouts + refusals, 81u);
  CHECK(layouts >= 12);
  CHECK(refusals >= 12);
  std::cout << "Shared adversarial fixture: " << layouts << " layouts, " << refusals << " typed refusals" << std::endl;
}

// The bytes of a field of a shared case, where `%` and two hexadecimal digits are one byte.
std::string unescaped(const std::string &field) {
  std::string bytes;
  for (std::size_t index = 0; index < field.size(); index++) {
    if (field[index] == '%' && index + 2 < field.size()) {
      bytes += static_cast<char>(std::stoi(field.substr(index + 1, 2), nullptr, 16));
      index += 2;
    } else {
      bytes += field[index];
    }
  }
  return bytes;
}

// A tree on one line, as `shared-parser.tsv` has it: a name, attributes by name, text, where a mark
// stands as the text before it, and children.
std::string described(const Node &node, const std::string &parent = {}) {
  std::string line = node.name;
  std::string separator = "[";
  for (const auto &[name, value] : node.attributes) {
    line += separator + name + "=\"" + value + "\"";
    separator = " ";
  }
  if (!node.attributes.empty()) line += "]";
  if (!node.text.empty()) line += "\"" + node.text + "\"";
  if (node.token_text_offset) line += "@\"" + parent.substr(0, *node.token_text_offset) + "\"";
  separator = "(";
  for (const Node &child : node.children) {
    line += separator + described(child, node.text);
    separator = " ";
  }
  if (!node.children.empty()) line += ")";
  return line;
}

// The cases that every binding runs: the same tree, or the same refusal for the same reason.
TEST(shared_documents) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-parser.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t cases = 0;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 4u);
    if (fields.size() != 4u) continue;
    cases++;
    std::string outcome;
    try {
      outcome = "tree " + described(Node::parse(unescaped(fields[2])));
    } catch (const InvalidMarkup &refusal) {
      outcome = "invalid " + refusal.reason();
    } catch (const LimitExceeded &) {
      outcome = "limit -";
    }
    const std::string expected = fields[1] + " " + unescaped(fields[3]);
    if (outcome != expected) std::cout << fields[0] << std::endl;
    CHECK_EQ(outcome, expected);
  }
  CHECK_EQ(cases, 59u);
}

// The cases that every binding runs: the core reads the declaration, so each gives the same answer.
TEST(shared_encoding_declarations) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-encodings.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  // Windows decodes. Elsewhere only a library that is built with the tables reads a legacy encoding.
#if defined(_WIN32)
  const bool decodes = true;
#else
  const bool decodes = (mml_features() & MML_FEATURE_ENCODINGS) != 0;
#endif
  std::string line;
  std::size_t cases = 0;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 4u);
    if (fields.size() != 4u) continue;
    cases++;
    std::string outcome;
    try {
      outcome = "text " + Node::parse(unescaped(fields[2])).children.at(0).text;
    } catch (const InvalidMarkup &refusal) {
      outcome = refusal.reason();
    }
    const std::string expected = fields[1] == "text" && decodes ? "text " + fields[3] : "encoding";
    if (outcome != expected) std::cout << fields[0] << std::endl;
    CHECK_EQ(outcome, expected);
  }
  CHECK_EQ(cases, 27u);
}

// The input with what the fixture repeats written out: `⟦3*ab⟧` is `ababab`.
static std::string expanded(const std::string &input) {
  const std::string open = "\xE2\x9F\xA6", close = "\xE2\x9F\xA7";
  std::string result;
  std::size_t from = 0;
  for (std::size_t at; (at = input.find(open, from)) != std::string::npos;) {
    const std::size_t star = input.find('*', at), end = input.find(close, at);
    result += input.substr(from, at - from);
    const std::string text = input.substr(star + 1, end - star - 1);
    for (std::size_t count = std::stoul(input.substr(at + open.size(), star - at - open.size())); count > 0; count--) result += text;
    from = end + close.size();
  }
  return result + input.substr(from);
}

// Each case of `shared-errors.tsv` is the exception of its class, so that a program can tell bad markup
// from a font that cannot be used, a defect in the library and a build without a parser.
TEST(shared_errors) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-errors.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t cases = 0;
  std::set<std::string> classes;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 6u);
    if (fields.size() != 6u) continue;
    cases++;
    const std::string &source = fields[1], input = expanded(fields[2]);
    std::string outcome = "none -";
    try {
      if (source == "status") {
        // What the core answers only for a defect, for a font that this header does not hand it and for
        // a parser that this build has: the header's reading of the status alone.
        detail::fail(static_cast<MMLStatus>(std::stoul(fields[3])), input == "-" ? std::string() : input);
      }
      const Node node = source == "latex" ? Node::parse_latex(input) : math(input);
      if (source == "layout") {
        const Layout layout(node, style());
      }
    } catch (const Unsupported &refusal) {
      outcome = "unsupported " + refusal.element();
    } catch (const LimitExceeded &refusal) {
      outcome = "limit " + std::string(detail::limit_names[static_cast<std::size_t>(refusal.limit())]);
    } catch (const InvalidMarkup &refusal) {
      outcome = "invalid " + refusal.reason();
    } catch (const FontUnavailable &) {
      outcome = "font -";
    } catch (const InternalError &) {
      outcome = "internal -";
    } catch (const ParserUnavailable &refusal) {
      outcome = "parser " + refusal.format();
    }
    const std::string expected = fields[4] + " " + fields[5];
    if (outcome != expected) std::cout << fields[0] << std::endl;
    CHECK_EQ(outcome, expected);
    classes.insert(fields[4]);
  }
  CHECK_EQ(cases, 24u);
  CHECK_EQ(classes.size(), 6u);
}

TEST(what_is_not_the_markups_fault_is_a_layout_error_of_its_own) {
  const auto caught = [](const LayoutError &failure) { return std::string(failure.what()); };
  CHECK_EQ(caught(FontUnavailable()), "font unavailable");
  CHECK_EQ(caught(InternalError()), "internal error");
  CHECK_EQ(caught(LimitExceeded(Limit::text_length)), "limit exceeded: text-length");
  // A name that this header has no case for comes from a library of other sources.
  REFUSED(InternalError, detail::fail(MML_STATUS_LIMIT_EXCEEDED, std::string("patience")));
  CHECK_EQ(caught(ParserUnavailable("LaTeX")), "the library was built without the LaTeX parser");
  CHECK_EQ(ParserUnavailable("LaTeX").format(), "LaTeX");
}

// The words that a `piecewise` is drawn with, by the cases that the core and every binding run.
TEST(shared_languages_draw_their_words) {
  std::ifstream file(root + "/tests/fixtures/formulas/shared-languages.tsv", std::ios::binary);
  CHECK(static_cast<bool>(file));
  std::string line;
  std::size_t count = 0;
  while (std::getline(file, line)) {
    const auto fields = split_fixture(line, '\t');
    CHECK_EQ(fields.size(), 4u);
    if (fields.size() != 4u) continue;
    Style selected = style();
    if (fields[1] != "-") selected.locale = fields[1];
    const Layout drawn(math(fields[2]), selected), expected(math(fields[3]), style());
    check_near(__FILE__, __LINE__, drawn.width(), expected.width(), 0.01, fields[0].c_str());
    check_near(__FILE__, __LINE__, drawn.ascent(), expected.ascent(), 0.01, fields[0].c_str());
    check_near(__FILE__, __LINE__, drawn.descent(), expected.descent(), 0.01, fields[0].c_str());
    count++;
  }
  CHECK_EQ(count, 28u);
}
