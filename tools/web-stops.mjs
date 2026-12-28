// How long the web version does not answer (docs/design/p15-plan.md,
// Milestone 1): each case does one piece of work in the program and prints
// the longest times in which the page answered nothing.
//
// Use:  node tools/web-stops.mjs [<folder of the page> [<filter> [<browser>]]]
//       DESIGNS=<folder>: large.embproj, usual.embproj and photo.png
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { Page, ROOT, browser, serve, sleep } from "./web-harness.mjs";

const [, , DIR = join(ROOT, "target/web"), FILTER = "", NAME = "edge"] = process.argv;
const DESIGNS = process.env.DESIGNS ?? join(ROOT, "target/web-test");
const OUT = join(ROOT, "target/web-test/stops");
mkdirSync(OUT, { recursive: true });
const L = "?open=large.embproj", U = "?open=usual.embproj", D = "?open=large.dst", P = "?open=photo.png";
const all = (p) => p.key("Control+a");
const nudge = async (p) => { for (let i = 0; i < 3; i++) { await p.key("ArrowRight"); await sleep(1500); } };
const cmd = (name, ms = 6000, sel = true) => async (p) => { if (sel) await all(p); await p.command(name); await sleep(ms); };
const CASES = {
  "large: open, flat": [L + "&look=flat", null],
  "large: open, 3D best": [L + "&look=best", null],
  "large: open, 3D good": [L + "&look=good", null],
  "large stitch file: open, 3D": [D + "&look=best", null],
  "usual: open, 3D best": [U + "&look=best", null],
  "large: still, 3D": [L + "&look=best", async () => sleep(3000)],
  "large: select all": [L + "&look=best", async (p) => { await all(p); await sleep(2000); }],
  "large: nudge all, 3D": [L + "&look=best", async (p) => { await all(p); await nudge(p); }],
  "large: nudge one, 3D": [L + "&look=best", async (p) => { const v = await p.view(); await p.click(...v.middles[Math.floor(v.middles.length / 2) + 6]); await nudge(p); }],
  "large: undo, redo": [L + "&look=best", async (p) => { await all(p); await p.key("ArrowRight"); await sleep(5000); p.from = await p.now(); await p.key("Control+z"); await sleep(3000); }],
  "usual: nudge all, 3D": [U + "&look=best", async (p) => { await all(p); await nudge(p); }],
  "usual: nudge one, 3D": [U + "&look=best", async (p) => { const v = await p.view(); await p.click(...v.middles[14]); await nudge(p); }],
  "large file: nudge one": [D + "&look=best", async (p) => { const v = await p.view(); await p.click(...v.middles[14]); await nudge(p); }],
  "large: export DST": [L, cmd("Export", 4000, false)],
  "large: Print Preview": [L, cmd("Print Preview", 6000, false)],
  "usual: Print Preview": [U, cmd("Print Preview", 6000, false)],
  "large: Save Picture": [L, cmd("Save Picture", 6000, false)],
  "large: Output Design": [L, cmd("Output Design", 6000, false)],
  "large: Tilt": [L + "&look=best", cmd("Tilt View", 6000, false)],
  "large: Fabric Shows Through": [L + "&look=best", cmd("Fabric Shows Through", 6000, false)],
  "large: Fewer Color Changes": [L, cmd("Fewer Color Changes", 6000)],
  "large: Quicker to Sew": [L, cmd("Quicker to Sew", 9000)],
  "usual: Quicker to Sew": [U, cmd("Quicker to Sew", 9000)],
  "usual: Branching": [U, cmd("Branching", 9000)],
  "usual: Blends": [U, async (p) => { const v = await p.view(); await p.click(...v.middles[14]); await p.command("Blends"); await sleep(5000); }],
  "usual: Pattern Layout": [U, async (p) => { const v = await p.view(); await p.click(...v.middles[14]); await p.command("Pattern Layout"); await sleep(4000); }],
  "large file: Recognize Objects": [D, cmd("Recognize Objects", 15000)],
  "usual file: Recognize Objects": ["?open=usual.dst", cmd("Recognize Objects", 9000)],
  "large file: Fix Stitches": [D, cmd("Fix Stitches", 6000)],
  "usual: Lettering from Shapes": [U, cmd("Lettering from Shapes", 9000)],
  "usual: Test Swatches": [U, cmd("Test Swatches", 6000)],
  "usual: Density": [U, cmd("Density", 5000, false)],
  "large: Density": [L, cmd("Density", 5000, false)],
  "picture: Picture to Design": [P, async (p) => {
    // The picture, the remove of the background, and each step to the stitches.
    const chooser = p.page.waitForEvent("filechooser", { timeout: 15000 });
    await p.command("Picture to Design");
    await (await chooser).setFiles(join(DESIGNS, "photo.png"));
    await sleep(6000);
    for (let i = 0; i < 5; i++) { await p.page.evaluate("window.shokujodxRun = 'picture: next'"); await p.page.mouse.move(600 + i, 600); await sleep(5000); }
    await p.shot(join(OUT, "picture steps.jpg"));
  }],
  "Lettering window": ["?letter=Hamburg", async (p) => { await p.command("Add Text"); await sleep(6000); }],
  "Fonts window": ["?letter=ABC", cmd("Fonts", 8000, false)],
  "Product": [U, cmd("Product", 6000, false)],
};
const server = await serve([DIR, DESIGNS]);
const b = await browser(NAME);
const cases = Object.entries(CASES).filter(([n]) => new RegExp(FILTER, "i").test(n));
for (const [name, [query, run]] of cases) {
  const context = await b.newContext({ viewport: { width: 1366, height: 768 } });
  try {
    const p = await Page.open(context, server.base, query, { objects: !/photo/.test(query) });
    p.from = 0;
    await sleep(run ? 5000 : 8000);
    if (run) {
      await p.clickCanvas();
      p.from = await p.now();
      await run(p);
    }
    const stops = await p.stops(p.from);
    const v = await p.view();
    const mb = await p.page.evaluate("window.shokujodxMemoryMb()");
    console.log(name.padEnd(34), "stops > 50 ms:", String(stops.length).padStart(3), "longest:", stops.slice(0, 6).join(", ").padEnd(34), `${Math.round(mb)} MB`, v.message.slice(0, 70), p.bad.join(" ## ").slice(0, 300));
    await p.shot(join(OUT, name.replace(/[^\w ]/g, "") + ".jpg"));
  } catch (e) {
    console.log(name.padEnd(34), "FAILED", String(e).slice(0, 200));
  }
  await context.close();
}
await b.close();
await server.close();
