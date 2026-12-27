"""The formulas of contact_sheet.py. The README shows the pairs of `PAIRS`; `--all` draws every formula.

`markup` is what goes inside `math`, for Math Motif and the browsers. `tex` is the same formula in
LaTeX, or `no_tex` the reason that TeX has none, and `no_latex` the reason for KaTeX and SwiftMath, if the usual one does not do.
"""


def formula(identifier, title, markup, tex=None, *, no_tex=None, no_latex=None, display=False, dir=None):
    if (tex is None) == (no_tex is None):
        raise ValueError(f'{identifier}: give either tex or no_tex')
    if no_tex and not no_latex:
        no_latex = 'no right-to-left math' if dir == 'rtl' else 'no such layout in its LaTeX'
    return {'id': identifier, 'title': title, 'markup': markup, 'tex': tex, 'noTeX': no_tex, 'noLaTeX': no_latex,
            'display': display, 'dir': dir}


def row(*children):
    return f'<mrow>{"".join(children)}</mrow>'


def table(rows, attributes=''):
    cells = ''.join('<mtr>' + ''.join(f'<mtd>{c}</mtd>' for c in cells) + '</mtr>' for cells in rows)
    return f'<mtable{attributes}>{cells}</mtable>'


def frac(numerator, denominator):
    return f'<mfrac>{numerator}{denominator}</mfrac>'


def fenced(opening, content, closing):
    return row(f'<mo>{opening}</mo>', content, f'<mo>{closing}</mo>' if closing else '')


def accent(base, mark):
    return f'<mover accent="true"><mi>{base}</mi><mo stretchy="false">{mark}</mo></mover>'


def bar(content):
    return f'<mover accent="true">{content}<mo>¯</mo></mover>'


def strike(content):
    return f'<menclose notation="updiagonalstrike">{content}</menclose>'


A, B, C, D, F, I, J, K, N, X, Y = (f'<mi>{c}</mi>' for c in 'abcdfijknxy')
ZERO, ONE, TWO, THREE = (f'<mn>{c}</mn>' for c in '0123')
PLUS, MINUS, EQUALS, COMMA, DOTS = (f'<mo>{c}</mo>' for c in '+−=,⋯')
APPLY = '<mo>&#x2061;</mo>'
ARABIC = 'no right-to-left math in unicode-math'
ELEMENTARY = 'no such layout in amsmath'

