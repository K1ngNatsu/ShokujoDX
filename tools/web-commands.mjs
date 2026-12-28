// Runs each command of the program in the web version, one after the other,
// with a design that is selected (docs/design/p15-plan.md, Milestone 3): no
// command may stop the page, and each one either works, asks for a file,
// gives a download or says that it needs the desktop program.
//
// Use:  node tools/web-commands.mjs [<folder of the page>] [--browser <name>]
//       [--only <part of an id>] [--shots <folder>]
//       TABLE=<file>: also writes the results as a table (Markdown)
//       DESIGN=<file>: another design than packaging/test/two-color-patch.embproj
import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { Page, ROOT, args, browser, serve, sleep } from "./web-harness.mjs";

const { name, shots, folder } = args(join(ROOT, "target/web"));
const only = process.env.WEB_TEST_ONLY ?? "";
if (shots) mkdirSync(shots, { recursive: true });
const DESIGN = process.env.DESIGN ?? join(ROOT, "packaging/test/two-color-patch.embproj");
const server = await serve([folder, dirname(DESIGN)]);
const b = await browser(name);
let p, choosers;
const open = async () => {
  const context = await b.newContext({ viewport: { width: 1280, height: 800 }, acceptDownloads: true });
  p = await Page.open(context, server.base, "?open=" + basename(DESIGN));
  choosers = 0;
  p.page.on("filechooser", () => (choosers += 1));
  // The pages that a command opens (the releases, an email).
  context.on("page", (n) => n !== p.page && n.close());
  await sleep(500);
  start = (await p.view()).objects;
};
let start = 0;
// Gives `id` to the program ("" asks for the list of the commands).
const run = async (id) => {
  await p.page.evaluate((id) => (window.shokujodxRun = id), id);
  await p.page.mouse.move(640 + Math.random() * 20, 700);
  await p.page.waitForFunction("window.shokujodxRun === undefined", null, { timeout: 20000, polling: 20 });
};
await open();
await run("list");
const list = JSON.parse(await p.page.evaluate("window.shokujodxCommands"));
const seen = new Set();
const rows = [];
const WORDS = {
  works: "Works",
  file: "Works: asks for a file (upload)",
  download: "Works: gives a download",
  desktop: "Desktop only: says so",
  off: "Off with the test design",
  failed: "**Fails**",
};
const count = { works: 0, file: 0, download: 0, desktop: 0, off: 0, failed: 0 };
for (const [id, title] of list) {
  if (seen.has(id) || !id.includes(only)) continue;
  seen.add(id);
  await p.key("Escape");
  await p.key("Escape");
  await run("Undo");
  await run("SelectAll");
  // A command before can leave another design, or the kiosk.
  if ((await p.view()).objects !== start) {
    await p.page.context().close();
    await open();
    await run("SelectAll");
  }
  const possible = async () => {
    await run("list");
    return JSON.parse(await p.page.evaluate("window.shokujodxCommands")).find((c) => c[0] === id)?.[2];
  };
  // Many commands are for one object of a kind: try some of them.
  let can = await possible();
  for (const m of can ? [] : (await p.view()).middles.slice(0, 12)) {
    await p.click(m[0], m[1]);
    if ((can = await possible())) break;
  }
  let how = "off";
  if (can) {
    const before = [choosers, p.downloads.length, p.bad.length];
    try {
      await run(id);
      await sleep(350);
      for (let i = 0; i < 40 && (await p.view()).waits; i++) await sleep(500);
      const v = await p.view();
      how =
        (await p.stopped()) || p.bad.length > before[2] ? "failed"
        : /desktop program/.test(v.message ?? "") ? "desktop"
        : choosers > before[0] ? "file"
        : p.downloads.length > before[1] ? "download"
        : "works";
      if (how !== "works") console.log(how.padEnd(9), id, "|", title, "|", how === "failed" ? p.bad.slice(before[2]).join(" ").slice(0, 300) : v.message);
      if (shots) await p.shot(join(shots, id.replace(/\W+/g, "-") + ".jpg"));
    } catch (e) {
      how = "failed";
      console.log("failed   ", id, "|", title, "|", String(e).split("\n")[0]);
    }
  }
  count[how] += 1;
  rows.push([title, id, how]);
  if (how === "failed") {
    await p.page.context().close();
    await open();
  }
}
console.log(JSON.stringify(count));
if (process.env.TABLE) {
  const lines = rows.sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([title, id, how]) => `| ${title} | \`${id}\` | ${WORDS[how]} |`);
  writeFileSync(process.env.TABLE, ["| Command | Id | In the browser |", "| --- | --- | --- |", ...lines, ""].join("\n"));
}
process.exitCode = count.failed ? 1 : 0;
await b.close();
await server.close();
