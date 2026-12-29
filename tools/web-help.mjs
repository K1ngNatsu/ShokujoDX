// The website of the help beside the web version (ADR 0397): the folder that
// goes on GitHub Pages has both, and neither one stops the other.
//
//   node tools/web-help.mjs [<folder>] [--browser chromium|firefox|webkit]
//       (the folder of the page: target/web if not given; the website is in
//       its folder help)

import { existsSync } from "node:fs";
import { join } from "node:path";
import { ROOT, Page, args, browser, serve, tests } from "./web-harness.mjs";

const { name, folder, shots } = args(join(ROOT, "target", "web"));
if (!existsSync(join(folder, "help", "index.html"))) throw new Error(`no website of the help in ${folder}/help`);
const server = await serve([folder]);
const b = await browser(name);
const { test, done } = tests(name);

// The bad answers and the errors of the pages of a context.
const watch = (c) => {
  const bad = [];
  c.on("response", (r) => r.status() >= 400 && bad.push(`${r.status()} ${r.url()}`));
  c.on("weberror", (e) => bad.push(String(e.error())));
  return bad;
};

for (const lang of ["en", "de", "es", "ja"]) {
  await test(`the pages of the help: ${lang}`, async (t) => {
    const c = await b.newContext({ viewport: { width: 1200, height: 800 } });
    const bad = watch(c);
    const p = await c.newPage();
    for (const page of ["index", "lettering", "stitch-types", "tutorial-badge", "whats-new"]) {
      await p.goto(`${server.base}help/${lang}/${page}.html`);
      t.ok((await p.getAttribute("html", "lang")) === lang, `the language of ${page}`);
      t.ok((await p.locator("main").innerText()).length > 200, `the text of ${page}`);
    }
    // The movie of a tutorial comes when the reader opens it.
    await p.goto(`${server.base}help/${lang}/tutorial-badge.html`);
    await p.locator("details:has(img[src*='movies/']) summary").click();
    await p.waitForFunction(() => [...document.images].some((i) => /movies\//.test(i.src) && i.complete && i.naturalWidth > 0), null, { timeout: 20000 });
    if (shots) await p.screenshot({ path: join(shots, `help-${name}-${lang}.png`) });
    const manual = await c.request.get(`${server.base}help/manual-${lang}.pdf`);
    t.ok(manual.ok() && (await manual.body()).subarray(0, 5).toString() === "%PDF-", "the manual is a PDF");
    t.ok(!bad.length, bad.join("; "));
    await c.close();
  });
}

await test("the search of the help", async (t) => {
  const c = await b.newContext();
  const bad = watch(c);
  const p = await c.newPage();
  await p.goto(`${server.base}help/en/index.html`);
  await p.locator("input[type=search]").fill("thread breaks");
  await p.locator("a[href*='troubleshooting.html#']").first().waitFor({ timeout: 10000 });
  t.ok(!bad.length, bad.join("; "));
  await c.close();
});

await test("the program and the help together, also after the program is kept for offline use", async (t) => {
  const c = await b.newContext({ serviceWorkers: "allow" });
  const p = await Page.open(c, server.base, "?sw=1");
  await p.page.waitForFunction(() => navigator.serviceWorker.controller, null, { timeout: 60000 });
  const h = await c.newPage();
  const bad = watch(c);
  await h.goto(`${server.base}help/en/lettering.html`);
  t.ok(/Lettering/.test(await h.title()), `the page of the help, not the program: ${await h.title()}`);
  t.ok(!(await h.evaluate(async () => (await Promise.all((await caches.keys()).map(async (k) => (await (await caches.open(k)).keys()).map((r) => r.url)))).flat())).some((u) => /\/help\//.test(u)), "the help is not in the files that the program keeps");
  // The way back to the program.
  await h.goto(server.base + "?probe=1");
  await h.waitForFunction("window.shokujodxView", null, { timeout: 60000 });
  t.ok(!bad.length, bad.join("; "));
  t.clean(p);
  await c.close();
});

await b.close();
await server.close();
done();
