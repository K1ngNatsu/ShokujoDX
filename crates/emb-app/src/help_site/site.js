// The search of the help on the web. It is the search of the program
// (crates/emb-app/src/help.rs: `tokens`, `stem` and `Index::search`) in
// JavaScript, with the index that the program made (search.js of each
// language). There is no server: it also works from a folder of files.
"use strict";

function helpStem(word) {
  let w = word.replace(/^'+|'+$/g, "").toLowerCase().replace(/'s$/, "");
  const n = [...w].length;
  if (/[^\x00-\x7f]/.test(w) || n <= 3) return w;
  const undouble = (s) => (/([^lsz])\1$/.test(s) ? s.slice(0, -1) : s);
  if (n > 5 && w.endsWith("ing")) w = undouble(w.slice(0, -3));
  else if (n > 4 && w.endsWith("ies")) w = w.slice(0, -3) + "y";
  else if (n > 4 && w.endsWith("ed")) w = undouble(w.slice(0, -2));
  else if (n > 4 && /(ches|shes|sses|xes)$/.test(w)) w = w.slice(0, -2);
  else if (/s$/.test(w) && !/(ss|us|is)$/.test(w)) w = w.slice(0, -1);
  return w.length > 3 && w.endsWith("e") ? w.slice(0, -1) : w;
}

const HELP_CJK = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\uff66-\uff9f]/;

function helpTokens(text, stop) {
  const out = [];
  for (const w of text.split(/[^\p{Alphabetic}\p{N}']+/u)) {
    if (!w) continue;
    if (!HELP_CJK.test(w)) {
      if (!stop.has(w.toLowerCase())) out.push(helpStem(w));
      continue;
    }
    // Runs of Japanese give each pair of characters next to each other.
    let run = "";
    const put = () => {
      const c = [...run];
      if (!c.length) return;
      if (!HELP_CJK.test(c[0])) out.push(helpStem(run));
      else if (c.length === 1) out.push(run);
      else for (let i = 1; i < c.length; i++) out.push(c[i - 1] + c[i]);
      run = "";
    };
    for (const c of w) {
      if (run && HELP_CJK.test(c) !== HELP_CJK.test([...run][0])) put();
      run += c;
    }
    put();
  }
  return out.filter((t) => t);
}

// The places in `data.sections` that answer `q`, the best first.
function helpSearch(data, q, max) {
  const stop = (data.stopSet ??= new Set(data.stop));
  const terms = new Map(helpTokens(q, stop).map((t) => [t, 1]));
  const asked = new Set(terms.keys());
  for (const group of data.same) {
    if (group.some((w) => w.length && w.every((t) => asked.has(t))))
      for (const t of group.flat()) if (!terms.has(t)) terms.set(t, 0.5);
  }
  const n = data.sections.length;
  const found = [];
  data.sections.forEach((s, i) => {
    let score = 0;
    for (const [t, w] of terms) {
      const tf = Object.hasOwn(s.terms, t) ? s.terms[t] : 0;
      if (!tf) continue;
      const df = data.df[t];
      const idf = Math.log((n - df + 0.5) / (df + 0.5) + 1);
      score += (w * idf * tf * 2.2) / (tf + 1.2 * (0.25 + (0.75 * s.len) / data.avg));
    }
    if (score > 0) found.push([i, score]);
  });
  found.sort((a, b) => b[1] - a[1]);
  // The passage with most words of the question.
  return found.slice(0, max).map(([i]) => {
    let best = "", most = -1;
    for (const p of data.sections[i].text) {
      const words = new Set(helpTokens(p, stop));
      let m = 0;
      for (const [t, w] of terms) if (words.has(t)) m += w;
      if (m > most) [best, most] = [p, m];
    }
    return { section: i, passage: best };
  });
}

if (typeof document !== "undefined") {
  const field = document.getElementById("q");
  const list = document.getElementById("found");
  const show = () => {
    const q = field.value.trim();
    list.textContent = "";
    document.body.classList.toggle("asked", q !== "");
    if (!q) return;
    const hits = helpSearch(HELP_INDEX, q, 8);
    if (!hits.length) list.append(Object.assign(document.createElement("p"), { textContent: list.dataset.none }));
    for (const h of hits) {
      const s = HELP_INDEX.sections[h.section];
      const a = Object.assign(document.createElement("a"), { href: s.url });
      const same = s.heading === s.title;
      a.append(Object.assign(document.createElement("b"), { textContent: same ? s.title : s.title + " – " + s.heading }));
      a.append(Object.assign(document.createElement("span"), { textContent: h.passage }));
      a.addEventListener("click", () => { field.value = ""; show(); });
      list.append(a);
    }
  };
  field.addEventListener("input", show);
  show();
} else if (typeof module !== "undefined") {
  module.exports = { helpSearch, helpTokens };
}
