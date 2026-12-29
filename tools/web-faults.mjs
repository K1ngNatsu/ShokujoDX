// What can go wrong around the web version (the independent audit of phase
// P15): a storage with no room, a damaged import, a worker that does not
// start or stops, fonts that do not come, an old page with a new version on
// the server, a tab that ends, two tabs.
//
// Use:  node tools/web-faults.mjs [<folder>] [--browser chromium|edge|firefox|webkit]
//       [--shots <folder>] [--only <part of a name>]
//       TRIAL=<folder of an older build>: also the settings of that version
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateRawSync } from "node:zlib";
import { ROOT, Page, args, browser, serve, sleep, tests } from "./web-harness.mjs";

const { folder, name, shots } = args(join(ROOT, "target", "web"));
if (shots) mkdirSync(shots, { recursive: true });
const SAMPLE = join(ROOT, "packaging", "test", "two-color-patch.embproj");
const server = await serve([folder, join(ROOT, "packaging", "test")]);
const b = await browser(name);
const { test, done } = tests(name);
const size = { width: 1280, height: 800 };
const shot = (p, n) => (shots ? p.shot(join(shots, `${name}-${n}.jpg`)) : null);
const run = async (p, id) => {
  await p.page.evaluate((id) => (window.shokujodxRun = id), id);
  await p.page.mouse.move(300 + Math.random() * 20, 700);
  await p.page.waitForFunction("window.shokujodxRun === undefined", null, { timeout: 20000, polling: 20 });
  await sleep(300);
};
// What the storage of the browser has (not the memory of the page).
const stored = (page) => page.evaluate(async () => {
  const db = await new Promise((ok, no) => {
    const r = indexedDB.open("shokujodx");
    r.onsuccess = () => ok(r.result);
    r.onerror = () => no(r.error);
  });
  const s = db.transaction("files").objectStore("files");
  const all = (r) => new Promise((ok) => (r.onsuccess = () => ok(r.result)));
  const [names, files] = [all(s.getAllKeys()), all(s.getAll())];
  const out = {};
  const [n, f] = [await names, await files];
  n.forEach((k, i) => (out[k] = f[i].bytes ? new TextDecoder().decode(f[i].bytes) : null));
  db.close();
  return out;
});
const hide = (p) => p.page.evaluate(() => {
  Object.defineProperty(document, "hidden", { value: true, configurable: true });
  document.dispatchEvent(new Event("visibilitychange"));
  delete document.hidden;
});
const upload = async (p, start, what) => {
  const wait = p.page.waitForEvent("filechooser", { timeout: 15000 });
  await start();
  await (await wait).setFiles(what);
};
// A zip file of [name, text].
const zip = (files) => {
  const out = [];
  const central = [];
  let at = 0;
  for (const [n, text] of files) {
    const data = Buffer.from(text);
    const packed = deflateRawSync(data);
    const head = Buffer.alloc(26);
    head.writeUInt16LE(20, 0);
    head.writeUInt16LE(0x800, 2);
    head.writeUInt16LE(8, 4);
    head.writeUInt32LE(crc32(data), 10);
    head.writeUInt32LE(packed.length, 14);
    head.writeUInt32LE(data.length, 18);
    head.writeUInt16LE(Buffer.byteLength(n), 22);
    const local = Buffer.concat([Buffer.from("PK\x03\x04"), head, Buffer.from(n), packed]);
    const tail = Buffer.alloc(14);
    tail.writeUInt32LE(at, 10);
    central.push(Buffer.concat([Buffer.from("PK\x01\x02\x14\0"), head, tail, Buffer.from(n)]));
    out.push(local);
    at += local.length;
  }
  const c = Buffer.concat(central);
  const end = Buffer.alloc(18);
  end.writeUInt16LE(files.length, 4);
  end.writeUInt16LE(files.length, 6);
  end.writeUInt32LE(c.length, 8);
  end.writeUInt32LE(at, 12);
  return Buffer.concat([...out, c, Buffer.from("PK\x05\x06"), end]);
};
const MARK = ["ShokujoDX data.txt", "x"];
const dataFile = (files) => ({ name: "data.zip", mimeType: "application/zip", buffer: zip([MARK, ...files]) });
// The page has no room for more files.
const noRoom = (c) => c.addInitScript(() => {
  navigator.storage.estimate = async () => ({ quota: 1e9, usage: self.fullNow ? 1e9 : 0 });
});

