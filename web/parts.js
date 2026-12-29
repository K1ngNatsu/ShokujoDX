// The parts of the program that come when they are needed (ADR 0392): the
// embroidery fonts and the pictures of the help (help-pictures/…). A part that
// came stays in this browser, also for the next versions of the program (its
// address has a mark of its bytes).
const CACHE = "shokujodx-parts";
const address = (name) => new URL((name.startsWith("help-pictures/") ? "./" : "./fonts/") + name, location.href).href;
// (A private window can have no cache: each part comes again then.)
const open = async () => {
  try {
    return await caches.open(CACHE);
  } catch {
    return null;
  }
};

// The answer for a part. A network that asks for a login gives its own page
// for each address.
const load = async (url) => {
  const r = await fetch(url);
  if (!r.ok) throw new Error("HTTP " + r.status);
  if (/^text\/html/.test(r.headers.get("content-type") ?? "")) throw new Error("the answer is not the file");
  return r;
};

const computer = new Map();

export const parts = {
  // The bytes of a part.
  async get(name) {
    const cache = await open();
    const url = address(name);
    const kept = await cache?.match(url);
    if (kept) return new Uint8Array(await kept.arrayBuffer());
    const bytes = new Uint8Array(await (await load(url)).arrayBuffer());
    try {
      await cache?.put(url, new Response(bytes));
    } catch {}
    return bytes;
  },
  // The part is damaged: the next question gets it from the network again.
  async forget(name) {
    await (await open())?.delete(address(name));
  },
  // Downloads all parts `names` for work with no internet; `told(done)`
  // after each one. The parts that are not in `keep` go: those of an older
  // version (`keep` has the pictures of each language).
  async all(names, told, keep = names) {
    const cache = await open();
    if (!cache) throw new Error("this browser keeps no files");
    const known = new Set(keep.map(address));
    for (const r of await cache.keys()) if (!known.has(r.url)) await cache.delete(r);
    let done = 0;
    const rest = [...new Set(names.map(address))];
    const line = async () => {
      for (let url; (url = rest.pop()); ) {
        if (!(await cache.match(url))) {
          await cache.put(url, await load(url));
        }
        told(++done);
      }
    };
    await Promise.all([line(), line(), line(), line()]);
  },
  // The fonts of the computer (Chrome and Edge, with the permission of the
  // user): a promise of [[file name, family, style], …] as JSON.
  async computerFonts() {
    for (const f of await queryLocalFonts()) computer.set(f.postscriptName, f);
    return JSON.stringify([...computer.values()].map((f) => [f.postscriptName, f.family, f.style]));
  },
  // The file of one of them.
  async computerFont(name) {
    const f = computer.get(name);
    return f ? new Uint8Array(await (await f.blob()).arrayBuffer()) : null;
  },
  // How many of the parts `names` are in this browser.
  async have(names) {
    const cache = await open();
    if (!cache) return 0;
    const kept = new Set((await cache.keys()).map((r) => r.url));
    return names.filter((n) => kept.has(address(n))).length;
  },
};
