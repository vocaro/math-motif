// Math Motif lays out presentation MathML with an OpenType MATH font, draws it with Direct2D and
// reads it aloud. This header is the whole C++ package: it wraps the C interface of the Rust core
// (math_motif.h) and what the Windows library has beside it (math_motif_windows.h).
// Link it with math_motif_windows.dll's import library.
//
// It defines no macro, includes nothing of Windows and may stand before or after <windows.h>, with or
// without NOMINMAX. A program that draws includes <d2d1.h> itself, and links only with the library for
// Windows: one for another system parses, lays out and reads.
//
// Text is UTF-8 in std::string, everywhere. Lengths are in the units of the style's font size, usually
// device-independent pixels, and y grows downward, as it does in Direct2D.
#ifndef MATH_MOTIF_HPP
#define MATH_MOTIF_HPP

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

#include "math_motif.h"
#include "math_motif_windows.h"

// Direct2D's, from <d2d1.h>, which a program that draws includes itself.
struct ID2D1RenderTarget;

namespace math_motif {

// MARK: Errors

/// Why a formula was not parsed or laid out. `Unsupported`, `LimitExceeded` and `InvalidMarkup` are
/// about the markup. `FontUnavailable`, `InternalError` and `ParserUnavailable` are not: the same markup
/// may be laid out once the installation, the library or its build is another, so a program reports
/// them as its own faults and not as the author's.
class LayoutError : public std::runtime_error {
 public:
  using std::runtime_error::runtime_error;
};

/// An element the engine does not lay out; callers show `alttext` instead.
class Unsupported : public LayoutError {
 public:
  explicit Unsupported(std::string element) : LayoutError("unsupported element: " + element), element_(std::move(element)) {}

  /// The element's name.
  const std::string &element() const noexcept { return element_; }

 private:
  std::string element_;
};

/// The engine's bounds on untrusted input. doc/user-guide.md#bounds-and-limitations has the number of each.
enum class Limit {
  /// Levels of elements, one in another.
  depth,
  /// Elements of the formula.
  nodes,
  /// Nodes of an XML document, its comments and text included.
  markup_nodes,
  /// Attributes of one element of an XML document.
  element_attributes,
  /// Attributes of all the elements of an XML document.
  attributes,
  /// Namespace declarations that the names of an XML document are looked up in.
  namespace_work,
  /// Elements laid out again to fit nested tables and stretched operators.
  repeated_nodes,
  /// Text of the formula's tokens.
  text_length,
  /// Grid positions and cell comparisons of the formula's tables.
  table_work,
  /// Text and parts of rows tried in breaking text into lines.
  text_work,
  /// The formula's width, ascent or descent.
  extent,
  /// Bytes of markup, or of the text and attributes of a tree that a host builds.
  markup_bytes,
};

namespace detail {

/// The core's names of the bounds, in the order of `Limit`.
inline constexpr std::string_view limit_names[] = {
    "depth",          "nodes",       "markup-nodes", "element-attributes", "attributes", "namespace-work",
    "repeated-nodes", "text-length", "table-work",   "text-work",          "extent",     "markup-bytes",
};

/// The bound that the core names so, and none for no name of one.
inline std::optional<Limit> limit_named(std::string_view name) noexcept {
  for (std::size_t index = 0; index < std::size(limit_names); index++)
    if (limit_names[index] == name) return static_cast<Limit>(index);
  return std::nullopt;
}

}  // namespace detail

/// Deeper, larger or longer than one of the engine's bounds on untrusted input.
class LimitExceeded : public LayoutError {
 public:
  explicit LimitExceeded(Limit limit)
      : LayoutError("limit exceeded: " + std::string(detail::limit_names[static_cast<std::size_t>(limit)])), limit_(limit) {}

  /// The bound that the formula is past.
  Limit limit() const noexcept { return limit_; }

 private:
  Limit limit_;
};

/// Markup that is not MathML the engine can read: an element with the wrong number of children, or
/// XML that does not parse.
class InvalidMarkup : public LayoutError {
 public:
  explicit InvalidMarkup(std::string reason) : LayoutError("invalid markup: " + reason), reason_(std::move(reason)) {}

  /// What is wrong, as the core says; "encoding" for a document in an encoding Windows lacks.
  const std::string &reason() const noexcept { return reason_; }

 private:
  std::string reason_;
};

/// No font to lay out with: the style's font file cannot be opened, is no font that the core reads, or
/// has no face at the style's index, or Windows has no font for the style.
class FontUnavailable : public LayoutError {
 public:
  FontUnavailable() : LayoutError("font unavailable") {}
};

/// A defect in the library. Nothing was laid out, and the library can still be used.
class InternalError : public LayoutError {
 public:
  InternalError() : LayoutError("internal error") {}
};

/// The library was built without the parser for this input.
class ParserUnavailable : public LayoutError {
 public:
  explicit ParserUnavailable(std::string format) : LayoutError("the library was built without the " + format + " parser"), format_(std::move(format)) {}

  /// The input that is not parsed: "MathML" or "LaTeX".
  const std::string &format() const noexcept { return format_; }

 private:
  std::string format_;
};

/// Why markup was not parsed, with the place of what is at fault: what `Source` throws. `rethrow` throws the
/// error that `Node::parse` would.
class SourceError : public LayoutError {
 public:
  SourceError(std::exception_ptr error, const std::string &message, std::optional<std::size_t> offset)
      : LayoutError(message), error_(std::move(error)), offset_(offset) {}

  /// The place in the markup, in bytes of UTF-8 as `Source` has them; none where the parser knows none,
  /// as for an encoding that it cannot read.
  std::optional<std::size_t> offset() const noexcept { return offset_; }

  /// Throws the error itself, such as `InvalidMarkup`.
  [[noreturn]] void rethrow() const { std::rethrow_exception(error_); }

 private:
  std::exception_ptr error_;
  std::optional<std::size_t> offset_;
};

// MARK: Tree

/// A MathML element, independent of any XML parser. Token elements (`mi`, `mn`, `mo`,
/// `mtext`, `ms`) carry their character data in `text` and their element children, with their
/// attributes, in `children`; other elements carry their content in `children`.
///
/// An `mglyph` in a token marks its place in `text` with one U+FFFC OBJECT REPLACEMENT CHARACTER, in
/// document order: `<mi>a<mglyph src="s" alt="t"/>b</mi>` is the text "a", U+FFFC, "b" with one `mglyph`
/// child. An embedded `malignmark` records its position in `token_text_offset`. A host that builds
/// nodes from its own DOM should do the same. Where it does not, `mglyph` children beyond the markers
/// go after the text, in order, and a marker with no `mglyph` left for it is ignored.
///
/// The content elements that hold text, `ci`, `cn`, `csymbol`, `cs` and `cbytes`, carry it in
/// `text` too, and each of their children, such as `sep`, records its position there in
/// `token_text_offset`.
///
/// A node owns its children, so a copy is deep. A tree may be very deep: destroying, copying and
/// comparing one are loops, not recursion.
class Node {
 public:
  /// Local name in the MathML namespace, such as `mfrac`.
  std::string name;

  /// Attributes by local name.
  std::map<std::string, std::string> attributes;

  std::vector<Node> children;

  std::string text;

  /// An embedded `malignmark`'s position in its parent token's raw text, in bytes of UTF-8: the core's
  /// own unit, unlike the UTF-16 units that Swift and Kotlin count. A position is clamped to the text and
  /// rounded down inside a character. `nullopt` places a marker after the displayed token content,
  /// appended `mglyph` children included, before an `ms` token's closing quote.
  std::optional<std::size_t> token_text_offset;

  Node() = default;

  explicit Node(std::string element, std::map<std::string, std::string> attribute_map = {}, std::vector<Node> child_nodes = {},
                std::string token_text = {}, std::optional<std::size_t> text_offset = std::nullopt)
      : name(std::move(element)),
        attributes(std::move(attribute_map)),
        children(std::move(child_nodes)),
        text(std::move(token_text)),
        token_text_offset(text_offset) {}

  Node(const Node &other) : name(other.name), attributes(other.attributes), text(other.text), token_text_offset(other.token_text_offset) {
    struct Pair {
      const Node *from;
      Node *to;
    };
    std::vector<Pair> pending{{&other, this}};
    while (!pending.empty()) {
      Pair pair = pending.back();
      pending.pop_back();
      pair.to->children.resize(pair.from->children.size());
      for (std::size_t index = 0; index < pair.from->children.size(); index++) {
        const Node &from = pair.from->children[index];
        Node &to = pair.to->children[index];
        to.name = from.name;
        to.attributes = from.attributes;
        to.text = from.text;
        to.token_text_offset = from.token_text_offset;
        pending.push_back({&from, &to});
      }
    }
  }

  Node(Node &&other) noexcept
      : name(std::move(other.name)),
        attributes(std::move(other.attributes)),
        children(std::move(other.children)),
        text(std::move(other.text)),
        token_text_offset(other.token_text_offset) {}

  Node &operator=(const Node &other) {
    if (this != &other) {
      Node copy(other);
      *this = std::move(copy);
    }
    return *this;
  }

  Node &operator=(Node &&other) noexcept {
    if (this != &other) {
      name = std::move(other.name);
      attributes = std::move(other.attributes);
      children = std::move(other.children);
      text = std::move(other.text);
      token_text_offset = other.token_text_offset;
    }
    return *this;
  }

  /// Frees the descendants in a loop, so that a tree deeper than the stack destroys.
  ~Node() {
    if (children.empty()) return;
    std::vector<Node> pending = std::move(children);
    children.clear();
    while (!pending.empty()) {
      Node last = std::move(pending.back());
      pending.pop_back();
      for (Node &child : last.children) pending.push_back(std::move(child));
      last.children.clear();
    }
  }

