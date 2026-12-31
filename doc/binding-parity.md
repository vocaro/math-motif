# Binding parity

What the Swift, Kotlin, C++ and C# bindings offer, capability by capability. A cell has the public names that give the capability in that binding, or says that the binding has none and why. What the names promise is in the user guide's [Contracts](user-guide.md#contracts): units, the direction of y, text offsets, mutability, threads, lifetimes and errors.

`scripts/tests/test_parity.py` reads the public names out of each binding's sources and compares them with these tables. It fails for a public name that no row lists, and for a name here that no source has. When you add, rename or remove a public name, change the tables in the same commit: put the name in the row of what it gives, or add a row, and fill in the cell of every other binding.

## Reading the tables

- A code span in a binding's column is a public name of that binding. Nothing else is written as code there.
- A Swift name has its argument labels: `MathMLNode.parse(xml:)`. A Kotlin or C# name is a type and a member, as in `MathLayout.Row.draw`, and so is a C++ name inside the namespace `math_motif`, as in `Layout::draw_row`.
- In Kotlin, C++ and C#, a constructor is used by the name of its type, overloads share one name, and a member that overrides another has the name of that one. None of them is a name of its own.
- A name that ends in `.*`, or `::*` in C++, stands for the type and every member of it. The tables use it only for the types whose members are the words and phrases of a vocabulary. Those are `MMLWord` and `MMLPhrase` of the C header: `scripts/tests/test_header_mirrors.py` holds what Swift, Kotlin and C# have for them to the header, and the C++ header takes its values from it.
- A cell without a name of its own begins with `Absent:` where the binding cannot do it, and with `No name:` where it can without a public name: with an operator, a default, or a type of the platform. The reason follows.
- Where the bindings differ and neither the platform nor the language is the reason, the cell says that nothing requires the difference.
- A name that a compiler writes, such as the `copy` of a Kotlin data class, is not in the sources and not in the tables.

## Trees

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| A MathML element, which a host builds | `MathMLNode`, `MathMLNode.init(name:attributes:children:text:tokenTextOffset:)` | `MathMLNode` | `Node` | `MathMLNode` |
| Parse MathML | `MathMLNode.parse(xml:)` | `MathMLNode.parse` | `Node::parse` | `MathMLNode.Parse` |
| Parse LaTeX | `MathMLNode.parse(latex:)` | `MathMLNode.parseLatex` | `Node::parse_latex` | `MathMLNode.ParseLatex` |
| Name of an element | `MathMLNode.name` | `MathMLNode.name` | `Node::name` | `MathMLNode.Name` |
| Attributes | `MathMLNode.attributes` | `MathMLNode.attributes` | `Node::attributes` | `MathMLNode.Attributes` |
| Children | `MathMLNode.children` | `MathMLNode.children` | `Node::children` | `MathMLNode.Children` |
| Text of a token | `MathMLNode.text` | `MathMLNode.text` | `Node::text` | `MathMLNode.Text` |
| Place of a `malignmark` in a token's text, or of a child in that of a `cn` | `MathMLNode.tokenTextOffset` | `MathMLNode.tokenTextOffset` | `Node::token_text_offset` | `MathMLNode.TokenTextOffset` |
| An element with some of it replaced | No name: a node is a value, and a host assigns to the properties of a copy. | `MathMLNode.copy` | No name: a node is a value, and a host assigns to the members of a copy. | `MathMLNode.Copy`, `MathMLNode.WithTokenTextOffset` |
| Compare two elements | No name: the == operator. | No name: equals, which every object has. | No name: the == and != operators. | `MathMLNode.Equals` |
| Describe an element for a debugger or a log | `MathMLNode.customMirror` | No name: toString, which every object has. | Absent: C++ has no description that every type gives. | No name: ToString, which every object has. |

