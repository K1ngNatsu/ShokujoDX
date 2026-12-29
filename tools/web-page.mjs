// The page of the web version in a real browser: the sizes of the screens,
// touch, pen, keys, clipboard, text input of Japanese and German, zoom of the
// browser, fonts that come when they are needed, offline use and an update of
// an open page.
//
// Use:  node tools/web-page.mjs [<folder>] [--browser chromium|edge|firefox|webkit]
//       [--shots <folder>] [--only <part of a name>]
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, Page, SETTINGS, args, browser, serve, sleep, tests } from "./web-harness.mjs";

const { folder, name, shots } = args(join(ROOT, "target", "web"));
if (shots) mkdirSync(shots, { recursive: true });
const DESIGNS = join(ROOT, "packaging", "test");
const server = await serve([folder, DESIGNS]);
const b = await browser(name);
const chromium = name === "chromium" || name === "edge";
const { test, done } = tests(name);
const size = { width: 1280, height: 800 };
const shot = (p, n) => (shots ? p.shot(join(shots, `${name}-${n}.jpg`)) : null);
const run = async (p, id) => {
  await p.page.evaluate((id) => (window.shokujodxRun = id), id);
  await p.page.mouse.move(300 + Math.random() * 20, 400);
  await p.page.waitForFunction("window.shokujodxRun === undefined", null, { timeout: 20000, polling: 20 });
  await sleep(400);
};

const SCREENS = {
  desktop: { viewport: size },
  tablet: { viewport: { width: 1180, height: 820 }, hasTouch: true, touch: true },
  "tablet upright": { viewport: { width: 820, height: 1180 }, hasTouch: true, touch: true },
  "phone 390": { viewport: { width: 390, height: 844 }, hasTouch: true, touch: true },
  "phone 360": { viewport: { width: 360, height: 740 }, hasTouch: true, touch: true },
  "phone on its side": { viewport: { width: 844, height: 390 }, hasTouch: true, touch: true },
};
for (const [screen, { touch, ...how }] of Object.entries(SCREENS)) {
  await test(`the program fits the screen: ${screen}`, async (t) => {
    const mobile = touch && name !== "firefox" ? { isMobile: true } : {};
    const c = await b.newContext({ ...how, ...mobile });
    const p = await Page.open(c, server.base, "?open=two-color-patch.embproj", { settings: null });
    await sleep(1000);
    const v = await p.view();
    const [z, , w, h] = v.egui;
    t.ok(Math.abs(w * z - how.viewport.width) < 2 && Math.abs(h * z - how.viewport.height) < 2, `the program has ${w * z} x ${h * z}`);
    const [x0, y0, x1, y1] = v.canvas;
    t.ok(x0 >= 0 && y0 >= 0 && x1 <= w + 1 && y1 <= h + 1 && x1 - x0 > 0.2 * w && y1 - y0 > 0.25 * h, `the canvas is ${v.canvas}`);
    // (Firefox and WebKit of Playwright on a computer keep a fine pointer.)
    if (touch && chromium) {
      const phone = how.viewport.width < 700;
      t.ok(phone ? v.simple : v.text_scale === 1.25, "the first visit has the controls for fingers");
    }
    t.clean(p);
    await shot(p, "screen-" + screen.replace(/\W+/g, "-"));
    await c.close();
  });
}

// The zoom of the browser: more or fewer points on the same screen. (A
// real scale of the browser: with an emulated one, the browser gives the
// program the wrong size of the canvas.)
if (chromium) {
  for (const [scale, wide, high] of [[0.67, 1910, 1194], [1.5, 853, 533], [2, 1024, 700]]) {
    await test(`the zoom of the browser: ${scale}`, async (t) => {
      const zoomed = await browser(name, { args: ["--force-device-scale-factor=" + scale, `--window-size=${wide},${high}`] });
      const p = await Page.open(await zoomed.newContext({ viewport: null }), server.base, "?open=two-color-patch.embproj");
      await sleep(1000);
      const [z, ppp, w, h] = (await p.view()).egui;
      const [width, height, real] = await p.page.evaluate("[innerWidth, innerHeight, devicePixelRatio]");
      t.ok(Math.abs(real - scale) < 0.02, `the scale is ${real}`);
      t.ok(Math.abs(w * z - width) < 3 && Math.abs(h * z - height) < 3, `the program has ${w * z} x ${h * z} at ${ppp}`);
      await shot(p, "zoom-" + scale);
      t.clean(p);
      await zoomed.close();
    });
  }
}

