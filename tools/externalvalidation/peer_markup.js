// Makes the markup with which MathJax or KaTeX draws formulas, in the page of contact_sheet.py.
// Each formula has an id, `display`, and `tex` or, for MathJax, `markup`. Reports {html} or {error} by id.

// Display style without the block and the margins of a displayed formula, which have no place in a cell.
const styled = formula => (formula.display ? `\\displaystyle ${formula.tex}` : formula.tex);

const convert = {
  KaTeX: formula => katex.renderToString(styled(formula), { output: 'html', strict: 'ignore' }),
  MathJax: async (formula, size) => {
    const node = formula.tex ? await MathJax.tex2svgPromise(styled(formula), { display: false })
      : await MathJax.mathml2svgPromise(formula.markup, { display: false });
    const error = node.querySelector('[data-mml-node="merror"]');
    if (error) throw new Error(error.getAttribute('data-mjx-error') ?? 'MathJax drew an error');
    // MathJax gives a drawing's size in the ex of the text around it. The view box has it in thousandths
    // of an em, from which the drawing gets the em size of the other columns.
    const svg = node.querySelector('svg');
    const [, top, width, height] = svg.getAttribute('viewBox').split(' ').map(Number);
    const px = value => `${(value * size / 1000).toFixed(4)}px`;
    svg.removeAttribute('width');
    svg.removeAttribute('height');
    svg.setAttribute('style', `vertical-align:${px(-(top + height))};width:${px(width)};height:${px(height)}`);
    return node.outerHTML;
  },
};

async function markup(engine, formulas, size) {
  const results = {};
  for (const formula of formulas) {
    try {
      results[formula.id] = { html: await convert[engine](formula, size) };
    } catch (error) {
      results[formula.id] = { error: error.message };
    }
  }
  return results;
}