## Places in the markup

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| A formula with where its parts are in its markup | `MathSource` | `MathSource` | `Source` | `MathSource` |
| Parse MathML and keep the places | `MathSource.init(xml:)` | `MathSource.parse` | `Source::parse` | `MathSource.Parse` |
| Parse LaTeX and keep the places | `MathSource.init(latex:)` | `MathSource.parseLatex` | `Source::parse_latex` | `MathSource.ParseLatex` |
| The tree | `MathSource.node` | `MathSource.node` | `Source::node` | `MathSource.Node` |
| Markup of an element | `MathSource.range(ofElement:)` | `MathSource.elementRange` | `Source::element_range` | `MathSource.ElementRange` |
| Markup of a part of an element's text | `MathSource.range(ofText:inElement:)` | `MathSource.textRange` | `Source::text_range` | `MathSource.TextRange` |
| A part of a text | No name: a Range of Int. | `MathTextRange`, `MathTextRange.start`, `MathTextRange.end` | `TextRange`, `TextRange::start`, `TextRange::end` | No name: a Range of System. |
| Free it | No name: automatic. | No name: automatic. | No name: with the last copy. | `MathSource.Dispose` |

## Styles

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| A style, which a host builds | `MathStyle`, `MathStyle.init(fontSize:color:isDisplay:fontName:imageProvider:fontVariations:mathDeviceScale:links:locale:)` | `MathStyle` | `Style` | `MathStyle` |
| Font size | `MathStyle.fontSize` | `MathStyle.fontSize` | `Style::font_size`. It has a default, 16, so that a `Style` is declared and then filled in. The other bindings require a size. | `MathStyle.FontSize` |
| Color | `MathStyle.color`. It has no default, where the other bindings default to black. Nothing in the package requires the difference. | `MathStyle.color` | `Style::color` | `MathStyle.Color` |
| A color and its components | No name: CGColor of CoreGraphics. | No name: an Int, as Color of android.graphics packs one. | `Color`, `Color::red`, `Color::green`, `Color::blue`, `Color::alpha` | `MathColor`, `MathColor.Red`, `MathColor.Green`, `MathColor.Blue`, `MathColor.Alpha` |
| Black and white | No name: a CGColor of gray 0 or 1. | No name: Color.BLACK and Color.WHITE of android.graphics. | No name: a `Color` is black as it is made, and white is written out. | `MathColor.Black`, `MathColor.White` |
| Display style | `MathStyle.isDisplay` | `MathStyle.isDisplay` | `Style::is_display` | `MathStyle.IsDisplay` |
| An installed math font | `MathStyle.fontName` | `MathStyle.font`, which takes a Font of android.graphics.fonts where the others take a PostScript name. | `Style::font_name` | `MathStyle.FontName` |
| A math font from a file that is not installed | No name: an app registers the file with CoreText, and the style names the font. | `MathStyle.font` | `Style::font_file` | `MathStyle.FontFile` |
| The face of a font collection | No name: a PostScript name is one face. | No name: a Font is one face. | `Style::font_face_index` | `MathStyle.FontFaceIndex` |
| Variation settings of the font | `MathStyle.fontVariations` | No name: a Font carries the settings it was built with. | `Style::font_variations` | `MathStyle.FontVariations` |
| Device corrections of the MATH table | `MathStyle.mathDeviceScale` | `MathStyle.mathDeviceScale` | `Style::math_device_scale` | `MathStyle.MathDeviceScale` |
| Images for `mglyph` elements | `MathStyle.imageProvider` | `MathStyle.imageProvider` | `Style::image_provider` | `MathStyle.ImageProvider` |
| What a layout tells of the elements it draws | `MathStyle.links`, `MathLinks`, `MathLinks.off`, `MathLinks.elements`, `MathLinks.characters` | `MathStyle.links`, `MathLinks`, `MathLinks.OFF`, `MathLinks.ELEMENTS`, `MathLinks.CHARACTERS` | `Style::links`, `Links`, `Links::off`, `Links::elements`, `Links::characters` | `MathStyle.Links`, `MathLinks`, `MathLinks.Off`, `MathLinks.Elements`, `MathLinks.Characters` |
| Language of Content MathML words | `MathStyle.locale` | `MathStyle.locale` | `Style::locale`, a tag, since C++ has no type for a language | `MathStyle.Locale` |
| Let go of the fonts kept for reuse | `MathLayout.emptyFontCache()` | `MathLayout.emptyFontCache` | `Layout::empty_font_cache` | `MathLayout.EmptyFontCache` |