if (process.env.TRIAL) {
  await test("the settings of the trial stay", async (t) => {
    const c = await b.newContext({ viewport: size });
    const page = await c.newPage();
    server.state.dirs = [process.env.TRIAL, join(ROOT, "packaging", "test")];
    await page.goto(server.base + "?probe=1");
    await page.waitForFunction("window.shokujodxLoadMs !== undefined && localStorage.getItem('shokujodx-settings')", null, { timeout: 120000 });
    await sleep(2000);
    await page.evaluate(() => {
      const s = JSON.parse(localStorage.getItem("shokujodx-settings"));
      Object.assign(s, { language: "de", machine: "generic", text_scale: 1.2, simple_mode: false });
      s.shortcuts = s.shortcuts ?? {};
      localStorage.setItem("shokujodx-settings", JSON.stringify(s));
      addEventListener("pagehide", () => localStorage.setItem("shokujodx-settings", JSON.stringify(s)));
    });
    const before = JSON.parse(await page.evaluate("localStorage.getItem('shokujodx-settings')"));
    server.state.dirs = [folder, join(ROOT, "packaging", "test")];
    await page.goto(server.base + "?probe=1&new");
    const p = Object.assign(new Page(), { page, bad: [], downloads: [] });
    await p.started();
    await sleep(1500);
    const v = await p.view();
    t.ok(v.language === "de" && Math.abs(v.text_scale - 1.2) < 1e-6, `the program has them: ${v.language} ${v.text_scale}`);
    const now = JSON.parse((await stored(page))["/ShokujoDX/settings.json"] ?? "{}");
    const lost = Object.keys(before).filter((k) => !(k in now));
    t.ok(!lost.length, `in the storage, and not lost: ${lost}`);
    t.ok(!(await page.evaluate("localStorage.getItem('shokujodx-settings')")), "one place only");
    await c.close();
  });
}

await test("with no room, Save still gives the file", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  await noRoom(c);
  await c.addInitScript("self.fullNow = true");
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.clickCanvas();
  await p.key("Control+s");
  await sleep(500);
  await p.key("Enter");
  await sleep(2000);
  await shot(p, "no-room");
  t.ok(p.downloads.length === 1, `the design goes out: ${p.downloads.length}, ${(await p.view()).notice} ${(await p.view()).message}`);
  await c.close();
});

await test("an import that fails changes nothing, and later work stays", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  await noRoom(c);
  const p = await Page.open(c, server.base);
  await upload(p, () => p.command("Open…"), SAMPLE);
  await p.until("view.objects > 0");
  await sleep(800);
  const design = "/Designs/two-color-patch.embproj";
  const old = (await stored(p.page))[design];
  t.ok(old?.length > 1000, "the design is in the storage");
  // The last file cannot be put: a file is in the place of its folder.
  await upload(p, () => run(p, "all data: import"), dataFile([["Designs/two-color-patch.embproj", "other"], ["Designs/two-color-patch.embproj/x", "x"]]));
  await sleep(2000);
  const now = (await stored(p.page).catch(() => ({})))[design];
  t.ok(now === old, `the design of before is there: ${now?.length}`);
  t.ok((await p.view())?.message, "the program says why");
  // The storage fails at the end of an import.
  await p.page.evaluate(() => {
    self.realPut = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = () => {
      throw new DOMException("full", "QuotaExceededError");
    };
  });
  await upload(p, () => run(p, "all data: import"), dataFile([["Designs/new.embproj", "new"]]));
  await sleep(2000);
  await p.page.evaluate(() => {
    IDBObjectStore.prototype.put = self.realPut;
    shokujodxDisk.put("/Designs/later.txt", new Uint8Array([65]));
  });
  await sleep(1000);
  t.ok((await stored(p.page))["/Designs/later.txt"] === "A", "a write after it goes in the storage");
  await c.close();
});

await test("Delete All that fails deletes nothing, and later work stays", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base);
  await upload(p, () => p.command("Open…"), SAMPLE);
  await p.until("view.objects > 0");
  await sleep(500);
  await p.page.evaluate(() => {
    self.realClear = IDBObjectStore.prototype.clear;
    IDBObjectStore.prototype.clear = () => {
      throw new DOMException("no", "UnknownError");
    };
  });
  await run(p, "all data: delete");
  await sleep(1000);
  await p.page.evaluate(() => shokujodxDisk.put("/Designs/later.txt", new Uint8Array([65])));
  await sleep(800);
  const all = await stored(p.page);
  t.ok(all["/Designs/two-color-patch.embproj"] && all["/Designs/later.txt"] === "A", `the storage has: ${Object.keys(all)}`);
  await c.close();
});