  /// Parses a MathML document or fragment (`<math>...</math>`), for callers that have no DOM of their
  /// own: the bytes of a document in UTF-8, UTF-16 or the encoding its XML declaration names. On Windows
  /// that includes the legacy encodings that Windows has tables for. Namespaces are resolved and
  /// dropped, so a prefixed `<m:math>` reads the same. Only XML's predefined and numeric character
  /// references are known. Document type declarations are refused, so no entity can expand and nothing
  /// external loads; depth and node count are bounded. An `mglyph` in a token becomes a child and one
  /// U+FFFC in the token's text, as above.
  /// @throws LayoutError
  static Node parse(std::string_view xml);
  /// Parses UTF-8 LaTeX math.
  /// @throws ParserUnavailable from a library that was built without the parser.
  static Node parse_latex(std::string_view latex);

  /// Compares in a loop, so that a tree thousands of levels deep compares.
  bool operator==(const Node &other) const {
    std::vector<std::pair<const Node *, const Node *>> pending{{this, &other}};
    while (!pending.empty()) {
      auto [a, b] = pending.back();
      pending.pop_back();
      if (a == b) continue;
      if (a->name != b->name || a->text != b->text || a->token_text_offset != b->token_text_offset || a->attributes != b->attributes ||
          a->children.size() != b->children.size()) {
        return false;
      }
      for (std::size_t index = 0; index < a->children.size(); index++) pending.push_back({&a->children[index], &b->children[index]});
    }
    return true;
  }

  bool operator!=(const Node &other) const { return !(*this == other); }

 private:
  static Node parse_input(std::string_view input, bool latex);
};

// MARK: Style

/// A color in sRGB, from 0 through 1 in each component, not premultiplied. Black by default.
struct Color {
  float red = 0;
  float green = 0;
  float blue = 0;
  float alpha = 1;
};

/// A renderer-specific image operator stretch axis; it does not itself enable stretching.
enum class ImageStretch { horizontal, vertical };

/// An intrinsic size in the layout's units.
struct Size {
  float width = 0;
  float height = 0;
};

/// A rectangle in the layout's units, from its left and top edges: y grows downward.
struct Rect {
  float x = 0;
  float y = 0;
  float width = 0;
  float height = 0;
};

/// An `mglyph` image and its intrinsic size in the layout's units, independent of its pixel dimensions.
/// `width` and `height` in the markup override this size; a single dimension preserves its aspect
/// ratio. Percentages and unitless multiples refer to this size.
///
/// The constructor snapshots the pixels. Image copies and layouts share that immutable snapshot. Pixels
/// are four bytes each, blue, green, red and alpha, with the colors multiplied by the alpha, or, for a
/// mask, one byte of alpha each, a shape that is filled with its token's color. Rows go from the top,
/// `stride` bytes apart.
class Image {
 public:
  using Pixels = std::shared_ptr<const std::vector<std::uint8_t>>;

  /// `scale` is pixels per unit. For example, a 40-by-20 image at scale 2 occupies 20 by 10. A
  /// nonpositive or nonfinite scale, or a resulting size that is nonpositive or nonfinite, falls back
  /// to one pixel per unit. `italic_correction` is the physical right-side script clearance in
  /// intrinsic logical units, added to the image advance, and `top_accent_attachment` the accent
  /// attachment x from the physical left image edge, which RTL placement does not mirror; finite values
  /// from zero through the logical width are accepted, and others ignored. Source metrics apply only to
  /// a token containing exactly one image. `stretch` is a renderer extension for an image-only `mo`: the
  /// `mo`'s `imagestretchdirection` attribute takes precedence, followed by operator text, then this
  /// hint. Direction alone never enables stretching: `stretchy="true"` remains required.
  /// @throws std::invalid_argument if there are no pixels, a side is zero, or `pixels` is too small for them.
  Image(Pixels data, std::uint32_t pixel_width, std::uint32_t pixel_height, std::uint32_t row_bytes, bool is_alpha_mask, float scale = 1,
        std::optional<ImageStretch> direction = std::nullopt, std::optional<float> italic = std::nullopt,
        std::optional<float> accent = std::nullopt)
      : Image(std::move(data), pixel_width, pixel_height, row_bytes, is_alpha_mask,
              Size{std::isfinite(scale) && scale > 0 ? static_cast<float>(pixel_width) / scale : 0.0f,
                   std::isfinite(scale) && scale > 0 ? static_cast<float>(pixel_height) / scale : 0.0f},
              direction, italic, accent) {}

  /// An explicit intrinsic size, which may have a different aspect ratio from the pixels. If either
  /// dimension is nonpositive or nonfinite, both fall back to pixel dimensions.
  Image(Pixels data, std::uint32_t pixel_width, std::uint32_t pixel_height, std::uint32_t row_bytes, bool is_alpha_mask, Size logical,
        std::optional<ImageStretch> direction = std::nullopt, std::optional<float> italic = std::nullopt,
        std::optional<float> accent = std::nullopt)
      : pixels_(nullptr),
        width_(pixel_width),
        height_(pixel_height),
        stride_(row_bytes),
        is_mask_(is_alpha_mask),
        stretch_(direction) {
    const std::uint64_t bytes_per_pixel = is_alpha_mask ? 1 : 4;
    if (!data || pixel_width == 0 || pixel_height == 0 || row_bytes < std::uint64_t{pixel_width} * bytes_per_pixel ||
        data->size() < std::uint64_t{row_bytes} * (pixel_height - 1) + std::uint64_t{pixel_width} * bytes_per_pixel) {
      throw std::invalid_argument("image pixels");
    }
    pixels_ = std::make_shared<const std::vector<std::uint8_t>>(*data);
    const bool is_valid = std::isfinite(logical.width) && logical.width > 0 && std::isfinite(logical.height) && logical.height > 0;
    logical_size_ = is_valid ? logical : Size{static_cast<float>(pixel_width), static_cast<float>(pixel_height)};
    const auto bounded = [this](std::optional<float> metric) -> std::optional<float> {
      if (metric && std::isfinite(*metric) && *metric >= 0 && *metric <= logical_size_.width) return metric;
      return std::nullopt;
    };
    italic_correction_ = bounded(italic);
    top_accent_attachment_ = bounded(accent);
  }

  const Pixels &pixels() const noexcept { return pixels_; }
  std::uint32_t width() const noexcept { return width_; }
  std::uint32_t height() const noexcept { return height_; }
  std::uint32_t stride() const noexcept { return stride_; }

  /// Whether the pixels are one byte of alpha each, a shape filled with its token's color.
  bool is_mask() const noexcept { return is_mask_; }

  Size logical_size() const noexcept { return logical_size_; }
  std::optional<ImageStretch> stretch() const noexcept { return stretch_; }
  std::optional<float> italic_correction() const noexcept { return italic_correction_; }
  std::optional<float> top_accent_attachment() const noexcept { return top_accent_attachment_; }

 private:
  Pixels pixels_;
  std::uint32_t width_;
  std::uint32_t height_;
  std::uint32_t stride_;
  bool is_mask_;
  Size logical_size_;
  std::optional<ImageStretch> stretch_;
  std::optional<float> italic_correction_;
  std::optional<float> top_accent_attachment_;
};

/// Resolves an `mglyph`'s `src` to its image.
///
/// Layout calls it on the thread that lays out, at most once for each distinct `src` in a formula,
/// before it lays out, and passes `src` as written: resolving it against the document's base URL is
/// left to the host, and so is refusing what the document may not read, since `src` is as untrusted as
/// the markup. Returning nothing draws the `mglyph`'s `alt` text instead. An exception ends the
/// layout, and the constructor of `Layout` throws it.
using ImageProvider = std::function<std::optional<Image>(const std::string &source)>;

/// What a layout tells of the elements that its drawing is of. A drawing is the same with each.
enum class Links {
  /// Where the elements with an `id` or an `href` are: `Layout::Row::elements`. It has no links.
  off = MML_LINKS_OFF,
  /// Where every element is, and a link for each thing drawn to the element that it is drawn for.
  elements = MML_LINKS_ELEMENTS,
  /// Where every element is, and a link for each glyph, or for the glyphs that draw one character, to the
  /// part of an element's text that it draws. Takes more memory than `elements`.
  characters = MML_LINKS_CHARACTERS,
};

/// What a host asks of a formula.
struct Style {
  explicit Style(float size = 16) : font_size(size) {}

  /// The surrounding text's font size.
  float font_size;

  Color color;

  /// `display="block"` (or `displaystyle="true"` at the root).
  bool is_display = false;

  /// PostScript name of an installed OpenType MATH font, for which the variations below are used if it
  /// has the axes. Empty, or a font that is not installed, is the first that is installed of STIX Two
  /// Math, Latin Modern Math and Cambria Math, which Windows comes with, and without those a serif. A
  /// font without a MATH table still lays out, with built-in constants and drawn stretchy operators.
  /// Elsewhere than Windows there are no installed fonts: use `font_file`.
  std::string font_name;

  /// The path of a font file, in UTF-8, which need not be installed. It wins over `font_name`. The file is read
  /// into memory and closed. After it has changed, call `Layout::empty_font_cache`.
  std::string font_file;

  /// Which face of `font_file` a collection has.
  std::uint32_t font_face_index = 0;

  /// OpenType variation-axis tags (0x77676874 for `wght`) to values in user coordinates.
  std::map<std::uint32_t, float> font_variations;

  /// Opt-in MATH Device corrections at this fixed number of output pixels per unit. `nullopt` ignores
  /// Device records. Valid scales are 1/64 through 64; invalid values act as `nullopt`. PPEM is the
  /// nearest integer to the inherited font size times this scale. Layout geometry is fixed during
  /// construction and remains the same when drawn into another target.
  std::optional<float> math_device_scale;

  /// Images for `mglyph` elements with `src`; empty uses their `alt` text. Legacy font/index glyphs
  /// resolve independently of this provider.
  ImageProvider image_provider;

  /// What the layout tells of the elements that its drawing is of. See doc/user-guide.md#links-to-the-source.
  Links links = Links::off;

  /// The language of the words that Content MathML is drawn with, such as "if": a BCP 47 tag
  /// or a POSIX or ICU identifier, as `read` takes one. The nearest `xml:lang` or `lang` in the markup counts
  /// before it. Empty, and a language without words, is English. See doc/user-guide.md#the-language-of-content-mathml.
  std::string locale;
};

/// A part of a text, from `start` up to `end`, in bytes of UTF-8.
struct TextRange {
  std::size_t start = 0;
  std::size_t end = 0;