## Images

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Answer a `src` with an image | `MathImageProvider`, `MathImageProvider.resolving(_:)` | `MathImageProvider`, `MathImageProvider.image` | `ImageProvider` | `MathImageProvider` |
| Answer a `src` with the platform's image alone | `MathImageProvider.init(_:)` | No name: a provider answers with a `MathImage`, whose scale and metrics have defaults. | No name: a provider answers with an `Image`, whose scale and metrics have defaults. | No name: a provider answers with a `MathImage`, whose scale and metrics have defaults. |
| An image with its size, which a host builds | `MathImage`, `MathImage.init(_:scale:stretchDirection:italicCorrection:topAccentAttachment:)`, `MathImage.init(_:logicalSize:stretchDirection:italicCorrection:topAccentAttachment:)` | `MathImage` | `Image` | `MathImage` |
| Pixels | `MathImage.image` | `MathImage.bitmap` | `Image::pixels`, `Image::Pixels` | `MathImage.Pixels` |
| Width, height and row length in pixels | No name: the CGImage has them. | No name: the Bitmap has them. | `Image::width`, `Image::height`, `Image::stride` | `MathImage.PixelWidth`, `MathImage.PixelHeight`, `MathImage.Stride` |
| Whether the pixels are a mask of alpha alone | No name: the CGImage is a mask or is not. | No name: a Bitmap of alpha alone is a mask. | `Image::is_mask` | `MathImage.IsMask`, `MathImage.Format`, `MathImagePixelFormat`, `MathImagePixelFormat.PremultipliedBgra`, `MathImagePixelFormat.Alpha` |
| Intrinsic size | `MathImage.logicalSize` | `MathImage.logicalSize` | `Image::logical_size` | `MathImage.LogicalSize` |
| A size | No name: CGSize of CoreGraphics. | No name: SizeF of android.util. | `Size`, `Size::width`, `Size::height` | No name: SizeF of System.Drawing. |
| Stretch direction of an image operator | `MathImage.stretchDirection`, `MathImageStretchDirection`, `MathImageStretchDirection.horizontal`, `MathImageStretchDirection.vertical` | `MathImage.stretchDirection`, `MathImageStretchDirection`, `MathImageStretchDirection.HORIZONTAL`, `MathImageStretchDirection.VERTICAL` | `Image::stretch`, `ImageStretch`, `ImageStretch::horizontal`, `ImageStretch::vertical` | `MathImage.StretchDirection`, `MathImageStretchDirection`, `MathImageStretchDirection.Horizontal`, `MathImageStretchDirection.Vertical` |
| Italic correction | `MathImage.italicCorrection` | `MathImage.italicCorrection` | `Image::italic_correction` | `MathImage.ItalicCorrection` |
| Top accent attachment | `MathImage.topAccentAttachment` | `MathImage.topAccentAttachment` | `Image::top_accent_attachment` | `MathImage.TopAccentAttachment` |