await test("the keys of the program work, and the browser does not take them", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj");
  await p.clickCanvas();
  const n = (await p.view()).objects;
  await p.key("Control+a");
  t.ok((await p.view()).selected === n, "Ctrl+A selects all");
  await p.key("Control+d");
  await sleep(300);
  t.ok((await p.view()).objects === 2 * n, "Ctrl+D makes copies (no bookmark)");
  await p.key("Control+z");
  await sleep(300);
  t.ok((await p.view()).objects === n, "Ctrl+Z takes them back");
  await p.key("Control+y");
  await sleep(300);
  t.ok((await p.view()).objects === 2 * n, "Ctrl+Y makes them again");
  const taken = await p.page.evaluate(() => {
    const keys = ["s", "o", "p", "f", "k", "g", "u", "d", "0", "="];
    return keys.filter((key) => {
      const e = new KeyboardEvent("keydown", { key, ctrlKey: true, bubbles: true, cancelable: true });
      document.activeElement.dispatchEvent(e);
      return !e.defaultPrevented;
    });
  });
  t.ok(taken.length === 0, `the browser also does Ctrl+ ${taken}`);
  t.clean(p);
  await c.close();
});

await test("copy and paste of objects", async (t) => {
  const c = await b.newContext({ viewport: size, ...(chromium ? { permissions: ["clipboard-read", "clipboard-write"] } : {}) });
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj");
  await p.clickCanvas();
  const n = (await p.view()).objects;
  await p.key("Control+a");
  await p.key("Control+c");
  await sleep(300);
  await p.key("Control+v");
  await sleep(600);
  t.ok((await p.view()).objects === 2 * n, `${(await p.view()).objects} objects after Ctrl+V, ${n} before: ${(await p.view()).message}`);
  t.clean(p);
  await c.close();
});

await test("text with letters of an input method", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "");
  await run(p, "New");
  await run(p, "Tool(Lettering)");
  const v = await p.view();
  if (v.lettering === null) await p.click(((v.canvas[0] + v.canvas[2]) / 2) * v.egui[0], ((v.canvas[1] + v.canvas[3]) / 2) * v.egui[0]);
  await sleep(800);
  t.ok((await p.view()).lettering !== null, "the Lettering window is open");
  await p.key("Control+a");
  await p.page.keyboard.insertText("Grüße");
  await sleep(500);
  t.ok((await p.view()).lettering === "Grüße", `German: ${(await p.view()).lettering}`);
  if (chromium) {
    const cdp = await c.newCDPSession(p.page);
    await p.key("Control+a");
    for (const part of ["に", "にほ", "にほん", "日本"]) {
      await cdp.send("Input.imeSetComposition", { text: part, selectionStart: part.length, selectionEnd: part.length });
      await sleep(150);
    }
    await cdp.send("Input.insertText", { text: "日本" });
    await sleep(700);
    t.ok((await p.view()).lettering === "日本", `Japanese: ${(await p.view()).lettering}`);
    await shot(p, "ime");
  }
  t.clean(p);
  await c.close();
});