  bool operator==(const TextRange &other) const noexcept { return start == other.start && end == other.end; }
  bool operator!=(const TextRange &other) const noexcept { return !(*this == other); }
};

// MARK: Plumbing

namespace detail {

inline MMLString view(std::string_view text) { return MMLString{text.empty() ? nullptr : text.data(), text.size()}; }

inline std::string to_string(MMLString text) { return text.data && text.length ? std::string(text.data, text.length) : std::string(); }

/// Refuses a library whose C interface has another `version` than the header this was compiled with.
inline void check_interface(std::uint32_t version) {
  if (version == MML_ABI_VERSION) return;
  throw LayoutError("the Math Motif library has version " + std::to_string(version) + " of its C interface, and this program was compiled for version " +
                    std::to_string(MML_ABI_VERSION) + "; use the headers and the library of one release");
}

/// Asks the loaded library for its interface, once. Every way into the library begins with this.
inline void check_library() {
  // After an exception the next call asks again, and throws again.
  static const bool is_checked = (check_interface(mml_abi_version()), true);
  static_cast<void>(is_checked);
}

struct NodeDeleter {
  void operator()(MMLNode *node) const noexcept { mml_node_free(node); }
};
using NodeHandle = std::unique_ptr<MMLNode, NodeDeleter>;

/// The exception for a status that came without a result, and the detail that came with it. A status
/// that the core does not answer this header with, such as that of a missing argument, is a defect.
[[noreturn]] inline void fail(MMLStatus status, const std::string &detail) {
  switch (status) {
    case MML_STATUS_UNSUPPORTED:
      throw Unsupported(detail);
    case MML_STATUS_LIMIT_EXCEEDED:
      if (const std::optional<Limit> limit = limit_named(detail)) throw LimitExceeded(*limit);
      throw InternalError();
    case MML_STATUS_INVALID_MARKUP:
      throw InvalidMarkup(detail);
    case MML_STATUS_FONT_UNAVAILABLE:
      throw FontUnavailable();
    case MML_STATUS_PARSER_UNAVAILABLE:
      throw ParserUnavailable(detail);
    default:
      throw InternalError();
  }
}

/// The exception for what the core answered, which frees `detail`.
[[noreturn]] inline void fail(MMLStatus status, MMLText *detail) {
  const std::string reason = detail ? to_string(mml_text_string(detail)) : std::string();
  mml_text_free(detail);
  fail(status, reason);
}

struct TreeDeleter {
  void operator()(MMLTree *tree) const noexcept { mml_tree_free(tree); }
};
using TreeHandle = std::unique_ptr<MMLTree, TreeDeleter>;

/// The bound on what is handed over that kept `tree` from having all that matters: it is not laid out.
inline std::optional<Limit> exceeded(const TreeHandle &tree) { return limit_named(to_string(mml_tree_exceeded(tree.get()))); }

/// Hands `root` over to the core: an `MMLTree` holds what the core draws and reads of it, within the
/// core's bounds on what is handed over. The core says of each element whether it has a use for it and
/// for its children, so a tree with one element under many parents costs no more than those bounds. It
/// walks without recursing, for a tree deeper than the calling thread has stack for. With `keeps_places`
/// its elements keep their places in document order in `root`, those that the core has no use for counted
/// too, up to the core's bound on them.
inline TreeHandle hand(const Node &root, bool keeps_places = false) {
  TreeHandle tree(mml_tree_new());
  if (!tree) throw InternalError();
  if (keeps_places) mml_tree_keep_places(tree.get());
  // Has the core count the children of `node` from `first` on, which are not offered, and all in them.
  const auto pass_over = [&tree, keeps_places](const Node &node, std::size_t first) {
    if (!keeps_places || first >= node.children.size()) return;
    std::vector<std::pair<const Node *, std::size_t>> pending{{&node, first}};
    while (!pending.empty()) {
      auto &[parent, next] = pending.back();
      if (next >= parent->children.size()) {
        pending.pop_back();
        continue;
      }
      const Node &child = parent->children[next++];
      if (!mml_tree_pass_over(tree.get(), 1)) return;
      if (!child.children.empty()) pending.push_back({&child, 0});
    }
  };
  // Whether the core now has `node` open, with what it has apart from its children.
  const auto open = [&tree, &pass_over](const Node &node) {
    if (!mml_tree_open(tree.get(), view(node.name))) {
      pass_over(node, 0);
      return false;
    }
    for (const auto &[name, value] : node.attributes) mml_tree_set_attribute(tree.get(), view(name), view(value));
    if (!node.text.empty()) mml_tree_set_text(tree.get(), view(node.text));
    if (node.token_text_offset) {
      const std::uint64_t most = static_cast<std::uint64_t>((std::numeric_limits<std::int64_t>::max)());
      mml_tree_set_token_text_offset(tree.get(), static_cast<std::int64_t>((std::min<std::uint64_t>)(*node.token_text_offset, most)));
    }
    return true;
  };
  // The elements that are open, each with how many of its children were offered.
  std::vector<std::pair<const Node *, std::size_t>> frames;
  if (open(root)) frames.push_back({&root, 0});
  while (!frames.empty()) {
    const Node *last = frames.back().first;
    if (frames.back().second < last->children.size() && mml_tree_wants_child(tree.get())) {
      const Node &child = last->children[frames.back().second++];
      if (open(child)) frames.push_back({&child, 0});
    } else {
      pass_over(*last, frames.back().second);
      mml_tree_close(tree.get());
      frames.pop_back();
    }
  }
  return tree;
}

/// Reads a tree that the parser made, whose depth it bounds.
inline void convert(const MMLNode *from, Node &to) {
  to.name = to_string(mml_node_name(from));
  to.text = to_string(mml_node_text(from));
  const std::int64_t offset = mml_node_token_text_offset(from);
  if (offset >= 0) to.token_text_offset = static_cast<std::size_t>(offset);
  struct Visit {
    Node *node;
    bool is_failed;
  } visit{&to, false};
  mml_node_each_attribute(from, &visit, [](void *context, MMLString key, MMLString value) {
    auto *self = static_cast<Visit *>(context);
    try {
      self->node->attributes[to_string(key)] = to_string(value);
    } catch (...) {
      self->is_failed = true;
    }
  });
  if (visit.is_failed) throw std::bad_alloc();
  const std::size_t count = mml_node_child_count(from);
  to.children.resize(count);
  for (std::size_t index = 0; index < count; index++) convert(mml_node_child(from, index), to.children[index]);
}

// MARK: Fonts

struct FontsDeleter {
  void operator()(MMLWFonts *fonts) const noexcept { mmlw_fonts_free(fonts); }
};
/// A reference to the fonts a formula is laid out and drawn with.
using FontsHandle = std::unique_ptr<MMLWFonts, FontsDeleter>;

/// The fonts that `style` names, which the library keeps for the next layout.
/// @throws FontUnavailable if the font cannot be read.
inline FontsHandle fonts_of(const Style &style) {
  std::vector<MMLVariation> variations;
  for (const auto &[tag, value] : style.font_variations) variations.push_back(MMLVariation{tag, static_cast<double>(value)});
  FontsHandle fonts(style.font_file.empty() ? mmlw_fonts_new(view(style.font_name), variations.data(), variations.size())
                                            : mmlw_fonts_new_from_file(view(style.font_file), style.font_face_index, variations.data(), variations.size()));
  if (!fonts) throw FontUnavailable();
  return fonts;
}

}  // namespace detail

inline Node Node::parse(std::string_view xml) { return parse_input(xml, false); }
inline Node Node::parse_latex(std::string_view latex) { return parse_input(latex, true); }
inline Node Node::parse_input(std::string_view xml, bool latex) {
  detail::check_library();
  static const std::uint8_t none = 0;
  const std::uint8_t *data = xml.empty() ? &none : reinterpret_cast<const std::uint8_t *>(xml.data());
  MMLNode *parsed = nullptr;
  MMLText *message = nullptr;
  const MMLStatus status = latex ? mml_node_parse_latex(data, xml.size(), &parsed, &message) : mmlw_node_parse(data, xml.size(), &parsed, &message);
  if (!parsed) detail::fail(status, message);
  mml_text_free(message);
  detail::NodeHandle owner(parsed);
  Node root;
  detail::convert(parsed, root);
  return root;
}

// MARK: Source

/// A formula parsed from its markup, with where in the markup each element and each character of its text is.
/// `Layout` lays out `node()`. With `Style::links`, the layout names an element by its place in document
/// order, and a source has the markup of that element. A copy shares what the original has, and any thread
/// may use it.
///
/// Places are in bytes of UTF-8 from the start of the markup. A document in another encoding has the places
/// that it would have in UTF-8, and none counts a byte order mark.
class Source {
 public:
  /// Parses a MathML document or fragment, as `Node::parse` does.
  /// @throws SourceError
  static Source parse(std::string_view xml) { return Source(xml, false); }

  /// Parses UTF-8 LaTeX math, as `Node::parse_latex` does.
  /// @throws SourceError
  static Source parse_latex(std::string_view latex) { return Source(latex, true); }

  /// The formula. A tree that a program changes has no longer the places that the source knows.
  const Node &node() const noexcept { return *node_; }

  /// The markup of the element at `index` in document order, where the root is 0: in MathML from its start
  /// tag through its end tag, and in LaTeX what the element was made from. For an element that the parser
  /// adds and nothing is written for, it is empty and at the place where the element belongs. None when
  /// there is no such element.
  std::optional<TextRange> element_range(std::size_t index) const {
    MMLRange range{};
    if (!mml_source_element(source_.get(), index, &range)) return std::nullopt;
    return TextRange{range.start, range.end};
  }

  /// The markup of a part of the text of the element at `index`, such as `Layout::Link::text`. A character
  /// that an entity, a character reference or a LaTeX command stands for has all of it. None for an
  /// element without text, and when there is no such element.
  std::optional<TextRange> text_range(std::size_t index, TextRange text) const {
    MMLRange range{};
    if (!mml_source_text(source_.get(), index, text.start, text.end, &range)) return std::nullopt;
    return TextRange{range.start, range.end};
  }