await test("a connection to the storage that ends starts again", async (t) => {
  const c = await b.newContext({ viewport: size });
  // As Safari does it to a page that was in the back.
  await c.addInitScript(() => {
    const real = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...a) {
      if (self.ended) this.close();
      self.ended = false;
      return real.apply(this, a);
    };
  });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.page.evaluate(() => {
    self.ended = true;
    shokujodxDisk.put("/Designs/later.txt", new Uint8Array([65]));
  });
  await sleep(1500);
  t.ok(JSON.parse(await p.page.evaluate("shokujodxDisk.state()")).problem === "", "the storage works");
  t.ok((await stored(p.page))["/Designs/later.txt"] === "A", "the file is in it");
  await c.close();
});

await test("a tab can save after another tab deleted all", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  const p = await Page.open(c, server.base, "?letter=Rose");
  const q = await Page.open(c, server.base);
  const load = q.page.waitForEvent("load");
  await run(q, "all data: delete");
  await load;
  await sleep(1000);
  await p.page.bringToFront();
  await p.clickCanvas();
  await p.key("Control+s");
  await sleep(500);
  await p.key("Enter");
  await sleep(1500);
  t.ok(p.downloads.length === 1 && !(await p.view()).notice, `saved: ${p.downloads.length} ${(await p.view()).notice}`);
  t.ok(Object.keys(await stored(p.page)).some((f) => /^\/Designs\/.*embproj/.test(f)), "and in the storage");
  await c.close();
});

await test("the file of the computer has the last save, and only of its design", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base);
  const got = await p.page.evaluate(async () => {
    let file = "";
    const waits = [400, 10, 10];
    const handle = {
      queryPermission: async () => "granted",
      createWritable: async () => {
        const wait = waits.shift();
        let text;
        return { write: async (b) => (text = new TextDecoder().decode(b)), close: () => new Promise((ok) => setTimeout(() => ok((file = text)), wait)) };
      },
    };
    const bytes = (s) => new TextEncoder().encode(s);
    const disk = shokujodxDisk;
    disk.put("/Designs/r.embproj", bytes("1"));
    disk.link("/Designs/r.embproj", handle);
    await Promise.all(["one", "two", "three"].map((s) => disk.give("/Designs/r.embproj", "r.embproj", bytes(s))));
    const last = file;
    disk.remove("/Designs/r.embproj");
    disk.put("/Designs/r.embproj", bytes("2"));
    await disk.give("/Designs/r.embproj", "r.embproj", bytes("another design"));
    return [last, file];
  });
  t.ok(got[0] === "three", `the last save: ${got[0]}`);
  t.ok(got[1] === "three", `another design of the same name: ${got[1]}`);
  await c.close();
});

await test("a hostile import stays in its folders", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base);
  const names = ["../evil.txt", "Designs/../ShokujoDX/../evil2.txt", "/etc/evil3", "Designs/<img src=x onerror=self.hacked=1>.embproj", "Designs//double.embproj", "Designs", "Other/x", "ShokujoDX", "Designs/ok.embproj"];
  const load = p.page.waitForEvent("load");
  await upload(p, () => run(p, "all data: import"), dataFile(names.map((n) => [n, "{}"])));
  await load;
  await p.started();
  await sleep(1000);
  const all = Object.keys(await stored(p.page));
  t.ok(all.includes("/Designs/ok.embproj") && all.includes("/Designs/double.embproj"), `the good files: ${all}`);
  t.ok(all.every((f) => /^\/(Designs|ShokujoDX)(\/|$)/.test(f)) && !all.some((f) => /evil/.test(f)), `only the two folders: ${all}`);
  t.ok(!(await p.page.evaluate("self.hacked")), "no script ran");
  await c.close();
});

await test("a link cannot open a file of another site", async (t) => {
  const c = await b.newContext({ viewport: size });
  let asked = 0;
  const cors = { "access-control-allow-origin": "*" };
  await c.route(/^https?:\/\/other\.test/, (r) => ((asked += 1), r.fulfill({ headers: cors, body: readFileSync(SAMPLE) })));
  for (const url of ["http://other.test/x.embproj", "//other.test/x.embproj"]) {
    const p = await Page.open(c, server.base, "?open=" + url, { objects: false });
    await sleep(1500);
    t.ok(!asked && !(await p.view()).objects, `nothing from ${JSON.stringify(url)}`);
    await p.page.close();
  }
  await c.close();
});

