# Related work

Start with the format of the formula and the surface that will display it. Math Motif fits a native app that has LaTeX math or presentation MathML and needs to measure and draw it alongside other content. For example, a reader can give the first row the space left on a line, [place subsequent rows](user-guide.md#line-breaking) in the next lines and use the same parsed tree for a [spoken description](user-guide.md#spoken-readings).

## Rendering MathML

| Where the formula goes | Project | What the host gets |
| --- | --- | --- |
| Native Apple, Android or Windows drawing code | [Math Motif](user-guide.md#placing-a-formula) | A reusable layout with baselines and row metrics. The app draws into Core Graphics, Canvas or Direct2D. C# can also render to pixels. |
| An HTML document | [Browser MathML](https://developer.mozilla.org/en-US/docs/Web/MathML/Guides/Authoring) | A `<math>` element that participates directly in the page's inline or block layout. |
| A website accepting several input formats | [MathJax](https://docs.mathjax.org/en/latest/basic/mathjax.html) | A JavaScript engine that accepts MathML, TeX and AsciiMath and produces HTML with CSS or SVG. |
| A prebuilt illustration | [Ziamath](https://ziamath.readthedocs.io/en/latest/) | Python converts MathML or LaTeX to SVG paths. The viewer can display the result without the original math font. |
| A Java desktop application | [JEuclid](https://sourceforge.net/projects/jeuclid/) | AWT and Swing display components, a viewer and command-line conversion tools. |
| A GTK application | [GtkMathView](https://github.com/AbiWord/gtkmathview) | A C++ MathML widget. The AbiWord fork also contains separate PostScript and SVG backends. |

For a fixed illustration, a precomputed SVG can travel with the document. For a column that changes width, keep the original formula source so the host can request new line breaks. A drawing alone also loses the structure needed to generate a reading.

## Starting from LaTeX

[Math Motif](user-guide.md#latex-input) parses LaTeX directly for native layout and speech. For other native renderers, [SwiftMath](https://github.com/mgriebling/SwiftMath) provides a label for iOS and macOS, [AndroidMath](https://github.com/gregcockroft/AndroidMath) provides an Android view, and [XAML-Math](https://github.com/ForNeVeR/xaml-math) targets WPF and Avalonia. These let the app keep its existing source format.

On the web, [KaTeX](https://katex.org/docs/options.html) can emit MathML alone or alongside visual HTML. If you pass generated markup to Math Motif, extract the `<math>` element and check the [supported elements and attributes](user-guide.md#supported-markup). Math Motif parses the MathML element and leaves HTML and CSS layout to the host.

## Speech and navigation

A short accessibility label and interactive exploration serve different needs. Math Motif returns a reading and its language so the app can select a voice. For a long fraction, a listener may also want to move into the denominator or review the expression in braille.

- [MathCAT](https://github.com/daisy/MathCAT) supports navigation within MathML, overviews, speech and multiple braille codes.
- [Speech Rule Engine](https://github.com/Speech-Rule-Engine/speech-rule-engine) builds semantic trees, enriches MathML and generates speech using rules such as MathSpeak and ClearSpeak.

Math Motif adapts selected vocabulary and test expectations from both projects. The [wording audit](speech-wording-audit.md) traces individual choices and identifies phrases that still need human review. The [notices](licenses/THIRD_PARTY_NOTICES.md#speech-sources) record the source revisions and credits.

## Comparing results

[MathML Core](https://www.w3.org/TR/mathml-core/) defines a subset for browsers. Math Motif uses its operator and character tables and also implements features from [MathML 3](https://www.w3.org/TR/MathML3/chapter3.html), including elementary stacks and table alignment groups. Even a simple formula can differ. For example, Math Motif [pairs vertical bars](developer-guide.md#operator-dictionary) in `|x| + |y|` to avoid extra space inside absolute values.

For a reproducible comparison, start with the [pinned tests and fonts](developer-guide.md#pinned-standards-subset) and the [browser reference gallery](developer-guide.md#batch-rendering-and-reference-gallery). The project links above describe capabilities. The repository's [timings](performance.md) compare configurations of Math Motif itself.

[Documentation index](../README.md#documentation)