## Layouts

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Lay out a tree to a width | `MathLayout`, `MathLayout.init(_:style:maximumWidth:firstRowMaximumWidth:)` | `MathLayout` | `Layout` | `MathLayout` |
| Width | `MathLayout.width` | `MathLayout.width` | `Layout::width` | `MathLayout.Width` |
| Ascent | `MathLayout.ascent` | `MathLayout.ascent` | `Layout::ascent` | `MathLayout.Ascent` |
| Descent | `MathLayout.descent` | `MathLayout.descent` | `Layout::descent` | `MathLayout.Descent` |
| Height of the math axis | `MathLayout.axisHeight` | `MathLayout.axisHeight` | `Layout::axis_height` | `MathLayout.AxisHeight` |
| Width of the widest part that cannot break | `MathLayout.widestUnbreakableWidth` | `MathLayout.widestUnbreakableWidth` | `Layout::widest_unbreakable_width` | `MathLayout.WidestUnbreakableWidth` |
| Rows | `MathLayout.rows`, `MathLayout.Row` | `MathLayout.rows`, `MathLayout.Row` | `Layout::rows`, `Layout::Row` | `MathLayout.Rows`, `MathLayout.Row` |
| Origin of a row | `MathLayout.Row.origin` | `MathLayout.Row.originX`, `MathLayout.Row.originY` | `Layout::Row::origin_x`, `Layout::Row::origin_y` | `MathLayout.Row.OriginX`, `MathLayout.Row.OriginY` |
| Box of a row | `MathLayout.Row.width`, `MathLayout.Row.ascent`, `MathLayout.Row.descent` | `MathLayout.Row.width`, `MathLayout.Row.ascent`, `MathLayout.Row.descent` | `Layout::Row::width`, `Layout::Row::ascent`, `Layout::Row::descent` | `MathLayout.Row.Width`, `MathLayout.Row.Ascent`, `MathLayout.Row.Descent` |
| Where a row draws the elements that have an `id` or an `href`, or every element | `MathLayout.Row.elements`, `MathLayout.Element` | `MathLayout.Row.elements`, `MathLayout.Element` | `Layout::Row::elements`, `Layout::Element` | `MathLayout.Row.Elements`, `MathLayout.Element` |
| `id` of such an element | `MathLayout.Element.id` | `MathLayout.Element.id` | `Layout::Element::id` | `MathLayout.Element.Id` |
| `href` of such an element | `MathLayout.Element.href` | `MathLayout.Element.href` | `Layout::Element::href` | `MathLayout.Element.Href` |
| Frame of such an element | `MathLayout.Element.frame` | `MathLayout.Element.frame` | `Layout::Element::frame` | `MathLayout.Element.Frame` |
| Place of such an element in document order | `MathLayout.Element.index` | `MathLayout.Element.index` | `Layout::Element::index` | `MathLayout.Element.Index` |
| What a row draws each thing for | `MathLayout.Row.links`, `MathLayout.Link` | `MathLayout.Row.links`, `MathLayout.Link` | `Layout::Row::links`, `Layout::Link` | `MathLayout.Row.Links`, `MathLayout.Link` |
| Element that a thing is drawn for | `MathLayout.Link.element` | `MathLayout.Link.element` | `Layout::Link::element` | `MathLayout.Link.Element` |
| Text that a glyph draws | `MathLayout.Link.text` | `MathLayout.Link.text` | `Layout::Link::text` | `MathLayout.Link.Text` |
| Frame of a thing drawn | `MathLayout.Link.frame` | `MathLayout.Link.frame` | `Layout::Link::frame` | `MathLayout.Link.Frame` |
| Insertion positions | `MathLayout.carets`, `MathLayout.Caret` | `MathLayout.carets`, `MathLayout.Caret` | `Layout::carets`, `Layout::Caret` | `MathLayout.Carets`, `MathLayout.Caret` |
| Caret geometry | `MathLayout.Caret.element`, `MathLayout.Caret.offset`, `MathLayout.Caret.row`, `MathLayout.Caret.line` | `MathLayout.Caret.element`, `MathLayout.Caret.offset`, `MathLayout.Caret.row`, `MathLayout.Caret.line` | `Layout::Caret::element`, `Layout::Caret::offset`, `Layout::Caret::row`, `Layout::Caret::line` | `MathLayout.Caret.Element`, `MathLayout.Caret.Offset`, `MathLayout.Caret.Row`, `MathLayout.Caret.Line` |
| Nearest insertion line | `MathLayout.nearestCaret(at:preferRight:baselineOrigin:)` | `MathLayout.nearestCaret` | `Layout::nearest_caret` | `MathLayout.NearestCaret` |
| Selection rectangles | `MathLayout.selectionRects(from:to:)` | `MathLayout.selectionRects` | `Layout::selection_rects` | `MathLayout.SelectionRects` |
| Elements at a point, or near it | `MathLayout.elements(at:within:baselineOrigin:)`, `MathLayout.FoundElement` | `MathLayout.elementsAt`, `MathLayout.FoundElement` | `Layout::elements_at`, `Layout::FoundElement` | `MathLayout.ElementsAt`, `MathLayout.FoundElement` |
| Row, element and distance of what is found | `MathLayout.FoundElement.row`, `MathLayout.FoundElement.element`, `MathLayout.FoundElement.distance` | `MathLayout.FoundElement.row`, `MathLayout.FoundElement.element`, `MathLayout.FoundElement.distance` | `Layout::FoundElement::row`, `Layout::FoundElement::element`, `Layout::FoundElement::distance` | `MathLayout.FoundElement.Row`, `MathLayout.FoundElement.Element`, `MathLayout.FoundElement.Distance` |
| A rectangle | No name: CGRect of CoreGraphics. | No name: RectF of android.graphics. | `Rect`, `Rect::x`, `Rect::y`, `Rect::width`, `Rect::height` | No name: RectangleF of System.Drawing. |