if (chromium) {
  await test("two fingers zoom, a pen draws and the palm does nothing", async (t) => {
    const c = await b.newContext({ viewport: { width: 1180, height: 820 }, hasTouch: true, isMobile: true });
    const p = await Page.open(c, server.base, "?stress=20000", { settings: null });
    await sleep(1500);
    const cdp = await c.newCDPSession(p.page);
    const touch = (type, touchPoints) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints });
    const at = (k) => [{ x: 530 - 60 * k, y: 450 + 50 * k, id: 0 }, { x: 650 + 60 * k, y: 450 + 50 * k, id: 1 }];
    const before = await p.view();
    await touch("touchStart", at(0));
    await sleep(120);
    for (let i = 0; i <= 10; i++) {
      await touch("touchMove", at(i / 10));
      await sleep(80);
    }
    await touch("touchEnd", []);
    await sleep(500);
    const after = await p.view();
    t.ok(Math.abs(after.zoom / before.zoom - 2) < 0.25, `the zoom is ${after.zoom / before.zoom}`);
    t.ok(after.undo === before.undo && !after.gesture, "the pinch changes nothing in the design");
    // A pen selects while a palm is on the screen.
    await touch("touchStart", [{ x: 900, y: 700, id: 3, radiusX: 40, radiusY: 40 }]);
    await sleep(200);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1, pointerType: "pen" });
    const [x, y] = after.middles[0] ?? [590, 450];
    await pen("mousePressed", x * after.egui[0], y * after.egui[0]);
    await sleep(100);
    await pen("mouseReleased", x * after.egui[0], y * after.egui[0]);
    await sleep(400);
    await touch("touchEnd", []);
    t.ok(Math.abs((await p.view()).zoom - after.zoom) < 1e-6, "the palm does not move the view");
    t.clean(p);
    await c.close();
  });
}

await test("the program in Japanese has its characters", async (t) => {
  const c = await b.newContext({ viewport: size });
  const got = [];
  c.on("request", (r) => got.push(r.url()));
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj", { settings: { ...SETTINGS, language: "ja" } });
  t.ok(got.some((u) => u.includes("noto-sans-jp")), "the Japanese font came");
  await sleep(500);
  await shot(p, "japanese");
  t.clean(p);
  await c.close();
});

await test("a font comes when it is needed, and is there offline", async (t) => {
  const c = await b.newContext({ viewport: size });
  const from = new Map(server.got);
  const p = await Page.open(c, server.base, "?sw=1");
  const fonts = () => [...server.got.keys()].filter((k) => k.startsWith("/fonts/") && server.got.get(k) !== from.get(k));
  t.ok(fonts().length === 0, `no font before it is needed: ${fonts()}`);
  await run(p, "Fonts");
  await sleep(2500);
  t.ok(fonts().length > 3, `the list brings the fonts that show: ${fonts().length}`);
  await shot(p, "fonts");
  t.ok(fonts().length < 40, `not all fonts: ${fonts().length}`);
  // The parts for offline use.
  const names = readdirSync(join(folder, "fonts"));
  const all = await p.page.evaluate(async (names) => {
    try {
      await shokujodxParts.all(names, () => {});
      return await shokujodxParts.have(names);
    } catch (e) {
      return String(e);
    }
  }, names);
  t.ok(all === names.length, `all fonts are in the browser: ${all} of ${names.length}`);
  // No server: the page and the parts still come.
  const waited = await p.page.evaluate(() => Promise.race([navigator.serviceWorker?.ready.then(() => true), new Promise((r) => setTimeout(r, 60000, false))]));
  t.ok(waited, "the service worker runs");
  if (waited) {
    server.state.down = true;
    try {
      await p.page.reload();
      await p.started();
      await run(p, "Fonts");
      await sleep(1500);
      t.ok(await p.page.evaluate((n) => shokujodxParts.get(n).then((b) => b.length > 1000), names[0]), "a font offline");
      await shot(p, "offline");
    } finally {
      server.state.down = false;
    }
  }
  t.ok(!(await p.stopped()), "the program runs");
  await c.close();
});

await test("a picture of the help comes when a topic shows it", async (t) => {
  const c = await b.newContext({ viewport: size });
  const from = new Map(server.got);
  const p = await Page.open(c, server.base, "?probe=1");
  const got = () => [...server.got.keys()].filter((k) => k.startsWith("/help-pictures/") && server.got.get(k) !== from.get(k));
  t.ok(got().length === 0, `no picture before it is needed: ${got()}`);
  await run(p, "help: getting-started");
  await sleep(2500);
  await shot(p, "help-pictures");
  t.ok(got().length > 0 && got().length < 20, `the topic brings its pictures: ${got().length}`);
  // The samples: the worker makes their pictures, and one with a font that is
  // not in the program opens when the font is here.
  await run(p, "help: stitch-types");
  await sleep(6000);
  await shot(p, "samples");
  await run(p, "sample: try-lettering");
  await p.until("view.objects > 0", 15000);
  await sleep(1500);
  await shot(p, "sample-with-a-font");
  t.clean(p);
  await c.close();
});