 private:
  Source(std::string_view markup, bool latex) {
    detail::check_library();
    static const std::uint8_t none = 0;
    const std::uint8_t *data = markup.empty() ? &none : reinterpret_cast<const std::uint8_t *>(markup.data());
    MMLNode *parsed = nullptr;
    MMLSource *source = nullptr;
    MMLText *message = nullptr;
    std::int64_t offset = -1;
    const MMLStatus status = latex ? mml_node_parse_latex_with_source(data, markup.size(), false, &parsed, &source, &offset, &message)
                                   : mmlw_node_parse_with_source(data, markup.size(), false, &parsed, &source, &offset, &message);
    const detail::NodeHandle owner(parsed);
    source_ = std::shared_ptr<const MMLSource>(source, [](const MMLSource *made) { mml_source_free(const_cast<MMLSource *>(made)); });
    if (!parsed) {
      const std::optional<std::size_t> place = offset >= 0 ? std::optional<std::size_t>(static_cast<std::size_t>(offset)) : std::nullopt;
      try {
        detail::fail(status, message);
      } catch (const LayoutError &error) {
        throw SourceError(std::current_exception(), error.what(), place);
      }
    }
    mml_text_free(message);
    auto root = std::make_shared<Node>();
    detail::convert(parsed, *root);
    node_ = std::move(root);
  }

  std::shared_ptr<const Node> node_;
  std::shared_ptr<const MMLSource> source_;
};

// MARK: Layout

/// A laid-out formula. Immutable and thread-safe: lay out off the main thread, draw anywhere. A copy is
/// cheap and shares what the original has: the core's layout and the fonts, which draw in the native
/// library.
///
/// It is one row unless the markup forces a line break or a host width or `math maxwidth` requires one.
/// Its box covers everything it draws, and each row's box everything that row draws, as laid out.
/// Direct2D may move a glyph onto its pixel grid and smooths its edges, so a host that clips to a box
/// leaves the margin around it that doc/user-guide.md#contracts gives.
///
/// Lengths are in the units of the style's font size, and y grows downward, as in Direct2D.
/// doc/user-guide.md#contracts compares this with the other bindings, and has lifetimes and errors.
class Layout {
 public:
  /// Where a row draws an element with an `id` or an `href`, or with `Style::links` any element.
  struct Element {
    /// The element's `id`; none when it has none, or an empty one.
    std::optional<std::string> id;

    /// The element's `href`, as the markup has it (`xlink:href` is read as `href`); none when it has
    /// none, or an empty one.
    std::optional<std::string> href;

    /// The element's box from the left end of its row's baseline, as a row is from the layout's: the
    /// box it was laid out in, made larger to cover what it draws.
    Rect frame;

    /// The element's place in document order, where the root is 0 and every element of the tree counts;
    /// none without `Style::links`. `Source::element_range` has its markup.
    std::optional<std::size_t> index;
  };

  /// What a glyph, a rule or another thing that a row draws is drawn for.
  struct Link {
    /// The element that draws it, by its place in document order, as `Element::index` is: the `mfrac` for
    /// a fraction bar, the `msqrt` for a radical sign.
    std::size_t element;

    /// The part of the element's `text` that it draws, in bytes of UTF-8. None for what draws no text,
    /// such as a rule, a radical sign and the quotation marks of an `ms`, and with `Links::elements`.
    std::optional<TextRange> text;

    /// Its box from the left end of its row's baseline: for a glyph, its ink.
    Rect frame;
  };

  /// One line of a formula.
  struct Row {
    /// The left end of this row's baseline, from the layout's baseline origin.
    float origin_x;

    /// The same, downward: positive for a row below the first.
    float origin_y;

    /// The row's own box: `width` wide, `ascent` above and `descent` below its baseline.
    float width;
    float ascent;
    float descent;

    /// Where the row draws the marked elements, those with an `id` or an `href`, in document order:
    /// what a host needs to follow a click on a link (MathML 3, 6.4.4), or to put an assistive
    /// technology's cursor round a part of the formula. An element has a place on each line it is on:
    /// on each row it breaks over, and on each line of a part that wraps, as a numerator or a table
    /// cell may. An operator that is repeated where a line breaks (`linebreakstyle="duplicate"`) has
    /// both of its places. An element that the row does not draw has none: one on another row, in an
    /// `mphantom`, not the selected child of its `maction`, or a space without a background.
    ///
    /// With `Style::links`, every element has its places, with an `id` or without, and one that has a box
    /// and draws nothing, such as an `mspace` or an `mphantom`, has that box.
    std::vector<Element> elements;

    /// What each thing that the row draws is drawn for, in the order in which it is drawn: empty unless
    /// `Style::links` asks for it.
    std::vector<Link> links;
  };

  /// An element at a point of a layout, or near it: see `elements_at`.
  struct FoundElement {
    /// Which of the layout's `rows` has the box that was found.
    std::size_t row;

    /// The element, with that box: its `frame` is from the left end of that row's baseline.
    Element element;

    /// How far the point is from the box: 0 in it and on its edges.
    float distance;
  };

  /// Lays out `root`, usually a `math` element (whose `display="block"` also selects display style).
  /// @throws Unsupported for elements outside presentation MathML's common subset.
  /// @throws LimitExceeded, InvalidMarkup
  ///
  /// Rows are no wider than `maximum_width`, and the first no wider than `first_row_maximum_width`:
  /// the space left on the text line where an inline formula starts. Lines break where the markup forces
  /// them (`linebreak="newline"`, whatever the width) and otherwise at operators, at relations sooner
  /// than sums and at sums sooner than products (MathML 3, 3.1.7). Only a unit that cannot break makes a
  /// row wider: see `widest_unbreakable_width`. A top-level `math`'s valid `maxwidth` can further narrow
  /// either host width, never enlarge it. Percentages and unitless multiples use the finite host
  /// `maximum_width` as reference; absolute and font-relative lengths also work with an unbounded host.
  Layout(const Node &root, const Style &style, float maximum_width = std::numeric_limits<float>::infinity(),
         std::optional<float> first_row_maximum_width = std::nullopt) {
    detail::check_library();
    // A font that the core cannot read is as one that is not there.
    detail::FontsHandle fonts = detail::fonts_of(style);
    const detail::TreeHandle tree = detail::hand(root, style.links != Links::off);
    if (const std::optional<Limit> limit = detail::exceeded(tree)) throw LimitExceeded(*limit);
    auto state = std::make_shared<State>();
    state->fonts = std::move(fonts);
    if (style.image_provider) {
      const std::size_t sources = mml_tree_source_count(tree.get());
      for (std::size_t index = 0; index < sources; index++) {
        const std::string source = detail::to_string(mml_tree_source(tree.get(), index));
        if (std::optional<Image> image = style.image_provider(source)) state->images.push_back({source, std::move(*image)});
      }
    }
    std::vector<MMLImage> placed;
    for (const auto &[source, image] : state->images) {
      MMLImage entry = mml_image(detail::view(source), image.logical_size().width, image.logical_size().height);
      entry.stretch = !image.stretch() ? MML_STRETCH_NONE : *image.stretch() == ImageStretch::horizontal ? MML_STRETCH_HORIZONTAL : MML_STRETCH_VERTICAL;
      entry.italic_correction = image.italic_correction() ? static_cast<double>(*image.italic_correction()) : std::nan("");
      entry.top_accent_attachment = image.top_accent_attachment() ? static_cast<double>(*image.top_accent_attachment()) : std::nan("");
      placed.push_back(entry);
    }

    MMLStyle native = mml_style(static_cast<double>(style.font_size));
    native.color = MMLColor{style.color.red, style.color.green, style.color.blue, style.color.alpha};
    native.display = style.is_display;
    native.script_forms = true;
    native.device_scale = style.math_device_scale ? static_cast<double>(*style.math_device_scale) : 0.0;
    native.images = placed.data();
    native.image_count = placed.size();
    native.links = static_cast<std::uint32_t>(style.links);
    native.locale = detail::view(style.locale);

    MMLText *message = nullptr;
    const MMLStatus status = mml_layout_new(mml_tree_node(tree.get()), mmlw_fonts_core(state->fonts.get()), &native, static_cast<double>(maximum_width),
                                            first_row_maximum_width ? static_cast<double>(*first_row_maximum_width) : std::nan(""),
                                            &state->layout, &message);
    if (!state->layout) detail::fail(status, message);
    mml_text_free(message);
    state->boxes = mml_layout_element_boxes(state->layout);

    const MMLMetrics metrics = mml_layout_metrics(state->layout);
    width_ = static_cast<float>(metrics.width);
    ascent_ = static_cast<float>(metrics.ascent);
    descent_ = static_cast<float>(metrics.descent);
    axis_height_ = static_cast<float>(metrics.axis_height);
    widest_unbreakable_width_ = static_cast<float>(metrics.widest_unbreakable_width);
    const std::size_t count = mml_layout_row_count(state->layout);
    for (std::size_t index = 0; index < count; index++) {
      const MMLRow row = mml_layout_row(state->layout, index);
      rows_.push_back(Row{static_cast<float>(row.origin.x), static_cast<float>(-row.origin.y), static_cast<float>(row.width),
                          static_cast<float>(row.ascent), static_cast<float>(row.descent), {}, {}});
      std::size_t marked = 0;
      const MMLElement *elements = mml_layout_elements(state->layout, index, &marked);
      // The core has an empty text for an attribute the element does not have, and its y is up.
      const auto text = [](MMLString value) { return value.length ? std::optional<std::string>(detail::to_string(value)) : std::nullopt; };
      for (std::size_t element = 0; element < marked; element++) {
        const std::int64_t place = elements[element].index;
        rows_.back().elements.push_back(Element{text(elements[element].id), text(elements[element].href), box(elements[element].frame),
                                                place >= 0 ? std::optional<std::size_t>(static_cast<std::size_t>(place)) : std::nullopt});
      }
      std::size_t linked = 0;
      const MMLLink *links = mml_layout_links(state->layout, index, &linked);
      rows_.back().links.reserve(linked);
      for (std::size_t link = 0; link < linked; link++) {
        const MMLLink &made = links[link];
        rows_.back().links.push_back(
            Link{made.element, made.has_text ? std::optional<TextRange>(TextRange{made.text.start, made.text.end}) : std::nullopt, box(made.frame)});
      }
    }
    for (const auto &[source, image] : state->images) {
      MMLWPicture picture{};
      picture.source = detail::view(source);
      picture.pixels = image.pixels()->data();
      picture.width = image.width();
      picture.height = image.height();
      picture.stride = image.stride();
      picture.is_mask = image.is_mask();
      state->pictures.push_back(picture);
    }
    state_ = std::move(state);
  }