await test("an import keeps the open design that is not saved", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?letter=Rose");
  const load = p.page.waitForEvent("load");
  await p.page.evaluate("history.replaceState(null, '', '?probe=1')");
  await upload(p, () => run(p, "all data: import"), dataFile([["Designs/ok.embproj", "{}"]]));
  await load;
  await p.started();
  await sleep(1500);
  const v = await p.view();
  t.ok(v.objects > 0 || v.recovery > 0, `the design or the question: ${v.objects} ${v.recovery}`);
  await c.close();
});

await test("a tab that ends after it was in the back loses nothing", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await hide(p);
  // The page shows again, and its heartbeat comes.
  for (let i = 0; i < 34; i++) {
    await p.page.mouse.move(400 + i, 600);
    await sleep(1000);
  }
  const files = await stored(p.page);
  const sessions = Object.entries(files).filter(([k, v]) => k.endsWith("session.json") && v).map(([, v]) => JSON.parse(v));
  t.ok(sessions.some((s) => s.docs?.length || s.closed?.tabs?.length), `the session knows the design: ${JSON.stringify(sessions)}`);
  await c.close();
});

await test("a late look of another tab does not take a change back", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base);
  const got = await p.page.evaluate(async () => {
    const say = new BroadcastChannel("shokujodx");
    const text = () => new TextDecoder().decode(shokujodxDisk.read("/Designs/x"));
    let bad = 0;
    for (let i = 0; i < 60; i++) {
      shokujodxDisk.put("/Designs/x", new TextEncoder().encode("old" + i));
      await shokujodxDisk.flush();
      say.postMessage({ paths: ["/Designs/x"] });
      for (let k = 0; k < i % 6; k++) await new Promise((r) => { const m = new MessageChannel(); m.port1.onmessage = r; m.port2.postMessage(0); });
      shokujodxDisk.put("/Designs/x", new TextEncoder().encode("new" + i));
      shokujodxDisk.flush();
      await new Promise((r) => setTimeout(r, 25));
      if (text() !== "new" + i) bad += 1;
    }
    return bad;
  });
  t.ok(got === 0, `${got} of 60 changes went back`);
  await c.close();
});

// The worker.
const many = "?stress=20000";
// A design with so many objects that the worker makes its stitches.
// `true`: the canvas has the stitches of all of them.
const larger = async (p) => {
  await p.until("view.stitches > 100");
  const { objects, stitches } = await p.view();
  for (let i = 0; i < 6 && (await p.view()).objects <= 60; i++) {
    await run(p, "SelectAll");
    await run(p, "Duplicate");
  }
  await sleep(4000);
  const now = await p.view();
  return now.stitches > (0.8 * stitches * now.objects) / objects;
};
await test("a browser that cannot draw says so", async (t) => {
  const context = await b.newContext({ viewport: size });
  const page = await context.newPage();
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "gpu", { value: undefined });
    HTMLCanvasElement.prototype.getContext = () => null;
  });
  await page.goto(server.base);
  await page.waitForFunction("document.getElementById('status')?.textContent.includes('WebGL')", null, { timeout: 60000 });
  await sleep(500);
  t.ok(await page.evaluate("document.getElementById('status').textContent.includes('WebGL')"), "the reason stays");
  await context.close();
});

await test("with no worker, the page does the work", async (t) => {
  const c = await b.newContext({ viewport: size });
  await c.addInitScript(() => {
    self.Worker = class { constructor() { throw new Error("no workers here"); } };
  });
  const p = await Page.open(c, server.base, many);
  await run(p, "SelectAll");
  await run(p, "RecognizeObjects");
  await p.until("!view.waits", 30000).catch(() => {});
  t.ok(!(await p.view()).waits, "Recognize Objects ends");
  await c.close();
});

await test("a worker that does not load does not stop the work", async (t) => {
  const c = await b.newContext({ viewport: size });
  await c.route(/worker\.js/, (r) => r.fulfill({ contentType: "text/javascript", body: "import './not-there.js';" }));
  await c.route(/not-there/, (r) => r.fulfill({ status: 404 }));
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj");
  t.ok(await larger(p), `the design has its stitches: ${(await p.view()).stitches}`);
  await shot(p, "worker-404");
  await c.close();
});

