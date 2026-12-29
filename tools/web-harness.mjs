// The harness of the tests of the web version (roadmap P15, docs/design/
// p15-plan.md): a small web server for a folder, a browser from Playwright,
// and the steps that a test does in the program (a command, a click, a file).
//
// Playwright is not in the repository. The tests look for it in
// target/tools/playwright (with its browsers in target/tools/playwright/
// browsers), then in the usual places of Node:
//   mkdir -p target/tools/playwright && cd target/tools/playwright
//   npm init -y && npm install playwright
//   PLAYWRIGHT_BROWSERS_PATH="$PWD/browsers" npx playwright install chromium firefox webkit

import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createGzip } from "node:zlib";

export const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));
const TOOLS = join(ROOT, "target", "tools", "playwright");
if (!process.env.PLAYWRIGHT_BROWSERS_PATH && existsSync(join(TOOLS, "browsers"))) {
  process.env.PLAYWRIGHT_BROWSERS_PATH = join(TOOLS, "browsers");
}
const playwright = createRequire(existsSync(join(TOOLS, "package.json")) ? join(TOOLS, "x.js") : import.meta.url)("playwright");

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".gif": "image/gif",
  ".jpg": "image/jpeg",
  ".pdf": "application/pdf",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
};

// A web server for the folders `dirs` (the first one that has the file).
// `got` counts the bytes that went out, with gzip as GitHub Pages sends
// them, for each path.
export async function serve(dirs, { gzip = false, port = 0 } = {}) {
  const got = new Map();
  const state = { down: false, dirs };
  const server = createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, "http://x").pathname).replace(/\/$/, "/index.html");
    const file = state.dirs.map((d) => normalize(join(d, path))).find((f) => existsSync(f) && statSync(f).isFile());
    if (state.down) return req.socket.destroy();
    if (!file) {
      res.writeHead(404);
      return res.end("not found");
    }
    const headers = { "Content-Type": TYPES[extname(file)] ?? "application/octet-stream", "Cache-Control": "max-age=600" };
    const packed = gzip && !/\.(png|z|zip|gif|jpg|pdf)$/.test(file);
    if (packed) headers["Content-Encoding"] = "gzip";
    else headers["Content-Length"] = statSync(file).size;
    res.writeHead(200, headers);
    const out = packed ? createReadStream(file).pipe(createGzip({ level: 6 })) : createReadStream(file);
    out.on("data", (d) => got.set(path, (got.get(path) ?? 0) + d.length));
    out.pipe(res);
  });
  await new Promise((r) => server.listen(port, "127.0.0.1", r));
  return { base: `http://localhost:${server.address().port}/`, got, state, close: () => new Promise((r) => { server.close(r); server.closeAllConnections(); }) };
}

// Starts a browser: "chromium", "edge", "firefox" or "webkit".
export async function browser(name = "chromium", options = {}) {
  const kind = name === "edge" ? "chromium" : name;
  const args = kind === "chromium" ? ["--enable-unsafe-webgpu", "--enable-gpu", "--ignore-gpu-blocklist"] : [];
  // The new headless mode of Chromium draws with the graphics card.
  const channel = name === "edge" ? "msedge" : name === "chromium" ? "chromium" : undefined;
  // HEADED=1: with a window. Firefox on Linux with no graphics card has WebGL
  // only then (a CI computer; xvfb-run gives the screen).
  const headless = !process.env.HEADED;
  return playwright[kind].launch({ channel, headless, ...options, args: [...args, ...(options.args ?? [])] });
}

// The settings that a test starts with: no first question, the full ribbon.
export const SETTINGS = { simple_mode: false, machine: "generic", text_scale: 1.0 };

// In the page: each time that the page did not answer for more than 50 ms.
const WATCH = `(() => {
  window.stops = [];
  let last = performance.now();
  const channel = new MessageChannel();
  setInterval(() => channel.port2.postMessage(0), 10);
  channel.port1.onmessage = () => {
    const now = performance.now();
    if (now - last > 50) window.stops.push([Math.round(last), Math.round(now - last)]);
    last = now;
  };
})();`;