  /// Lets go of the fonts that the library keeps for the next layout: the 16 math fonts that were used last, and
  /// the fonts they fell back to. A layout keeps its own until its last copy is gone. The next layout finds and
  /// reads its font again, so call this after a font file has changed or a font was installed, or to free the
  /// memory. The process has one such cache, which the C# package shares. Any thread may call this, also while
  /// others lay out.
  static void empty_font_cache() {
    detail::check_library();
    mmlw_fonts_empty_cache();
  }

  /// The width of the formula.
  float width() const noexcept { return width_; }

  /// Its height above the first row's baseline.
  float ascent() const noexcept { return ascent_; }

  /// Its height below the first row's baseline, down through the last row.
  float descent() const noexcept { return descent_; }

  /// How far the math axis is above the baseline, at the style's font size (the MATH table's AxisHeight).
  float axis_height() const noexcept { return axis_height_; }

  /// The width of the widest unit that cannot break: the narrowest `maximum_width` at which no row
  /// overflows. When it is more than the `maximum_width` given, a row is wider than that, and a host
  /// scales the formula. Tables, fractions, radicals and enclosures count as they were laid out:
  /// wrapped as far as the width given asked, and where a row overflows all the same, as far as they go,
  /// so that a formula laid out again at this width fits it. A smaller authored `maxwidth` must also be
  /// removed or enlarged for that retry; this report does not override it.
  float widest_unbreakable_width() const noexcept { return widest_unbreakable_width_; }

  /// The lines of the formula, top to bottom. The reference is valid while this layout owns it; a
  /// copied Row retains its metrics independently. One, unless the markup forces a break or a host width or
  /// `math maxwidth` requires one.
  const std::vector<Row> &rows() const noexcept { return rows_; }

  /// The elements whose boxes are no farther than `distance` from the point (`x`, `y`), in a drawing whose
  /// first row's baseline starts at (`origin_x`, `origin_y`): the `x` and the `y` that `draw` takes. A finger
  /// needs a `distance`, as a script is smaller than it.
  ///
  /// The closest is first. Of those that are as close, the one that comes later in the document is first,
  /// so that an element is before those that hold it. For the link to follow, take the first with an
  /// `href`. An element with several boxes, as one that breaks over rows has, is there once, with its
  /// closest.
  ///
  /// These are the elements of `rows()`: those with an `id` or an `href`, or with `Style::links` every one.
  /// Nothing is found for a point that is not finite, and for a `distance` that is negative or not a number.
  /// An infinite `distance` finds them all. See doc/user-guide.md#elements-at-a-point.
  std::vector<FoundElement> elements_at(float x, float y, float distance = 0, float origin_x = 0, float origin_y = 0) const {
    std::size_t count = 0;
    for (const Row &row : rows_) count += row.elements.size();
    std::vector<MMLFoundElement> places(count);
    // The core's y is up.
    const MMLPoint point{static_cast<double>(x) - static_cast<double>(origin_x), static_cast<double>(origin_y) - static_cast<double>(y)};
    places.resize((std::min)(count, mml_element_boxes_at(state_->boxes, point, static_cast<double>(distance), places.data(), count)));
    std::vector<FoundElement> found;
    found.reserve(places.size());
    for (const MMLFoundElement &place : places) {
      found.push_back(FoundElement{place.row, rows_[place.row].elements[place.place], static_cast<float>(place.distance)});
    }
    return found;
  }

  /// Insertion line relative to the first baseline, y down. Offsets count UTF-8 bytes.
  struct Caret {
    std::size_t element;
    std::size_t offset;
    std::size_t row;
    Rect line;
  };

  /// In reading order with character links.
  std::vector<Caret> carets() const {
    std::vector<MMLCaret> stops(mml_carets(state_->boxes, nullptr, 0));
    mml_carets(state_->boxes, stops.data(), stops.size());
    std::vector<Caret> result;
    result.reserve(stops.size());
    for (const auto &stop : stops) result.push_back({stop.element, stop.offset, stop.row, box(stop.line)});
    return result;
  }

  /// The nearest index, with a physical side preference at ties.
  std::optional<std::size_t> nearest_caret(float x, float y, bool prefer_right = false, float origin_x = 0, float origin_y = 0) const {
    const MMLPoint point{static_cast<double>(x) - origin_x, static_cast<double>(origin_y) - y};
    const auto index = mml_nearest_caret(state_->boxes, point, prefer_right);
    if (index == SIZE_MAX) return std::nullopt;
    return index;
  }

  /// Highlight rectangles between two caret indices, relative to the first baseline.
  std::vector<Rect> selection_rects(std::size_t anchor, std::size_t focus) const {
    std::vector<MMLRect> boxes(mml_selection_rects(state_->boxes, anchor, focus, nullptr, 0));
    mml_selection_rects(state_->boxes, anchor, focus, boxes.data(), boxes.size());
    std::vector<Rect> result;
    result.reserve(boxes.size());
    for (const auto &frame : boxes) result.push_back(box(frame));
    return result;
  }

  /// Draws every row at its origin from (`x`, `y`), the left end of the first row's baseline unless
  /// that row is indented, into `target`, between its BeginDraw and EndDraw. One thread draws to a
  /// target at a time. The target's transform and other state are as they were afterward.
  /// @throws std::system_error with the HRESULT that Direct2D or DirectWrite failed with, `E_INVALIDARG` for a
  /// null `target`, and `E_NOINTERFACE` for a COM object that is no render target.
  void draw(ID2D1RenderTarget *target, float x, float y) const {
    check(mmlw_layout_draw(state_->layout, state_->fonts.get(), target, x, y, state_->pictures.data(), state_->pictures.size()));
  }

  /// Draws the row at `index` alone: what a host does to put an inline formula's rows on consecutive
  /// text lines. The row's baseline starts at (`x`, `y`).
  void draw_row(std::size_t index, ID2D1RenderTarget *target, float x, float y) const {
    if (index >= rows_.size()) throw std::out_of_range("no such row");
    check(mmlw_layout_draw_row(state_->layout, state_->fonts.get(), index, target, x, y, state_->pictures.data(),
                               state_->pictures.size()));
  }

  /// Draws the formula into a new buffer for a host without a render target: `height` rows of `width`
  /// pixels from the top, four bytes each, blue, green, red and alpha, with the colors multiplied by the
  /// alpha. The first row's baseline starts at (`x`, `y`) in the layout's units, of which each is `scale`
  /// pixels, over `background`.
  /// @throws std::system_error as `draw` does.
  std::vector<std::uint8_t> render(std::uint32_t pixel_width, std::uint32_t pixel_height, float x, float y, float scale,
                                   Color background) const {
    std::vector<std::uint8_t> pixels(std::size_t{pixel_width} * pixel_height * 4);
    if (pixels.empty()) return pixels;
    check(mmlw_layout_render(state_->layout, state_->fonts.get(), pixel_width, pixel_height, x, y, scale,
                             MMLColor{background.red, background.green, background.blue, background.alpha}, state_->pictures.data(),
                             state_->pictures.size(), pixels.data()));
    return pixels;
  }

 private:
  static Rect box(const MMLRect &frame) {
    return Rect{static_cast<float>(frame.x), static_cast<float>(-(frame.y + frame.height)),
                static_cast<float>(frame.width), static_cast<float>(frame.height)};
  }

  struct State {
    ~State() {
      mml_element_boxes_free(boxes);
      mml_layout_free(layout);
    }

    // The fonts are in use until the layout is freed.
    detail::FontsHandle fonts;
    MMLLayout *layout = nullptr;
    MMLElementBoxes *boxes = nullptr;
    std::vector<std::pair<std::string, Image>> images;
    std::vector<MMLWPicture> pictures;
  };

  static void check(std::int32_t result) {
    if (result < 0) throw std::system_error(result, std::system_category());
  }

  float width_ = 0;
  float ascent_ = 0;
  float descent_ = 0;
  float axis_height_ = 0;
  float widest_unbreakable_width_ = 0;
  std::vector<Row> rows_;
  std::shared_ptr<const State> state_;
};

// MARK: Speech

/// A spoken reading of a formula and the language it is written in.
struct Reading {
  std::string text;

  /// Actual selected BCP 47 vocabulary tag, including a supported region, script or variant.
  /// Unsupported locales use the base language or a whole-reading English fallback ("en"). Literal
  /// author text may use a different language; it is never translated.
  std::string language;

  /// The bound on untrusted input that the formula is past, the first that was met, when the reading leaves
  /// out some of it. None for a reading of the whole formula.
  std::optional<Limit> exceeded_limit;

