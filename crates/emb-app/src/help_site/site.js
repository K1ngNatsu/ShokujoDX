// The search of the help on the web. It is the search of the program
// (crates/emb-app/src/help.rs: `tokens`, `stem` and `Index::search`) in
// JavaScript, with the index that the program made (search.js of each
// language). There is no server: it also works from a folder of files.
"use strict";

const HELP_FOLD = {};
for (const [to, from] of Object.entries({ ae: "ä", oe: "ö", ue: "ü", ss: "ß", a: "áàâã", e: "éèêë", i: "íìîï", o: "óòôõ", u: "úùû", n: "ñ", c: "ç" }))
  for (const c of from) HELP_FOLD[c] = to;

function helpFold(word) {
  return [...word.toLowerCase()].map((c) => HELP_FOLD[c] ?? c).join("");
}

function helpStem(word) {
  let w = helpFold(word.replace(/^'+|'+$/g, "")).replace(/'s$/, "");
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
  return helpWords(text, stop).map((w) => w[1]);
}

// The words as they are written, and as tokens.
function helpWords(text, stop) {
  const out = [];
  for (const w of text.split(/[^\p{Alphabetic}\p{N}']+/u)) {
    if (!w) continue;
    if (!HELP_CJK.test(w)) {
      if (!stop.has(w.toLowerCase())) out.push([helpFold(w), helpStem(w)]);
      continue;
    }
    // Runs of Japanese give each pair of characters next to each other.
    let run = "";
    const put = () => {
      const c = [...run];
      if (!c.length) return;
      if (!HELP_CJK.test(c[0])) out.push([helpFold(run), helpStem(run)]);
      else if (c.length === 1) out.push([run, run]);
      else for (let i = 1; i < c.length; i++) out.push([c[i - 1] + c[i], c[i - 1] + c[i]]);
      run = "";
    };
    for (const c of w) {
      if (run && HELP_CJK.test(c) !== HELP_CJK.test([...run][0])) put();
      run += c;
    }
    put();
  }
  return out.filter((t) => t[1]);
}

// The number of typing errors between two words, or Infinity if there are
// more than `most`.
function helpErrors(a, b, most) {
  if (Math.abs(a.length - b.length) > most) return Infinity;
  let before = [];
  let last = b.map((_, j) => j).concat(b.length);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) {
      let n = Math.min(last[j - 1] + (a[i - 1] !== b[j - 1]), last[j] + 1, row[j - 1] + 1);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) n = Math.min(n, before[j - 2] + 1);
      row.push(n);
    }
    [before, last] = [last, row];
  }
  return last[b.length] <= most ? last[b.length] : Infinity;
}

// The words of the help that are nearest to a word with a typing error.
function helpNearest(data, word, stem) {
  const ways = [word, stem].map((w) => [...w]).filter((w) => w.length >= 4 && w.every((c) => /\p{Alphabetic}/u.test(c) && !HELP_CJK.test(c)));
  const near = [];
  for (const known in data.df) {
    const k = [...known];
    if (k.length < 3 || HELP_CJK.test(known)) continue;
    const n = Math.min(...ways.map((w) => helpErrors(w, k, w.length < 8 ? 1 : 2)));
    if (n < Infinity) near.push([n, -data.df[known], known]);
  }
  near.sort((a, b) => a[0] - b[0] || a[1] - b[1] || (a[2] < b[2] ? -1 : 1));
  return near.filter((n) => n[0] === near[0][0]).slice(0, 3).map((n) => n[2]);
}

// The places in `data.sections` that answer `q`, the best first.
function helpSearch(data, q, max) {
  const stop = (data.stopSet ??= new Set(data.stop));
  const known = (t) => Object.hasOwn(data.df, t) || data.same.some((g) => g.some((w) => w.includes(t)));
  const terms = new Map();
  for (const [word, stem] of helpWords(q, stop))
    for (const t of known(stem) ? [stem] : helpNearest(data, word, stem)) if (!terms.has(t)) terms.set(t, known(stem) ? 1 : 0.6);
  const asked = new Map(terms);
  for (const group of data.same) {
    const weight = Math.max(0, ...group.filter((w) => w.length).map((w) => Math.min(...w.map((t) => asked.get(t) ?? 0))));
    if (weight > 0) for (const t of group.flat()) if (!terms.has(t)) terms.set(t, 0.5 * weight);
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
  const count = document.getElementById("count");
  // The index of the search is over 1 MB: it comes with the first question.
  let asked = false;
  const load = () => {
    if (asked) return;
    asked = true;
    const s = document.createElement("script");
    s.src = "search.js";
    s.addEventListener("load", () => show());
    s.addEventListener("error", () => { asked = false; });
    document.body.append(s);
  };
  const show = () => {
    const q = field.value.trim();
    list.textContent = "";
    document.body.classList.toggle("asked", q !== "");
    if (!q) return void (count.textContent = "");
    if (typeof HELP_INDEX === "undefined") return load();
    const hits = helpSearch(HELP_INDEX, q, 8);
    if (!hits.length) list.append(Object.assign(document.createElement("p"), { textContent: count.dataset.none }));
    // For a screen reader: the number of the answers, and the first one.
    count.textContent = hits.length ? hits.length + ": " + HELP_INDEX.sections[hits[0].section].heading : count.dataset.none;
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
  field.addEventListener("focus", load);
  show();
} else if (typeof module !== "undefined") {
  module.exports = { helpSearch, helpTokens };
}