await test("the download for offline use keeps the pictures of each language", async (t) => {
  const c = await b.newContext({ viewport: size });
  const p = await Page.open(c, server.base, "?probe=1");
  const kept = (lang) =>
    p.page.evaluate(async (lang) => {
      const all = await (await caches.open("shokujodx-parts")).keys();
      return all.filter((r) => new RegExp(`/help-pictures/${lang}`).test(r.url)).length;
    }, lang);
  const download = async (lang) => {
    await run(p, "language: " + lang);
    await run(p, "all data: offline");
    for (let k = 0, same = 0, last = -1; k < 120 && same < 6; k++) {
      await sleep(500);
      const now = await kept("");
      [last, same] = [now, now === last && now > 0 ? same + 1 : 0];
    }
    return kept(lang + "/");
  };
  const german = await download("de");
  t.ok(german > 10, `the German pictures are here: ${german}`);
  t.ok((await download("ja")) > 10, "the Japanese pictures are here");
  t.ok((await kept("de/")) === german, `the German pictures stay: ${await kept("de/")} of ${german}`);
  t.clean(p);
  await c.close();
});

await test("a save with more than one type of file asks for the type", async (t) => {
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  const p = await Page.open(c, server.base, "?open=two-color-patch.embproj");
  await p.until("view.objects > 0", 15000);
  await run(p, "ExportOutlines");
  t.ok(p.downloads.length === 0, "no file before the choice");
  await shot(p, "type");
  // The buttons are one under the other in the middle; the second is PDF.
  await p.click(640, 398);
  await sleep(1500);
  const name = p.downloads[0]?.suggestedFilename() ?? "nothing";
  t.ok(/\.(pdf|eps|dxf)$/.test(name), `a file of the type that was clicked: ${name}`);
  t.clean(p);
  await c.close();
});

await test("an open page takes a new version, with its design", async (t) => {
  const next = join(ROOT, "target", "web-test", "next-" + name);
  rmSync(next, { recursive: true, force: true });
  mkdirSync(next, { recursive: true });
  cpSync(folder, next, { recursive: true, filter: (f) => !/[\\/]fonts([\\/]|$)/.test(f) });
  const { version } = JSON.parse(readFileSync(join(folder, "version.json"), "utf8"));
  for (const f of ["index.html", "sw.js", "work.js", "version.json"]) {
    if (existsSync(join(next, f))) writeFileSync(join(next, f), readFileSync(join(next, f), "utf8").replaceAll(version, "newer1234567"));
  }
  const c = await b.newContext({ viewport: size, acceptDownloads: true });
  const p = await Page.open(c, server.base, "?letter=Rose&sw=1");
  await p.page.evaluate(() => Promise.race([navigator.serviceWorker?.ready, new Promise((r) => setTimeout(r, 60000))]));
  await sleep(1000);
  try {
    server.state.dirs = [next, DESIGNS];
    t.ok((await p.page.evaluate("shokujodxNewest()")).includes("newer1234567"), "the page sees the new version");
    await p.page.evaluate("void shokujodxUpdate()");
    await p.page.waitForFunction("window.shokujodxBuild?.version === 'newer1234567'", null, { timeout: 120000 });
    await p.started();
    await sleep(1500);
    const v = await p.view();
    t.ok(v.objects === 1, `the design is there after the update (${v.objects} objects, ${v.recovery} to recover)`);
    await shot(p, "update");
  } finally {
    server.state.dirs = [folder, DESIGNS];
  }
  await c.close();
  rmSync(next, { recursive: true, force: true });
});

done();
await b.close();
await server.close();