FORMULAS = [
    # Roots
    formula('root', 'Square root', f'<msqrt>{X}</msqrt>', r'\sqrt{x}'),
    formula('root-cube', 'Cube root', f'<mroot>{X}{THREE}</mroot>', r'\sqrt[3]{x}'),
    formula('root-long-index', 'Root with a long index', f'<mroot>{row(X, PLUS, Y)}{row(N, PLUS, ONE)}</mroot>',
            r'\sqrt[n+1]{x+y}'),
    formula('root-fraction', 'Root of a fraction', f'<mroot>{frac(A, B)}{N}</mroot>', r'\sqrt[n]{\frac{a}{b}}',
            display=True),
    formula('root-nested', 'Nested roots',
            f'<msqrt>{ONE}{PLUS}<msqrt>{ONE}{PLUS}<msqrt>{ONE}{PLUS}{X}</msqrt></msqrt></msqrt>',
            r'\sqrt{1+\sqrt{1+\sqrt{1+x}}}'),
    formula('root-nested-index', 'Nested roots with indices',
            f'<mroot>{row(A, PLUS, f"<mroot>{row(B, PLUS, f"<msqrt>{C}</msqrt>")}{THREE}</mroot>")}{N}</mroot>',
            r'\sqrt[n]{a+\sqrt[3]{b+\sqrt{c}}}'),
    formula('quadratic', 'Quadratic formula',
            X + EQUALS + frac(row(MINUS, B, '<mo>±</mo>', f'<msqrt><msup>{B}{TWO}</msup>{MINUS}<mn>4</mn>{A}{C}</msqrt>'),
                              row(TWO, A)),
            r'x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}', display=True),
    # Scripts
    formula('script-both', 'Subscript and superscript', f'<msubsup>{F}{N}{TWO}</msubsup>', 'f_n^2'),
    formula('script-stacked', 'Nested superscripts', f'<msup><mi>e</mi>{row(MINUS, f"<msup>{X}<msup>{Y}{TWO}</msup></msup>")}</msup>',
            r'e^{-x^{y^2}}'),
    formula('script-fraction', 'Fraction in a superscript', f'<msup>{X}{frac(row(N, PLUS, ONE), TWO)}</msup>', r'x^{\frac{n+1}{2}}'),
    formula('script-tall', 'Scripts on a tall base', f'<msubsup>{fenced("(", frac(A, B), ")")}{K}{THREE}</msubsup>',
            r'\left(\frac{a}{b}\right)_k^3', display=True),
    formula('script-prescripts', 'Prescripts',
            f'<mmultiscripts><mi>T</mi>{J}{K}<mprescripts/>{A}{B}</mmultiscripts>', r'{}_a^b T_j^k'),
    formula('script-prime', 'Prime with a subscript', f'<msubsup>{F}{ONE}<mo>′</mo></msubsup>{fenced("(", X, ")")}', r"f_1'(x)"),
    # Limits and large operators
    formula('sum', 'Sum with limits',
            f'<munderover><mo>∑</mo>{row(I, EQUALS, ONE)}{N}</munderover>{frac(ONE, f"<msup>{I}{TWO}</msup>")}',
            r'\sum_{i=1}^n\frac{1}{i^2}', display=True),
    formula('sum-inline', 'Sum in text style', f'<munderover><mo>∑</mo>{row(I, EQUALS, ONE)}{N}</munderover>{I}', r'\sum_{i=1}^n i'),
    formula('product-stacked', 'Two-line limit',
            f'<munder><mo>∏</mo>{table([[row(ONE, "<mo>≤</mo>", I, "<mo>≤</mo>", N)], [row(I, "<mo>≠</mo>", J)]])}</munder>'
            f'<msub>{X}{I}</msub>', r'\prod_{\substack{1\le i\le n\\ i\ne j}}x_i', display=True),
    formula('integral', 'Integral with limits',
            f'<msubsup><mo>∫</mo>{ZERO}<mi>∞</mi></msubsup><msup><mi>e</mi>{row(MINUS, f"<msup>{X}{TWO}</msup>")}</msup>'
            f'<mspace width="0.1667em"/>{D}{X}', r'\int_0^\infty e^{-x^2}\,dx', display=True),
    formula('integral-contour', 'Contour integral', f'<msub><mo>∮</mo><mi>γ</mi></msub>{F}{D}<mi>z</mi>', r'\oint_\gamma f dz', display=True),
    formula('limit', 'Limit', f'<munder><mo>lim</mo>{row(X, "<mo>→</mo>", ZERO)}</munder>{frac(row("<mi>sin</mi>", APPLY, X), X)}',
            r'\lim_{x\to 0}\frac{\sin x}{x}', display=True),
    formula('union', 'Large union', f'<munderover><mo>⋃</mo>{row(K, EQUALS, ZERO)}<mi>∞</mi></munderover><msub><mi>A</mi>{K}</msub>',
            r'\bigcup_{k=0}^\infty A_k', display=True),
    # Fractions
    formula('fraction-continued', 'Continued fraction',
            ONE + PLUS + frac(ONE, row(ONE, PLUS, frac(ONE, row(ONE, PLUS, frac(ONE, X))))),
            r'1+\frac{1}{1+\frac{1}{1+\frac{1}{x}}}', display=True),
    formula('binomial', 'Binomial coefficient', fenced('(', f'<mfrac linethickness="0">{N}{K}</mfrac>', ')'), r'\binom{n}{k}', display=True),
    formula('fraction-slashed', 'Beveled fraction', f'<mfrac bevelled="true">{A}{B}</mfrac>', no_tex='no beveled fraction in amsmath'),
    # Fences
    formula('fence-nested', 'Nested fences',
            fenced('[', row(A, PLUS, fenced('(', row(B, PLUS, frac(C, D)), ')')), ']'),
            r'\left[a+\left(b+\frac{c}{d}\right)\right]', display=True),
    formula('fence-tall', 'Tall braces', fenced('{', frac(ONE, row(ONE, PLUS, frac(X, row(ONE, PLUS, Y)))), '}'),
            r'\left\{\frac{1}{1+\frac{x}{1+y}}\right\}', display=True),
    formula('fence-bars', 'Norm and absolute value',
            fenced('‖', frac(X, Y), '‖').replace('<mo>', '<mo stretchy="true">') + '<mo>≤</mo>'
            + fenced('|', frac(A, B), '|').replace('<mo>', '<mo stretchy="true">'),
            r'\left\|\frac{x}{y}\right\|\le\left|\frac{a}{b}\right|', display=True),
    formula('fence-angle', 'Angle brackets with a bar',
            row('<mo>⟨</mo>', frac('<mi>φ</mi>', TWO), '<mo stretchy="true" lspace="0" rspace="0">|</mo>', '<mi>ψ</mi>', '<mo>⟩</mo>'),
            r'\left\langle\frac{\varphi}{2}\middle|\psi\right\rangle', display=True),
    # Tables
    formula('matrix', 'Matrix with dots',
            fenced('[', table([['<msub><mi>a</mi><mn>11</mn></msub>', '<mo>⋯</mo>', f'<msub>{A}{row(ONE, N)}</msub>'],
                               ['<mo>⋮</mo>', '<mo>⋱</mo>', '<mo>⋮</mo>'],
                               [f'<msub>{A}{row("<mi>m</mi>", ONE)}</msub>', '<mo>⋯</mo>', f'<msub>{A}{row("<mi>m</mi>", N)}</msub>']]), ']'),
            r'\begin{bmatrix}a_{11}&\cdots&a_{1n}\\ \vdots&\ddots&\vdots\\ a_{m1}&\cdots&a_{mn}\end{bmatrix}', display=True),
    formula('cases', 'Cases',
            fenced('|', X, '|') + EQUALS
            + row('<mo>{</mo>',
                table([[X, row(X, '<mo>≥</mo>', ZERO)], [row(MINUS, X), row(X, '<mo>&lt;</mo>', ZERO)]], ' columnalign="left"')),
            r'|x|=\begin{cases}x&x\ge 0\\-x&x<0\end{cases}', display=True),
    formula('determinant', 'Determinant', fenced('|', table([[A, B], [C, D]]), '|').replace('<mo>', '<mo stretchy="true">')
            + EQUALS + A + D + MINUS + B + C, r'\begin{vmatrix}a&b\\c&d\end{vmatrix}=ad-bc', display=True),
    # Accents and stretched arrows
    formula('accents', 'Accents', ''.join(f'<mover accent="true"><mi>{base}</mi><mo stretchy="false">{mark}</mo></mover>'
                                          for base, mark in (('x', '^'), ('y', '˜'), ('v', '→'), ('A', '¯'), ('f', '˙'))),
            r'\hat{x}\tilde{y}\vec{v}\bar{A}\dot{f}'),
    formula('accent-wide', 'Stretched accents',
            f'<mover accent="true">{row(X, PLUS, Y)}<mo>^</mo></mover>{EQUALS}<mover accent="true">{row("<mi>A</mi>", "<mi>B</mi>")}<mo>→</mo></mover>',
            r'\widehat{x+y}=\overrightarrow{AB}'),
    formula('brace-over', 'Brace with a label',
            f'<mover><mover>{row(A, PLUS, A, PLUS, DOTS, PLUS, A)}<mo>⏞</mo></mover>{row(N, "<mtext>&#xa0;terms</mtext>")}</mover>',
            r'\overbrace{a+a+\cdots+a}^{n\text{ terms}}', display=True),
    formula('brace-under', 'Brace below a fraction',
            f'<munder><munder>{row(frac(A, B), PLUS, C)}<mo>⏟</mo></munder>{N}</munder>', r'\underbrace{\frac{a}{b}+c}_n', display=True),
    formula('arrow-labeled', 'Labeled arrow',
            f'<mi>A</mi><munderover><mo>→</mo>{row(X, PLUS, Y)}{F}</munderover><mi>B</mi>', r'A\xrightarrow[x+y]{f}B', display=True),
    formula('overline', 'Overline', f'<mover accent="true">{row("<mi>z</mi>", PLUS, "<mi>w</mi>")}<mo>¯</mo></mover>', r'\overline{z+w}'),
    # Enclosures and elementary math
    formula('enclose', 'Struck-out fraction', frac(row(f'<menclose notation="updiagonalstrike">{A}</menclose>', B),
                                                   f'<menclose notation="updiagonalstrike">{A}</menclose>'),
            r'\frac{\cancel{a}b}{\cancel{a}}', display=True),
    formula('addition', 'Column addition',
            '<mstack><mn>424</mn><msrow><mo>+</mo><mn>33</mn></msrow><msline/><mn>457</mn></mstack>', no_tex=ELEMENTARY),
    formula('long-division', 'Long division',
            '<mlongdiv longdivstyle="lefttop"><mn>3</mn><mn>435</mn><mn>1306</mn><msgroup position="2" shift="-1">'
            '<msgroup><mn>12</mn><msline length="2"/></msgroup><msgroup><mn>10</mn><mn>9</mn><msline length="2"/></msgroup>'
            '<msgroup><mn>16</mn><mn>15</mn><msline length="2"/><mn>1</mn></msgroup></msgroup></mlongdiv>', no_tex=ELEMENTARY),
    # Right to left
    formula('rtl-root', 'Right-to-left root', '<mroot><mi>س</mi><mn>٣</mn></mroot>', no_tex=ARABIC, dir='rtl'),
    formula('rtl-quadratic', 'Right-to-left quadratic formula',
            '<mi>س</mi><mo>=</mo>' + frac(row(MINUS, '<mi>ب</mi>', '<mo>±</mo>',
                                              # MathJax drops all but the first child of a right-to-left root, so the row is explicit.
                                              '<msqrt><mrow><msup><mi>ب</mi><mn>٢</mn></msup><mo>−</mo><mn>٤</mn><mi>ا</mi><mi>ج</mi></mrow></msqrt>'),
                                          row('<mn>٢</mn>', '<mi>ا</mi>')), no_tex=ARABIC, display=True, dir='rtl'),
    formula('rtl-scripts', 'Right-to-left scripts and fences',
            f'<msubsup>{fenced("(", frac("<mi>س</mi>", "<mi>ص</mi>"), ")")}<mi>ك</mi><mn>٢</mn></msubsup>', no_tex=ARABIC, display=True, dir='rtl'),
    formula('rtl-sum', 'Right-to-left sum',
            '<munderover><mo>∑</mo><mrow><mi>ك</mi><mo>=</mo><mn>١</mn></mrow><mi>ن</mi></munderover><mi>س</mi>', no_tex=ARABIC,
            display=True, dir='rtl'),
    # Equations
    formula('de-morgan', "De Morgan's law",
            bar(row('<mi>A</mi>', '<mo>∪</mo>', '<mi>B</mi>')) + EQUALS + bar('<mi>A</mi>') + '<mo>∩</mo>' + bar('<mi>B</mi>'),
            r'\overline{A\cup B}=\overline{A}\cap\overline{B}', display=True),
    formula('oscillator', 'Damped oscillator',
            accent('x', '¨') + PLUS + TWO + '<mi>ζ</mi><mi>ω</mi>' + accent('x', '˙') + PLUS + f'<msup><mi>ω</mi>{TWO}</msup>{X}' + EQUALS + ZERO,
            r'\ddot{x}+2\zeta\omega\dot{x}+\omega^2x=0', display=True),
    formula('cube-roots', 'Sum of cube roots',
            PLUS.join(f'<mroot>{row(TWO, sign, "<msqrt><mn>5</mn></msqrt>")}{THREE}</mroot>' for sign in (PLUS, MINUS)) + EQUALS + ONE,
            r'\sqrt[3]{2+\sqrt{5}}+\sqrt[3]{2-\sqrt{5}}=1', display=True),
    formula('cardano', "Root in Cardano's formula",
            '<mi>u</mi>' + EQUALS + f'<mroot>{row(MINUS, frac("<mi>q</mi>", TWO), PLUS, "<msqrt>" + frac(f"<msup><mi>q</mi>{TWO}</msup>", "<mn>4</mn>") + PLUS + frac(f"<msup><mi>p</mi>{THREE}</msup>", "<mn>27</mn>") + "</msqrt>")}{THREE}</mroot>',
            r'u=\sqrt[3]{-\frac{q}{2}+\sqrt{\frac{q^2}{4}+\frac{p^3}{27}}}', display=True),
    formula('integral-evaluated', 'Definite integral',
            f'<msubsup><mo>∫</mo>{ZERO}{ONE}</msubsup><msup>{X}{TWO}</msup><mspace width="0.1667em"/>{D}{X}' + EQUALS
            + f'<msubsup>{fenced("[", frac(f"<msup>{X}{THREE}</msup>", THREE), "]")}{ZERO}{ONE}</msubsup>' + EQUALS + frac(ONE, THREE),
            r'\int_0^1x^2\,dx=\left[\frac{x^3}{3}\right]_0^1=\frac{1}{3}', display=True),
    formula('cancellation', 'Cancellation',
            frac(row(strike(fenced('(', row(X, MINUS, ONE), ')')), fenced('(', row(X, PLUS, ONE), ')')),
                 strike(fenced('(', row(X, MINUS, ONE), ')'))) + EQUALS + X + PLUS + ONE,
            r'\frac{\cancel{(x-1)}(x+1)}{\cancel{(x-1)}}=x+1', display=True),
    formula('long-division-short', 'Long division with two digits',
            '<mlongdiv longdivstyle="lefttop"><mn>4</mn><mn>24</mn><mn>96</mn><msgroup position="1" shift="-1">'
            '<msgroup><mn>8</mn><msline length="1"/></msgroup>'
            '<msgroup><mn>16</mn><mn>16</mn><msline length="2"/><mn>0</mn></msgroup></msgroup></mlongdiv>', no_tex=ELEMENTARY),
]

# The rows of the README's picture: a renderer, and a formula that Math Motif draws better in the drawings of both.
PAIRS = [
    ('Chrome', 'de-morgan'),
    ('Safari', 'oscillator'),
    ('Firefox', 'cube-roots'),
    ('SwiftMath', 'cardano'),
    ('SwiftMath', 'integral-evaluated'),
    ('MathJax', 'rtl-quadratic'),
    ('Chrome', 'cancellation'),
    ('KaTeX', 'long-division-short'),
]