## Drawing

The C++ header declares `draw`, `draw_row` and `render` on Windows alone.

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Draw a layout | `MathLayout.draw(in:baselineOrigin:)` | `MathLayout.draw` | `Layout::draw` | `MathLayout.Draw` |
| Draw one row | `MathLayout.Row.draw(in:baselineOrigin:)` | `MathLayout.Row.draw` | `Layout::draw_row`, on the layout and by the row's index. A `Layout::Row` is plain values that a host may copy and keep, with nothing of the layout that draws it. | `MathLayout.Row.Draw` |
| Render to a buffer of pixels | No name: a host draws into a bitmap context of CoreGraphics. | No name: a host draws into a Canvas over a Bitmap. | `Layout::render` | `MathLayout.Render` |
| Free a layout at a chosen time | No name: a layout is freed with its last reference. | Absent: a layout keeps no memory of the core's, and garbage collection frees it. | No name: a layout is freed with its last copy. | `MathLayout.Dispose` |

## Readings

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Read a formula in English | `MathMLNode.accessibilityDescription` | `MathMLNode.accessibilityDescription` | `read` | `MathMLNode.AccessibilityDescription` |
| Read it in the vocabulary for a locale | `MathMLNode.accessibilityDescription(locale:)` | `MathMLNode.accessibilityDescription` | `read` | `MathMLNode.GetAccessibilityDescription` |
| Read it with a host's vocabularies | `MathMLNode.accessibilityDescription(locale:vocabularies:)` | `MathMLNode.accessibilityDescription` | `read` | `MathMLNode.GetAccessibilityDescription` |
| Read it with a host's words for blanks | `MathMLNode.accessibilityDescription(locale:vocabularies:blanks:)` | `MathMLNode.accessibilityDescription` | `read` | `MathMLNode.GetAccessibilityDescription` |
| A reading | `MathReading`, `MathReading.init(text:language:exceededLimit:)` | `MathReading` | `Reading` | `MathReading` |
| Text of a reading | `MathReading.text` | `MathReading.text` | `Reading::text` | `MathReading.Text` |
| Tag of the vocabulary that read it | `MathReading.language` | `MathReading.language` | `Reading::language` | `MathReading.Language` |
| The bound that a reading leaves something out for | `MathReading.exceededLimit` | `MathReading.exceededLimit` | `Reading::exceeded_limit` | `MathReading.ExceededLimit` |
| The built-in base languages | `MathReading.languages`, the tags of the package's five base vocabulary types. | `MathReading.languages`, written out: the C interface lists the built-in tags with their variants, and has no list of the base languages. | Absent: `supported_locales` is the header's one list of tags, and the base languages are its tags that are a language alone. Nothing in the header requires the difference. | `MathReading.Languages`, written out as in Kotlin. |
| Every built-in tag, variants included | `MathReading.supportedLocales` | `MathReading.supportedLocales` | `supported_locales` | `MathReading.SupportedLocales` |