  bool operator==(const Reading &other) const {
    return text == other.text && language == other.language && exceeded_limit == other.exceeded_limit;
  }
  bool operator!=(const Reading &other) const { return !(*this == other); }
};

/// The four corners of an `mmultiscripts` base, independent of reading order.
enum class ScriptPosition {
  right_subscript = MML_SCRIPT_POSITION_RIGHT_SUBSCRIPT,
  right_superscript = MML_SCRIPT_POSITION_RIGHT_SUPERSCRIPT,
  left_subscript = MML_SCRIPT_POSITION_LEFT_SUBSCRIPT,
  left_superscript = MML_SCRIPT_POSITION_LEFT_SUPERSCRIPT,
};

/// The phrases a vocabulary composes: the parts that each is given, already read, then what `number`
/// and `flag` are. They are zero and false for the others. A part is empty where the formula leaves it
/// out or the bounds do.
///
/// - `join`: any number of parts to join, such as a row's. Leave empty ones out.
/// - `accent`: the accent's word and its base. `flag`: the word goes before the base.
/// - `column`: `number` is the column, which may be negative.
/// - `alignment`: the alignment's word. `number`: which it is, from 0 for `Word::alignment_left`.
/// - `ordinal_root`: the radicand and the index's ordinal.
/// - `fraction`: the numerator and the denominator. `flag`: both are single tokens.
/// - `primed`: the base. `number`: how many primes.
/// - `power`: the base and the exponent. `flag`: the exponent is a single token.
/// - `subscripted`: the base and the script.
/// - `square_root`: the radicand. `flag`: it is more than a single token, so say where it ends.
/// - `root`: the radicand and the index.
/// - `under`, `over`: the base and the script.
/// - `limits`: the base, the lower limit and the upper limit.
/// - `script`: the script. `number`: a `ScriptPosition`. `flag`: it is a single token.
/// - `table`: `number` is how many rows.
/// - `row`: `number` is which row of a table or stack, from 1.
/// - `stack`: `number` is how many rows of digits.
/// - `carries`: the carries or borrows over a row, joined. `crossed_out`: the carry.
/// - `long_division`: `number` is how many rows of working.
///
/// A vocabulary need not have the rest. Where it returns an empty text for one, the reading says it in the
/// vocabulary's other phrases:
///
/// - `equation_line`: `number` is which line of several equations, from 1. If empty, `row` is read.
/// - `label`: the label of an equation, without the parentheses around it. If empty, the label alone is read.
/// - `binomial`: the upper and the lower part of a binomial coefficient. `flag`: both are single tokens, and
///   nothing follows that could be heard as part of them. If empty, a `fraction` in parentheses is read.
/// - `above`: the upper and the lower part of a stack without a line or parentheses. `flag`: as for `binomial`.
///   If empty, a `fraction` is read.
/// - `struck`: what is struck out. `flag`: it is a single token, and nothing follows that could be heard as part
///   of it. If empty, the content alone is read.
/// - `boxed`: what has a box around it. `flag`: as for `struck`. If empty, the content alone is read.
/// - `cases`: the cases of a definition by cases, joined, each after its `case_line`, without the brace before
///   them. `number` is how many. `flag`: nothing follows them in the formula. If empty, a `table` after the brace
///   is read.
/// - `case_line`: `number` is which case, from 1. If empty, `row` is read.
/// - `conditions`: two or more conditions under an operator, with a comma between each. If empty, they are read
///   alone.
/// - `quantity`: a base of more than one part that a brace, or what is over or under it, belongs to. If empty,
///   the base alone is read.
/// - `with_above`, `with_below`: the base and the script over or under it, which is neither a limit nor an accent.
///   If empty, `over` or `under` is read.
enum class Phrase {
    join = MML_PHRASE_JOIN,
    accent = MML_PHRASE_ACCENT,
    column = MML_PHRASE_COLUMN,
    alignment = MML_PHRASE_ALIGNMENT,
    ordinal_root = MML_PHRASE_ORDINAL_ROOT,
    fraction = MML_PHRASE_FRACTION,
    squared = MML_PHRASE_SQUARED,
    cubed = MML_PHRASE_CUBED,
    primed = MML_PHRASE_PRIMED,
    power = MML_PHRASE_POWER,
    subscripted = MML_PHRASE_SUBSCRIPTED,
    square_root = MML_PHRASE_SQUARE_ROOT,
    cube_root = MML_PHRASE_CUBE_ROOT,
    root = MML_PHRASE_ROOT,
    under = MML_PHRASE_UNDER,
    over = MML_PHRASE_OVER,
    limits = MML_PHRASE_LIMITS,
    script = MML_PHRASE_SCRIPT,
    table = MML_PHRASE_TABLE,
    row = MML_PHRASE_ROW,
    stack = MML_PHRASE_STACK,
    carries = MML_PHRASE_CARRIES,
    crossed_out = MML_PHRASE_CROSSED_OUT,
    long_division = MML_PHRASE_LONG_DIVISION,
    divisor = MML_PHRASE_DIVISOR,
    dividend = MML_PHRASE_DIVIDEND,
    result = MML_PHRASE_RESULT,
    equation_line = MML_PHRASE_EQUATION_LINE,
    label = MML_PHRASE_LABEL,
    binomial = MML_PHRASE_BINOMIAL,
    above = MML_PHRASE_ABOVE,
    struck = MML_PHRASE_STRUCK,
    boxed = MML_PHRASE_BOXED,
    cases = MML_PHRASE_CASES,
    case_line = MML_PHRASE_CASE_LINE,
    conditions = MML_PHRASE_CONDITIONS,
    quantity = MML_PHRASE_QUANTITY,
    with_above = MML_PHRASE_WITH_ABOVE,
    with_below = MML_PHRASE_WITH_BELOW,
};

/// The words a vocabulary has one by one.
enum class Word {
    plus = MML_WORD_PLUS,
    minus = MML_WORD_MINUS,
    plus_or_minus = MML_WORD_PLUS_OR_MINUS,
    minus_or_plus = MML_WORD_MINUS_OR_PLUS,
    times = MML_WORD_TIMES,
    divided_by = MML_WORD_DIVIDED_BY,
    slash = MML_WORD_SLASH,
    equals = MML_WORD_EQUALS,
    not_equal = MML_WORD_NOT_EQUAL,
    less = MML_WORD_LESS,
    greater = MML_WORD_GREATER,
    less_or_equal = MML_WORD_LESS_OR_EQUAL,
    greater_or_equal = MML_WORD_GREATER_OR_EQUAL,
    approximately = MML_WORD_APPROXIMATELY,
    equivalent = MML_WORD_EQUIVALENT,
    similar = MML_WORD_SIMILAR,
    proportional = MML_WORD_PROPORTIONAL,
    right_arrow = MML_WORD_RIGHT_ARROW,
    left_arrow = MML_WORD_LEFT_ARROW,
    implies = MML_WORD_IMPLIES,
    if_and_only_if = MML_WORD_IF_AND_ONLY_IF,
    element = MML_WORD_ELEMENT,
    not_element = MML_WORD_NOT_ELEMENT,
    subset = MML_WORD_SUBSET,
    subset_or_equal = MML_WORD_SUBSET_OR_EQUAL,
    set_union = MML_WORD_UNION,
    intersection = MML_WORD_INTERSECTION,
    sum = MML_WORD_SUM,
    product = MML_WORD_PRODUCT,
    integral = MML_WORD_INTEGRAL,
    contour_integral = MML_WORD_CONTOUR_INTEGRAL,
    partial = MML_WORD_PARTIAL,
    nabla = MML_WORD_NABLA,
    square_root = MML_WORD_SQUARE_ROOT,
    prime = MML_WORD_PRIME,
    double_prime = MML_WORD_DOUBLE_PRIME,
    factorial = MML_WORD_FACTORIAL,
    percent = MML_WORD_PERCENT,
    degrees = MML_WORD_DEGREES,
    infinity = MML_WORD_INFINITY,
    open_paren = MML_WORD_OPEN_PAREN,
    close_paren = MML_WORD_CLOSE_PAREN,
    open_bracket = MML_WORD_OPEN_BRACKET,
    close_bracket = MML_WORD_CLOSE_BRACKET,
    open_brace = MML_WORD_OPEN_BRACE,
    close_brace = MML_WORD_CLOSE_BRACE,
    vertical_bar = MML_WORD_VERTICAL_BAR,
    double_vertical_bar = MML_WORD_DOUBLE_VERTICAL_BAR,
    open_angle = MML_WORD_OPEN_ANGLE,
    close_angle = MML_WORD_CLOSE_ANGLE,
    ellipsis = MML_WORD_ELLIPSIS,
    for_all = MML_WORD_FOR_ALL,
    exists = MML_WORD_EXISTS,
    logical_not = MML_WORD_NOT,
    logical_and = MML_WORD_AND,
    logical_or = MML_WORD_OR,
    accent_hat = MML_WORD_ACCENT_HAT,
    accent_tilde = MML_WORD_ACCENT_TILDE,
    accent_bar = MML_WORD_ACCENT_BAR,
    accent_underbar = MML_WORD_ACCENT_UNDERBAR,
    accent_dot = MML_WORD_ACCENT_DOT,
    accent_double_dot = MML_WORD_ACCENT_DOUBLE_DOT,
    accent_vector = MML_WORD_ACCENT_VECTOR,
    accent_check = MML_WORD_ACCENT_CHECK,
    accent_breve = MML_WORD_ACCENT_BREVE,
    accent_overbrace = MML_WORD_ACCENT_OVERBRACE,
    accent_underbrace = MML_WORD_ACCENT_UNDERBRACE,
    digit0 = MML_WORD_DIGIT0,
    digit1 = MML_WORD_DIGIT1,
    digit2 = MML_WORD_DIGIT2,
    digit3 = MML_WORD_DIGIT3,
    digit4 = MML_WORD_DIGIT4,
    digit5 = MML_WORD_DIGIT5,
    digit6 = MML_WORD_DIGIT6,
    digit7 = MML_WORD_DIGIT7,
    digit8 = MML_WORD_DIGIT8,
    digit9 = MML_WORD_DIGIT9,
    point = MML_WORD_POINT,
    comma = MML_WORD_COMMA,
    space = MML_WORD_SPACE,
    colon = MML_WORD_COLON,
    semicolon = MML_WORD_SEMICOLON,
    column = MML_WORD_COLUMN,
    alignment = MML_WORD_ALIGNMENT,
    full_width = MML_WORD_FULL_WIDTH,
    carries_or_borrows = MML_WORD_CARRIES_OR_BORROWS,
    alignment_left = MML_WORD_ALIGNMENT_LEFT,
    alignment_center = MML_WORD_ALIGNMENT_CENTER,
    alignment_right = MML_WORD_ALIGNMENT_RIGHT,
    alignment_decimal_point = MML_WORD_ALIGNMENT_DECIMAL_POINT,
    location_west = MML_WORD_LOCATION_WEST,
    location_north_west = MML_WORD_LOCATION_NORTH_WEST,
    location_north = MML_WORD_LOCATION_NORTH,
    location_north_east = MML_WORD_LOCATION_NORTH_EAST,
    location_east = MML_WORD_LOCATION_EAST,
    location_south_east = MML_WORD_LOCATION_SOUTH_EAST,
    location_south = MML_WORD_LOCATION_SOUTH,
    location_south_west = MML_WORD_LOCATION_SOUTH_WEST,
    strike_upward_diagonal = MML_WORD_STRIKE_UPWARD_DIAGONAL,
    strike_downward_diagonal = MML_WORD_STRIKE_DOWNWARD_DIAGONAL,
    strike_vertical = MML_WORD_STRIKE_VERTICAL,
    strike_horizontal = MML_WORD_STRIKE_HORIZONTAL,
    frame_left_top = MML_WORD_FRAME_LEFT_TOP,
    frame_stacked_right_right = MML_WORD_FRAME_STACKED_RIGHT_RIGHT,
    frame_medium_stacked_right_right = MML_WORD_FRAME_MEDIUM_STACKED_RIGHT_RIGHT,
    frame_short_stacked_right_right = MML_WORD_FRAME_SHORT_STACKED_RIGHT_RIGHT,
    frame_right_top = MML_WORD_FRAME_RIGHT_TOP,
    frame_left_slash_right = MML_WORD_FRAME_LEFT_SLASH_RIGHT,
    frame_left_paren_right = MML_WORD_FRAME_LEFT_PAREN_RIGHT,
    frame_colon_right_equals_right = MML_WORD_FRAME_COLON_RIGHT_EQUALS_RIGHT,
    frame_stacked_left_left = MML_WORD_FRAME_STACKED_LEFT_LEFT,
    frame_stacked_left_line_top = MML_WORD_FRAME_STACKED_LEFT_LINE_TOP,
    end_stack = MML_WORD_END_STACK,
    line = MML_WORD_LINE,
    blank = MML_WORD_BLANK,
    end_long_division = MML_WORD_END_LONG_DIVISION,
    // More symbols. A vocabulary may leave out any of these: the symbol is then read as it is written.
    parallel = MML_WORD_PARALLEL,
    perpendicular = MML_WORD_PERPENDICULAR,
    bottom = MML_WORD_BOTTOM,
    top = MML_WORD_TOP,
    congruent = MML_WORD_CONGRUENT,
    asymptotically_equal = MML_WORD_ASYMPTOTICALLY_EQUAL,
    much_less = MML_WORD_MUCH_LESS,
    much_greater = MML_WORD_MUCH_GREATER,
    maps_to = MML_WORD_MAPS_TO,
    left_right_arrow = MML_WORD_LEFT_RIGHT_ARROW,
    up_arrow = MML_WORD_UP_ARROW,
    down_arrow = MML_WORD_DOWN_ARROW,
    empty_set = MML_WORD_EMPTY_SET,
    set_minus = MML_WORD_SET_MINUS,
    superset = MML_WORD_SUPERSET,
    superset_or_equal = MML_WORD_SUPERSET_OR_EQUAL,
    proper_subset = MML_WORD_PROPER_SUBSET,
    circled_plus = MML_WORD_CIRCLED_PLUS,
    circled_times = MML_WORD_CIRCLED_TIMES,
    composed = MML_WORD_COMPOSED,
    big_union = MML_WORD_BIG_UNION,
    big_intersection = MML_WORD_BIG_INTERSECTION,
    direct_sum = MML_WORD_DIRECT_SUM,
    coproduct = MML_WORD_COPRODUCT,
    double_integral = MML_WORD_DOUBLE_INTEGRAL,
    triple_integral = MML_WORD_TRIPLE_INTEGRAL,
    h_bar = MML_WORD_H_BAR,
    script_l = MML_WORD_SCRIPT_L,
    real_part = MML_WORD_REAL_PART,
    imaginary_part = MML_WORD_IMAGINARY_PART,
    aleph = MML_WORD_ALEPH,
    angle = MML_WORD_ANGLE,
    left_floor = MML_WORD_LEFT_FLOOR,
    right_floor = MML_WORD_RIGHT_FLOOR,
    left_ceiling = MML_WORD_LEFT_CEILING,
    right_ceiling = MML_WORD_RIGHT_CEILING,
    proves = MML_WORD_PROVES,
    models = MML_WORD_MODELS,
    therefore = MML_WORD_THEREFORE,
    because = MML_WORD_BECAUSE,
    dagger = MML_WORD_DAGGER,
    precedes = MML_WORD_PRECEDES,
    succeeds = MML_WORD_SUCCEEDS,
    vertical_ellipsis = MML_WORD_VERTICAL_ELLIPSIS,
    diagonal_ellipsis = MML_WORD_DIAGONAL_ELLIPSIS,
    /// What "!" is over, under or beside a base, where it is no `factorial`.
    exclamation_mark = MML_WORD_EXCLAMATION_MARK,
    // More accents, over a base. A vocabulary may leave out any of these: the accent is then read as any other
    // script over the base is.
    accent_acute = MML_WORD_ACCENT_ACUTE,
    accent_grave = MML_WORD_ACCENT_GRAVE,
    accent_ring = MML_WORD_ACCENT_RING,
    accent_left_arrow = MML_WORD_ACCENT_LEFT_ARROW,
    accent_left_right_arrow = MML_WORD_ACCENT_LEFT_RIGHT_ARROW,
};

/// How many words there are.
constexpr std::size_t word_count = MML_WORD_COUNT;

namespace detail {

/// The bit of the C interface's `accents_before` for an accent, and none for another word.
constexpr std::uint32_t accent_bit(Word word) noexcept {
  constexpr std::uint32_t first = MML_WORD_ACCENT_HAT, last = MML_WORD_ACCENT_UNDERBRACE;
  constexpr std::uint32_t further = MML_WORD_ACCENT_ACUTE, end = MML_WORD_ACCENT_LEFT_RIGHT_ARROW;
  const auto place = static_cast<std::uint32_t>(word);
  if (place >= first && place <= last) return std::uint32_t{1} << (place - first);
  if (place >= further && place <= end) return std::uint32_t{1} << (last - first + 1 + place - further);
  return 0;
}

}  // namespace detail

/// One language's way of reading a formula aloud. The speaker walks the tree and hands each construct's
/// spoken parts to `compose`, so every language puts its own words in its own order: "x squared" is "x au
/// carre", "x vector" is "vecteur x". Nothing here is optional but the words that
/// `Word` says may be left out: a language that lacked another would otherwise borrow one in the middle of
/// a reading. doc/user-guide.md#custom-vocabularies says what a vocabulary must supply.
///
/// Several threads may read at once, so these must not change anything. An exception from `compose` ends
/// the reading, and `read` throws it; one from the others is thrown by the constructor of the catalog.
class Vocabulary {
 public:
  virtual ~Vocabulary() = default;

