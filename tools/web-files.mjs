// The files of the web version in a real browser: a design opens, saves and
// comes back after a reload, after a crash and in a second tab; the storage
// that is off or full says so.
//
// Use:  node tools/web-files.mjs [<folder>] [--browser chromium|edge|firefox|webkit] [--shots <folder>]
//       (the folder of the page: target/web if not given; see
//       tools/web-harness.mjs for Playwright)
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, Page, args, browser, serve, sleep, tests } from "./web-harness.mjs";

const { folder, name, shots } = args(join(ROOT, "target", "web"));
if (shots) mkdirSync(shots, { recursive: true });
const SAMPLE = join(ROOT, "packaging", "test", "two-color-patch.embproj");
const server = await serve([folder, join(ROOT, "target", "web-test")]);
const b = await browser(name);
const { test, done } = tests(name);
const size = { width: 1280, height: 800 };
const shot = (p, n) => (shots ? p.shot(join(shots, `${name}-${n}.jpg`)) : null);
// The files of the page: path -> bytes.
const files = (p) => p.page.evaluate(() => {
  const all = [];
  const go = (d) => shokujodxDisk.list(d).forEach((n) => {
    const at = (d === "/" ? "/" : d + "/") + n;
    shokujodxDisk.stat(at)[0] ? go(at) : all.push(at);
  });
  go("/");
  return all;
});
// The page goes to the back (another app on a phone).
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

await test("a letter design is saved, and comes back after a reload", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.clickCanvas();
  await p.key("Control+s");
  await sleep(500);
  await shot(p, "save-name");
  await p.key("Enter");
  await sleep(1500);
  await shot(p, "save");
  t.ok(p.downloads.length === 1, `one download: ${p.downloads.map((d) => d.suggestedFilename())}`);
  const text = p.downloads[0] && readFileSync(await p.downloads[0].path(), "utf8");
  t.ok(text?.includes("Rose"), "the download is the design");
  t.ok((await files(p)).some((f) => f.startsWith("/Designs/") && f.endsWith(".embproj")), `in the browser: ${await files(p)}`);
  await p.page.reload();
  await p.started();
  await sleep(1500);
  const v = await p.view();
  await shot(p, "reload");
  t.ok(v.objects > 0, `the design is open again: ${v.objects}`);
  t.clean(p);
  await c.close();
});

await test("the second save goes in the file that the user chose (Chrome and Edge)", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  // The question of the browser cannot be answered here: a file that notes
  // what the page writes.
  await c.addInitScript(() => {
    self.wrote = [];
    self.showSaveFilePicker = async () => ({
      name: "Mine.embproj",
      isSameEntry: async () => false,
      queryPermission: async () => "granted",
      createWritable: async () => ({ write: async (b) => self.wrote.push(new TextDecoder().decode(b)), close: async () => {} }),
    });
  });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.clickCanvas();
  await p.key("Control+s");
  await p.page.waitForFunction("self.wrote.length === 1");
  await p.key("Control+a");
  await p.key("ArrowRight");
  await p.key("Control+s");
  await p.page.waitForFunction("self.wrote.length === 2");
  t.ok(p.downloads.length === 0, "no downloads");
  t.ok((await files(p)).includes("/Designs/Mine.embproj"), `in the browser too: ${await files(p)}`);
  t.clean(p);
  await c.close();
});

await test("a page that crashed gives the work back", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.clickCanvas();
  await hide(p);
  await sleep(1500);
  t.clean(p);
  t.ok((await files(p)).some((f) => f.includes("backups")), "a backup is in the browser");
  // No pagehide: the page goes with no word.
  const q = await c.newPage();
  await p.page.close({ runBeforeUnload: false });
  await sleep(1000);
  const r = Object.assign(new Page(), { page: q, bad: [], downloads: [] });
  await q.goto(server.base + "?probe=1");
  await r.started();
  await sleep(1500);
  await shot(r, "crash");
  const text = await r.view();
  t.ok(text.objects > 0 || text.recovery > 0, `the design or the question: ${text.objects} ${text.recovery}`);
  await c.close();
});

await test("two tabs keep apart", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.clickCanvas();
  await hide(p);
  await sleep(1000);
  const q = await Page.open(c, server.base, "");
  await sleep(1500);
  await shot(q, "second-tab");
  const v = await q.view();
  t.ok(!v.objects && !v.recovery, `the second tab does not take the design of the first: ${v.objects} ${v.recovery}`);
  await q.page.evaluate(() => shokujodxDisk.put("/Designs/x.txt", new Uint8Array([1, 2, 3])));
  await sleep(700);
  t.ok((await files(p)).includes("/Designs/x.txt"), "a file of the second tab shows in the first");
  await c.close();
});

await test("File > Open takes files", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base);
  await upload(p, () => p.command("Open…"), SAMPLE);
  await p.until("view.objects > 0");
  t.ok((await files(p)).includes("/Designs/two-color-patch.embproj"), "the design stays in the browser");
  t.clean(p);
  await c.close();
});

await test("all data go out, are deleted and come back", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  const p = await Page.open(c, server.base);
  const run = (what) => p.page.evaluate((w) => (window.shokujodxRun = w), "all data: " + what).then(() => p.page.mouse.move(600 + Math.random() * 50, 600));
  await upload(p, () => p.command("Open…"), SAMPLE);
  await p.until("view.objects > 0");
  const get = p.page.waitForEvent("download");
  await run("export");
  const zip = await (await get).path();
  const design = "/Designs/two-color-patch.embproj";
  const bytes = () => p.page.evaluate((f) => Array.from(shokujodxDisk.read(f) ?? []).length, design);
  const n = await bytes();
  t.ok(n > 1000, `the design has ${n} bytes`);
  // The page loads again, as on a first visit.
  await Promise.all([p.page.waitForEvent("load"), run("delete")]);
  await p.started();
  t.ok(!(await files(p)).includes(design), `gone: ${await files(p)}`);
  t.ok(!(await p.view()).objects, "no design is open");
  const page = p.page.waitForEvent("load");
  await upload(p, () => run("import"), { name: "data.zip", mimeType: "application/zip", buffer: readFileSync(zip) });
  await page;
  await p.started();
  t.ok((await bytes()) === n, "the design is back to the byte");
  t.clean(p);
  await c.close();
});

await test("a full storage says so", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?letter=Rose");
  await p.page.evaluate(() => {
    IDBObjectStore.prototype.put = () => {
      throw new DOMException("full", "QuotaExceededError");
    };
    shokujodxDisk.put("/Designs/x.txt", new Uint8Array(3));
  });
  await p.until("view.notice", 8000).catch(() => {});
  await shot(p, "full");
  t.ok((await p.view()).notice?.includes("full"), `the notice: ${(await p.view()).notice}`);
  await c.close();
});

await test("no storage says so", async (t) => {
  const c = await b.newContext({ viewport: size });
  await c.addInitScript(() => Object.defineProperty(self, "indexedDB", { get: () => { throw new DOMException("no", "SecurityError"); } }));
  const p = await Page.open(c, server.base, "?letter=Rose");
  await sleep(2500);
  await shot(p, "off");
  t.ok(/keeps no data/.test((await p.view()).notice), `the notice: ${(await p.view()).notice}`);
  t.ok((await p.view()).objects > 0, "the program works");
  await c.close();
});

await b.close();
await server.close();
done();