## Vocabularies

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| A vocabulary of a host's | `MathVocabulary` | `MathVocabulary` | `Vocabulary` | `IMathVocabulary` |
| Its language tag | `MathVocabulary.language` | `MathVocabulary.language` | `Vocabulary::language` | `IMathVocabulary.Language`, `MathRegionalVocabulary.Language`, `MathBuiltInVocabulary.Language` |
| Its words | `MathVocabulary.symbols`, `MathVocabulary.accents`, `MathVocabulary.spatial`, `MathSymbols.*`, `MathAccents.*`, `MathSpatialWords.*`, `MathStackAlignment.*`, `CarryLocation.*`, `LongDivision.*`: a property for each word. | `MathVocabulary.words`, `MathWord.*`: a map from every word. | `Vocabulary::words`, `Word::*`: a map from every word. | `IMathVocabulary.Words`, `MathRegionalVocabulary.Words`, `MathBuiltInVocabulary.Words`, `MathWord.*`: a map from every word. |
| How many words there are | Absent: the words are properties and not a list. | No name: the size of the entries of `MathWord`. | `word_count` | No name: the number of values of `MathWord`. |
| The accents that are said before their base | `MathAccent`, `MathAccent.before`, `MathAccent.after`, `MathAccent.reading(on:)`: each accent has its side. | `MathVocabulary.accentsBefore` | `Vocabulary::accents_before` | `IMathVocabulary.AccentsBefore`, `MathRegionalVocabulary.AccentsBefore`, `MathBuiltInVocabulary.AccentsBefore` |
| Ordinals for the indices of roots | `MathVocabulary.ordinalRoots` | `MathVocabulary.ordinalRoots` | `Vocabulary::ordinal_roots` | `IMathVocabulary.OrdinalRoots`, `MathRegionalVocabulary.OrdinalRoots`, `MathBuiltInVocabulary.OrdinalRoots` |
| Compose a phrase of parts that are read | `MathVocabulary.*`: a function for each phrase. Those that a vocabulary may leave out have defaults, where the other bindings take an empty text. | `MathVocabulary.compose`, `MathPhrase.*` | `Vocabulary::compose`, `Phrase::*` | `IMathVocabulary.Compose`, `MathRegionalVocabulary.Compose`, `MathBuiltInVocabulary.Compose`, `MathPhrase.*` |
| The corner of a script | `MathScriptPosition`, `MathScriptPosition.rightSubscript`, `MathScriptPosition.rightSuperscript`, `MathScriptPosition.leftSubscript`, `MathScriptPosition.leftSuperscript` | `MathScriptPosition`, `MathScriptPosition.RIGHT_SUBSCRIPT`, `MathScriptPosition.RIGHT_SUPERSCRIPT`, `MathScriptPosition.LEFT_SUBSCRIPT`, `MathScriptPosition.LEFT_SUPERSCRIPT` | `ScriptPosition`, `ScriptPosition::right_subscript`, `ScriptPosition::right_superscript`, `ScriptPosition::left_subscript`, `ScriptPosition::left_superscript` | `MathScriptPosition`, `MathScriptPosition.RightSubscript`, `MathScriptPosition.RightSuperscript`, `MathScriptPosition.LeftSubscript`, `MathScriptPosition.LeftSuperscript` |
| A regional vocabulary, which inherits from another | `MathRegionalVocabulary.*` | `MathRegionalVocabulary` | `RegionalVocabulary` | `MathRegionalVocabulary` |
| A built-in vocabulary to inherit from | `MathBuiltInVocabulary.*`, `EnglishVocabulary.*`, `FrenchVocabulary.*`, `GermanVocabulary.*`, `SpanishVocabulary.*`, `ItalianVocabulary.*`, `EnglishUnitedKingdomVocabulary.*`: a type for each, by its tag. | `MathBuiltInVocabulary`, by its tag. | `BuiltInVocabulary`, by its tag. | `MathBuiltInVocabulary`, by its tag. |
| A catalog of a host's vocabularies | `MathVocabularyCatalog`, `MathVocabularyCatalog.init(vocabularies:)` | `MathVocabularyCatalog` | `VocabularyCatalog` | `MathVocabularyCatalog` |
| The catalog of the built-in vocabularies | `MathVocabularyCatalog.standard` | `MathVocabularyCatalog.standard` | `VocabularyCatalog::standard` | `MathVocabularyCatalog.Standard` |
| The tags that a catalog selects | `MathVocabularyCatalog.languages` | `MathVocabularyCatalog.languages` | `VocabularyCatalog::languages` | `MathVocabularyCatalog.Languages` |
| Free a catalog at a chosen time | No name: a catalog is freed with its last reference. | No name: the catalog is a Closeable of Java, and its close is an override. | No name: a catalog is freed with its last copy. | Absent: garbage collection frees it. |