  /// BCP 47 tag of the language: a language, and perhaps a script, a region and variants.
  virtual std::string language() const = 0;

  /// Every `Word`. A vocabulary with one missing or empty is left out of a catalog, except for those from
  /// `Word::parallel` on: a symbol or accent of these without a word is read as it is written.
  virtual std::map<Word, std::string> words() const = 0;

  /// The accents, of the words that begin with `accent_`, that are said before their base.
  virtual std::set<Word> accents_before() const { return {}; }

  /// Ordinals for the roots of indices: "4" to "fourth". An index without one is read by `Phrase::root`.
  /// A vocabulary with an empty ordinal is left out of a catalog.
  virtual std::map<std::string, std::string> ordinal_roots() const { return {}; }

  /// Composes a phrase of parts that are already read, as long in proportion as they are. It must not
  /// read the formula again or translate author text.
  virtual std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const = 0;
};

/// Inherits every word and composition from an explicit base. Override compose for regional phrases.
class RegionalVocabulary : public Vocabulary {
 public:
  RegionalVocabulary(std::string language, std::shared_ptr<const Vocabulary> base, std::map<Word, std::string> overrides = {})
      : language_(std::move(language)), base_(std::move(base)), overrides_(std::move(overrides)) {
    if (!base_) throw std::invalid_argument("A regional vocabulary requires a base");
  }

  std::string language() const override { return language_; }
  std::map<Word, std::string> words() const override {
    auto words = base_->words();
    for (const auto &[word, text] : overrides_) words[word] = text;
    return words;
  }
  std::set<Word> accents_before() const override { return base_->accents_before(); }
  std::map<std::string, std::string> ordinal_roots() const override { return base_->ordinal_roots(); }
  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const override {
    return base_->compose(phrase, parts, number, flag);
  }

 private:
  std::string language_;
  std::shared_ptr<const Vocabulary> base_;
  std::map<Word, std::string> overrides_;
};

/// A complete built-in vocabulary, selected by its exact supported tag.
class BuiltInVocabulary final : public Vocabulary {
 public:
  explicit BuiltInVocabulary(std::string language) : language_(std::move(language)) {
    detail::check_library();
    MMLString words[MML_WORD_COUNT];
    std::uint32_t before = 0;
    if (!mml_builtin_words(detail::view(language_), words, &before)) throw std::invalid_argument("Unknown built-in vocabulary: " + language_);
    for (std::size_t index = 0; index < word_count; index++) words_[static_cast<Word>(index)] = detail::to_string(words[index]);
    for (std::size_t index = 0; index < word_count; index++)
      if (before & detail::accent_bit(static_cast<Word>(index))) accents_.insert(static_cast<Word>(index));
    for (std::size_t index = 0;; index++) {
      const MMLOrdinal ordinal = mml_builtin_ordinal(detail::view(language_), index);
      if (!ordinal.index.length) break;
      ordinals_.emplace(detail::to_string(ordinal.index), detail::to_string(ordinal.name));
    }
  }