export class Page {
  // A page of the program at `base` with the query `query`. `context`: a
  // context of a browser (its storage is that of a new user).
  static async open(context, base, query = "", { settings = SETTINGS, objects = /open=|stress=|letter=/.test(query) } = {}) {
    const p = new Page();
    p.page = await context.newPage();
    p.bad = [];
    p.downloads = [];
    p.page.on("pageerror", (e) => p.bad.push(`exception: ${String(e.stack ?? e).slice(0, 400)}`));
    p.page.on("console", (m) => m.type() === "error" && !/favicon/.test(m.location().url ?? "") && p.bad.push(`console: ${m.text().slice(0, 400)}`));
    p.page.on("download", (d) => p.downloads.push(d));
    await p.page.addInitScript(WATCH);
    // A browser with no window cannot ask for a file: the program asks for
    // the name and gives a download, as in Firefox and Safari.
    await p.page.addInitScript("self.showSaveFilePicker?.toString().includes('[native code]') && delete self.showSaveFilePicker && (self.showSaveFilePicker = undefined)");
    if (settings) {
      await p.page.addInitScript((s) => {
        try {
          localStorage.getItem("shokujodx-settings") ?? localStorage.setItem("shokujodx-settings", s);
        } catch {}
      }, JSON.stringify(settings));
    }
    await p.page.goto(base + (query.includes("probe") ? query : `${query}${query ? "&" : "?"}probe=1`));
    await p.started();
    if (objects) await p.until("view.objects > 0", 60000);
    return p;
  }
  started(ms = 120000) {
    return this.page.waitForFunction("window.shokujodxLoadMs !== undefined && !document.getElementById('loading') && window.shokujodxView", null, { timeout: ms, polling: 50 });
  }
  view() {
    return this.page.evaluate("JSON.parse(window.shokujodxView ?? 'null')");
  }
  // Waits until `test` (an expression with `view`) is true.
  until(test, timeout = 15000) {
    return this.page.waitForFunction(`(() => { const view = JSON.parse(window.shokujodxView ?? 'null'); return view && (${test}); })()`, null, { timeout, polling: 50 });
  }
  async click(x, y) {
    await this.page.mouse.move(x, y);
    await sleep(80);
    await this.page.mouse.down();
    await sleep(60);
    await this.page.mouse.up();
    await sleep(250);
  }
  // A place of the canvas with no object, so the keys go to the canvas.
  async clickCanvas() {
    const v = await this.view();
    const z = v.egui[0];
    await this.click(((v.canvas[0] + v.canvas[2]) / 2) * z, (v.canvas[3] - 30) * z);
  }
  async key(key) {
    await this.page.keyboard.press(key);
    await sleep(120);
  }
  // A command of the program by its name (Ctrl+K).
  async command(name) {
    await this.key("Control+k");
    await sleep(200);
    await this.page.keyboard.insertText(name);
    await sleep(350);
    await this.key("Enter");
    await sleep(300);
  }
  // The longest stops since `from` (ms of the page).
  async stops(from = 0) {
    return (await this.page.evaluate("window.stops")).filter(([t]) => t >= from).map(([, ms]) => ms).sort((a, b) => b - a);
  }
  now() {
    return this.page.evaluate("performance.now()");
  }
  async stopped() {
    return this.page.evaluate("document.body.innerText.includes('stopped because of an error')");
  }
  shot(path) {
    return this.page.screenshot({ path, type: path.endsWith(".png") ? "png" : "jpeg", ...(path.endsWith(".png") ? {} : { quality: 70 }) });
  }
}

// The arguments of a test: the folder of the page, `--browser <name>` and
// `--shots <folder>` for pictures.
export function args(standard) {
  const all = process.argv.slice(2);
  const take = (flag) => {
    const i = all.indexOf(flag);
    return i < 0 ? undefined : all.splice(i, 2)[1];
  };
  const name = take("--browser") ?? "chromium";
  const shots = take("--shots");
  const only = take("--only");
  if (only) process.env.WEB_TEST_ONLY = only;
  return { name, shots, folder: resolve(all[0] ?? standard), rest: all.slice(1) };
}

// A small list of tests: `test(name, f)` runs `f` with `ok(condition, what)`,
// and `done()` ends the program with 1 if one failed.
export function tests(where) {
  let failed = 0;
  return {
    async test(name, f) {
      if (process.env.WEB_TEST_ONLY && !name.includes(process.env.WEB_TEST_ONLY)) return;
      const bad = [];
      const t = {
        ok: (yes, what) => yes || bad.push(what),
        clean: (p) => p.bad.length && bad.push(...p.bad),
      };
      try {
        await f(t);
      } catch (e) {
        bad.push(String(e.stack ?? e).split("\n").slice(0, 4).join("\n"));
      }
      if (bad.length) failed += 1;
      console.log(`${bad.length ? "FAIL" : "ok  "} ${where}: ${name}${bad.map((b) => `\n       ${b}`).join("")}`);
    },
    done() {
      console.log(failed ? `${failed} failed` : "all passed");
      process.exitCode = failed ? 1 : 0;
    },
  };
}