await test("a worker that stops with an error says so", async (t) => {
  const c = await b.newContext({ viewport: size });
  await c.route(/worker\.js/, (r) => r.fulfill({ contentType: "text/javascript", body: "onmessage = ({data}) => data.module ? 0 : postMessage({kind: 'stopped', value: 'out of memory'})" }));
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj");
  const all = await larger(p);
  await shot(p, "worker-stopped");
  const v = await p.view();
  t.ok(all || /could not be made/.test(v.notice), `a word, or the stitches: ${v.stitches} "${v.message}" ${v.notice}`);
  await c.close();
});

await test("Stop works for a job that waits for another one", async (t) => {
  const c = await b.newContext({ viewport: size });
  // The first job never ends.
  await c.route(/worker\.js/, (r) => r.fulfill({ contentType: "text/javascript", body: "onmessage = () => {}" }));
  const p = await Page.open(c, server.base, "?stress=60000");
  await sleep(2000);
  await run(p, "SelectAll");
  await run(p, "RecognizeObjects");
  t.ok((await p.view()).waits, "it waits");
  const n = (await p.view()).objects;
  await p.key("Control+a");
  await p.key("Delete");
  await sleep(300);
  t.ok((await p.view()).objects === n, "no key changes the design behind the window");
  await shot(p, "ask");
  // The check of the machine file was there first: Stop does not wait for it.
  await p.page.mouse.click(size.width / 2 - 32, size.height / 2 + 23);
  await p.until("!view.waits", 5000).catch(() => {});
  t.ok(!(await p.view()).waits, "Stop ends it at once");
  await c.close();
});

// An old page, and the server has a new version.
await test("an open page works on after an update in another tab", async (t) => {
  const next = join(ROOT, "target", "web-test", "newer-" + name);
  rmSync(next, { recursive: true, force: true });
  mkdirSync(next, { recursive: true });
  cpSync(folder, next, { recursive: true, filter: (f) => !/[\\/]fonts([\\/]|$)/.test(f) });
  const { version } = JSON.parse(readFileSync(join(folder, "version.json"), "utf8"));
  for (const f of ["index.html", "sw.js", "work.js", "version.json"]) {
    if (existsSync(join(next, f))) writeFileSync(join(next, f), readFileSync(join(next, f), "utf8").replaceAll(version, "newer1234567"));
  }
  // The program of the new version has other names for its functions.
  const glue = readFileSync(join(next, "emb-app.js"), "utf8");
  writeFileSync(join(next, "emb-app.js"), glue.replaceAll(/__wbg_(\w+?)_[0-9a-f]{16}/g, "__wbg_$1_0000000000000000"));
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?sw=1");
  await p.page.evaluate(() => Promise.race([navigator.serviceWorker?.ready, new Promise((r) => setTimeout(r, 60000))]));
  await sleep(1500);
  try {
    server.state.dirs = [next, join(ROOT, "packaging", "test")];
    await p.page.evaluate(async () => {
      const reg = await navigator.serviceWorker.getRegistration();
      await reg.update();
      const w = reg.installing || reg.waiting;
      if (w) await new Promise((r) => { const f = () => w.state === "activated" && r(); w.addEventListener("statechange", f); f(); });
    });
    await upload(p, () => p.command("Open…"), SAMPLE);
    await p.until("view.objects > 0");
    t.ok(await larger(p), `the design has its stitches: ${(await p.view()).stitches}`);
    await shot(p, "old-page");
    t.clean(p);
  } finally {
    server.state.dirs = [folder, join(ROOT, "packaging", "test")];
  }
  await c.close();
  rmSync(next, { recursive: true, force: true });
});

// The fonts.
await test("a font file that is no font is not kept", async (t) => {
  const c = await b.newContext({ viewport: size });
  let bad = true;
  // The page of a network that asks for a login.
  await c.route(/\/fonts\//, (r) => (bad ? r.fulfill({ contentType: "text/html", body: "<html>log in</html>" }) : r.continue()));
  const p = await Page.open(c, server.base);
  await run(p, "Fonts");
  await sleep(2000);
  t.ok(/did not come/.test((await p.view()).message), `it says so: ${(await p.view()).message}`);
  bad = false;
  const kept = await p.page.evaluate(async () => {
    const cache = await caches.open("shokujodx-parts");
    const out = [];
    for (const k of await cache.keys()) if ((await (await cache.match(k)).arrayBuffer()).byteLength < 1000) out.push(k.url);
    return out;
  });
  t.ok(!kept.length, `not in the browser: ${kept.length}`);
  await c.close();
});

done();
await b.close();
await server.close();