## Errors

| Capability | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Why a formula was not parsed or laid out | `MathLayoutError` | `MathLayoutException` | `LayoutError` | `MathLayoutException` |
| An element that is not supported, and its name | `MathLayoutError.unsupported` | `MathLayoutException.Unsupported`, `MathLayoutException.Unsupported.element` | `Unsupported`, `Unsupported::element` | `MathLayoutException.Unsupported`, `MathLayoutException.Unsupported.Element` |
| Why markup was not parsed, with its place | `MathSourceError`, `MathSourceError.error`, `MathSourceError.offset` | `MathSourceException`, `MathSourceException.error`, `MathSourceException.offset` | `SourceError`, `SourceError::offset`, `SourceError::rethrow` | `MathSourceException`, `MathSourceException.Error`, `MathSourceException.Offset` |
| A formula past a bound, and which bound | `MathLayoutError.limitExceeded`, `MathLimit.*` | `MathLayoutException.LimitExceeded`, `MathLayoutException.LimitExceeded.limit`, `MathLimit.*` | `LimitExceeded`, `LimitExceeded::limit`, `Limit::*` | `MathLayoutException.LimitExceeded`, `MathLayoutException.LimitExceeded.Limit`, `MathLimit.*` |
| Markup that is not valid, and the reason | `MathLayoutError.invalidMarkup` | `MathLayoutException.InvalidMarkup`, `MathLayoutException.InvalidMarkup.reason` | `InvalidMarkup`, `InvalidMarkup::reason` | `MathLayoutException.InvalidMarkup`, `MathLayoutException.InvalidMarkup.Reason` |
| A font that cannot be read, or none to lay out with | `MathLayoutError.fontUnavailable` | `MathLayoutException.FontUnavailable` | `FontUnavailable` | `MathLayoutException.FontUnavailable` |
| A defect in the library | `MathLayoutError.internalError` | `MathLayoutException.Internal` | `InternalError` | `MathLayoutException.Internal` |
| A build without the parser for the input, and the input's name | `MathLayoutError.parserUnavailable` | `MathLayoutException.ParserUnavailable`, `MathLayoutException.ParserUnavailable.format` | `ParserUnavailable`, `ParserUnavailable::format` | `MathLayoutException.ParserUnavailable`, `MathLayoutException.ParserUnavailable.Format` |

The first three are about the markup, and the last three are not. In Rust they are the cases of `Error`: `Unsupported`, `LimitExceeded`, `InvalidMarkup`, `FontUnavailable`, `Internal` and `ParserUnavailable`. In C they are the values of `MMLStatus`, where a missing argument has a status of its own, which each binding reports as a defect in the library.
