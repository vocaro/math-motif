// Times markup to a finished layout in a page of peer_chart.py: the engine's own conversion, putting the
// result in the document, and reading its width, which makes the browser lay it out. Nothing is painted.
const engines = {
  MathML: {
    ready: () => document.fonts.load('20px Compared'),
    put: (host, formula) => { host.innerHTML = formula.mathml; },
  },
  KaTeX: {
    ready: () => {},
    put: (host, formula) => katex.render(formula.latex, host, { displayMode: formula.display, output: 'html' }),
  },
  MathJax: {
    ready: async () => {
      await MathJax.startup.promise;
      // The first conversion loads what the formula needs of the font, so that the timed ones need not wait.
      for (const formula of formulas) await convert(formula, true);
      document.head.append(MathJax.startup.document.outputJax.styleSheet(MathJax.startup.document));
    },
    put: (host, formula) => host.replaceChildren(convert(formula)),
  },
};

const convert = (formula, wait) =>
  MathJax[`tex2${mathjaxOutput}${wait ? 'Promise' : ''}`](formula.latex, { display: formula.display });

async function timeLayouts(engine, { size, warmups, batches, milliseconds }) {
  const { ready, put } = engines[engine];
  const host = document.createElement('div');
  host.style = `display:inline-block;font-size:${size}px`;
  document.body.append(host);
  await ready();
  const layout = formula => {
    put(host, formula);
    return host.getBoundingClientRect().width;
  };
  for (const formula of formulas) layout(formula);
  await document.fonts.ready;
  const results = [];
  for (const formula of formulas) {
    const width = layout(formula);
    if (!(width > 0) || host.querySelector('.katex-error, mjx-merror, merror, [data-mjx-error]')) throw new Error(`${formula.id} was not drawn`);
    const batch = calls => {
      const start = performance.now();
      for (let call = 0; call < calls; call++) if (layout(formula) !== width) throw new Error(`${formula.id} changed`);
      return performance.now() - start;
    };
    const calls = Math.max(1, Math.ceil(milliseconds / (batch(warmups) / warmups)));
    const microseconds = [];
    for (let index = 0; index < batches; index++) microseconds.push(batch(calls) * 1000 / calls);
    results.push({ formula: formula.id, width, callsPerBatch: calls, microseconds });
  }
  return results;
}