  std::string language() const override { return language_; }
  std::map<Word, std::string> words() const override { return words_; }
  std::set<Word> accents_before() const override { return accents_; }
  std::map<std::string, std::string> ordinal_roots() const override { return ordinals_; }
  std::string compose(Phrase phrase, const std::vector<std::string> &parts, std::int64_t number, bool flag) const override {
    if (static_cast<unsigned>(phrase) > static_cast<unsigned>(MML_PHRASE_WITH_BELOW)) return {};
    std::vector<MMLString> texts;
    texts.reserve(parts.size());
    for (const auto &part : parts) texts.push_back(detail::view(part));
    const std::unique_ptr<MMLText, decltype(&mml_text_free)> result(
        mml_builtin_compose(detail::view(language_), static_cast<std::uint32_t>(phrase), texts.data(), texts.size(), number, flag), &mml_text_free);
    return detail::to_string(mml_text_string(result.get()));
  }

 private:
  std::string language_;
  std::map<Word, std::string> words_;
  std::set<Word> accents_;
  std::map<std::string, std::string> ordinals_;
};

namespace detail {

/// What the core hands back to `compose`: the vocabulary, which the core releases with it.
struct VocabularyContext {
  std::shared_ptr<const Vocabulary> vocabulary;
};

/// The reading that this thread is making, which holds what a composition of it threw. A vocabulary may
/// read another formula, so one reading may stand inside another.
class Entry {
 public:
  Entry() noexcept : outer_(innermost()) { innermost() = this; }
  ~Entry() { innermost() = outer_; }
  Entry(const Entry &) = delete;
  Entry &operator=(const Entry &) = delete;

  /// The innermost one of this thread. The core composes on the thread that reads, on whatever stack.
  static Entry *&innermost() noexcept {
    static thread_local Entry *entry = nullptr;
    return entry;
  }

  std::exception_ptr failure;

 private:
  Entry *outer_;
};

inline void compose_callback(void *context, MMLPhrase phrase, const MMLString *parts, std::size_t part_count, std::int64_t number,
                             bool flag, MMLText *result) noexcept {
  // No exception crosses into the core: the reading's entry holds the first, and nothing is composed after it.
  Entry *entry = Entry::innermost();
  if (entry && entry->failure) return;
  try {
    const auto *held = static_cast<const VocabularyContext *>(context);
    if (!held || !held->vocabulary || static_cast<unsigned>(phrase) > static_cast<unsigned>(MML_PHRASE_WITH_BELOW)) return;
    std::vector<std::string> read;
    read.reserve(part_count);
    for (std::size_t index = 0; index < part_count; index++) read.push_back(to_string(parts[index]));
    const std::string phrase_text = held->vocabulary->compose(static_cast<Phrase>(phrase), read, number, flag);
    mml_text_append(result, view(phrase_text));
  } catch (...) {
    if (entry) entry->failure = std::current_exception();
  }
}

inline void release_callback(void *context) noexcept {
  try {
    delete static_cast<VocabularyContext *>(context);
  } catch (...) {
  }
}

}  // namespace detail

class VocabularyCatalog;
Reading read(const Node &node, std::string_view locale, const VocabularyCatalog &catalog, const std::map<std::string, std::string> &blanks);

/// Immutable, per-call vocabulary selection. Custom entries precede the built-ins; the first complete
/// entry for a canonical tag wins. There is no mutable process-wide registration. Vocabularies are
/// trusted code: keep generated output bounded by the spoken operands.
///
/// Invalid tags and incomplete vocabularies are ignored, allowing selection to fall back before the tree
/// is read. Tags support language, optional script and region, and BCP 47 variants. Extensions are voice
/// preferences, not independent vocabularies; they are stripped from requested locales.
///
/// A copy shares the core's catalog, which is freed with the last of them.
class VocabularyCatalog {
 public:
  /// A catalog of `vocabularies` ahead of the built-in ones. A null one is left out.
  explicit VocabularyCatalog(const std::vector<std::shared_ptr<const Vocabulary>> &vocabularies = {}) {
    detail::check_library();
    if (!vocabularies.empty()) {
      std::vector<std::string> texts;
      texts.reserve(vocabularies.size() * (1 + word_count));
      std::vector<std::string> ordinal_texts;
      std::vector<std::uint32_t> accents(vocabularies.size(), 0);
      std::vector<std::size_t> ordinal_counts(vocabularies.size(), 0);
      for (std::size_t index = 0; index < vocabularies.size(); index++) {
        const Vocabulary *vocabulary = vocabularies[index].get();
        if (!vocabulary) {
          texts.resize(texts.size() + 1 + word_count);
          continue;
        }
        texts.push_back(vocabulary->language());
        const std::map<Word, std::string> words = vocabulary->words();
        for (std::size_t word = 0; word < word_count; word++) {
          const auto found = words.find(static_cast<Word>(word));
          texts.push_back(found == words.end() ? std::string() : found->second);
        }
        for (const Word accent : vocabulary->accents_before()) accents[index] |= detail::accent_bit(accent);
        for (const auto &[key, name] : vocabulary->ordinal_roots()) {
          ordinal_texts.push_back(key);
          ordinal_texts.push_back(name);
          ordinal_counts[index]++;
        }
      }
      std::vector<MMLString> strings;
      for (const std::string &text : texts) strings.push_back(detail::view(text));
      std::vector<MMLOrdinal> ordinals;
      for (std::size_t index = 0; index + 1 < ordinal_texts.size(); index += 2) {
        ordinals.push_back(MMLOrdinal{detail::view(ordinal_texts[index]), detail::view(ordinal_texts[index + 1])});
      }
      std::vector<std::unique_ptr<detail::VocabularyContext>> contexts;
      for (const auto &vocabulary : vocabularies) {
        contexts.push_back(vocabulary ? std::make_unique<detail::VocabularyContext>(detail::VocabularyContext{vocabulary}) : nullptr);
      }
      std::vector<MMLVocabulary> made(vocabularies.size());
      std::size_t next_ordinal = 0;
      for (std::size_t index = 0; index < vocabularies.size(); index++) {
        const std::size_t stride = 1 + word_count;
        MMLVocabulary &entry = made[index];
        entry.language = strings[index * stride];
        entry.words = &strings[index * stride + 1];
        entry.accents_before = accents[index];
        entry.ordinals = ordinals.data() + next_ordinal;
        entry.ordinal_count = ordinal_counts[index];
        next_ordinal += ordinal_counts[index];
        // Without its object a vocabulary has no `compose`, and the core leaves it out.
        entry.context = contexts[index].get();
        entry.compose = contexts[index] ? detail::compose_callback : nullptr;
        entry.release = detail::release_callback;
      }
      // The core owns the contexts from here, also those of the vocabularies it leaves out.
      for (auto &context : contexts) context.release();
      MMLCatalog *catalog = mml_catalog_new(made.data(), made.size());
      catalog_ = std::shared_ptr<MMLCatalog>(catalog, [](MMLCatalog *owned) { mml_catalog_free(owned); });
    }
    const std::size_t count = mml_catalog_language_count(catalog_.get());
    for (std::size_t index = 0; index < count; index++) languages_.push_back(detail::to_string(mml_catalog_language(catalog_.get(), index)));
  }

  /// Actual voice tags of the selectable complete vocabularies, in registration order.
  const std::vector<std::string> &languages() const noexcept { return languages_; }

  /// The built-in vocabularies alone.
  static const VocabularyCatalog &standard() {
    static const VocabularyCatalog catalog;
    return catalog;
  }

 private:
  friend Reading read(const Node &node, std::string_view locale, const VocabularyCatalog &catalog, const std::map<std::string, std::string> &blanks);

  /// The core's catalog, null for the built-in vocabularies alone. It lasts as long as this does.
  const MMLCatalog *native() const noexcept { return catalog_.get(); }

  std::shared_ptr<MMLCatalog> catalog_;
  std::vector<std::string> languages_;
};

/// All built-in language and variant tags, such as "en", "fr", "de", "es", "it" and "en-GB".
inline std::vector<std::string> supported_locales() { return VocabularyCatalog::standard().languages(); }

/// Reads the formula in the vocabulary for `locale`, a BCP 47 tag or a POSIX or ICU identifier: a
/// supported variant, then its base language, then English for the entire reading. `Reading::language`
/// identifies the vocabulary actually used, so a host can select a matching voice. `catalog` adds
/// complete vocabularies or regional overrides of a host's; selection happens once before traversal,
/// and missing terminology never inserts another language into the reading. Bounded like layout:
/// content past the bounds is left out, which `Reading::exceeded_limit` says. An exception from a
/// vocabulary of a host's ends the reading and is thrown here.
///
/// `blanks` has the host's words for blanks, by the `id` of the blank: an `mpadded` with an `id`, a `width`,
/// a `height` and a `depth` around an empty `mi`. A blank without words there, or with empty ones, is read as the
/// vocabulary's `Word::blank`.
inline Reading read(const Node &node, std::string_view locale = "en", const VocabularyCatalog &catalog = VocabularyCatalog::standard(),
                    const std::map<std::string, std::string> &blanks = {}) {
  detail::check_library();
  const detail::TreeHandle tree = detail::hand(node);
  MMLText *language = nullptr;
  MMLString exceeded{nullptr, 0};
  std::vector<MMLBlank> words;
  for (const auto &[id, said] : blanks) words.push_back(MMLBlank{detail::view(id), detail::view(said)});
  detail::Entry entry;
  const std::unique_ptr<MMLText, decltype(&mml_text_free)> text(
      mml_node_read_with_blanks(mml_tree_node(tree.get()), detail::view(locale), catalog.native(), words.data(), words.size(), &language, &exceeded),
      &mml_text_free);
  const std::unique_ptr<MMLText, decltype(&mml_text_free)> tag(language, &mml_text_free);
  if (entry.failure) std::rethrow_exception(entry.failure);
  Reading reading;
  if (text && tag) {
    reading = Reading{detail::to_string(mml_text_string(text.get())), detail::to_string(mml_text_string(tag.get())), detail::exceeded(tree)};
    if (!reading.exceeded_limit) reading.exceeded_limit = detail::limit_named(detail::to_string(exceeded));
  } else {
    reading = Reading{"", "en", std::nullopt};
  }
  return reading;
}

}  // namespace math_motif

#endif
