// The disk of the page (ADR 0390): the files that the program keeps in this
// browser. The program reads and writes them at once, in the memory of the
// page (crates/emb-app/src/web/disk.rs); they go to the storage of the
// browser (IndexedDB) right after, and to the other tabs that are open.
//
// /Uploads and /Downloads are only in memory: a file that the user gave, and
// a file on its way out.

const NAME = "shokujodx";
const inMemory = (path) => /^\/(Uploads|Downloads)(\/|$)/.test(path);
// path -> { bytes: Uint8Array, or null for a folder; modified: ms }
const files = new Map();
let used = 0;
let limit = Infinity;
let db = null;
// Why the storage does not keep the files: "" (it does), "off" or "full".
let problem = "off";
let persisted = false;
// The program gets a frame when something here changes.
let changed = () => {};

const size = (f) => (f?.bytes ? f.bytes.byteLength : 0) + 200;
const done = (request) =>
  new Promise((ok, no) => {
    request.onsuccess = () => ok(request.result);
    request.onerror = () => no(request.error);
  });
const ended = (t) =>
  new Promise((ok, no) => {
    t.oncomplete = () => ok();
    t.onabort = t.onerror = () => no(t.error);
  });

const place = (path, file) => {
  if (!inMemory(path)) used -= files.has(path) ? size(files.get(path)) : 0;
  if (file) {
    files.set(path, file);
    if (!inMemory(path)) used += size(file);
  } else files.delete(path);
};

// The number of the last change of this tab for each path.
let turn = 0;
const changes = new Map();

// The other tabs of the program.
const tabs = "BroadcastChannel" in self ? new BroadcastChannel(NAME) : null;
if (tabs) {
  tabs.onmessage = async ({ data }) => {
    try {
      if (data.paths && db) {
        const seen = turn;
        const store = db.transaction("files").objectStore("files");
        const got = await Promise.all(data.paths.map((p) => done(store.get(p))));
        data.paths.forEach((p, i) => {
          // A file that this tab changed since then keeps the change of this
          // tab, also when the change is on its way to the storage.
          if (waiting.has(p) || (changes.get(p) ?? 0) > seen) return;
          // Delete All in the other tab: this one goes on, with its folders.
          if (!got[i] && files.get(p)?.bytes === null) return;
          place(p, got[i] ?? null);
        });
        changed();
      }
    } catch {}
  };
}

// The connection to the storage.
const connect = async () => {
  const request = indexedDB.open(NAME, 1);
  request.onupgradeneeded = () => {
    request.result.createObjectStore("files");
    request.result.createObjectStore("handles");
  };
  // Another tab with a newer version of the page must not wait for ever.
  const got = await Promise.race([done(request), new Promise((_, no) => setTimeout(no, 5000, new Error("no answer")))]);
  got.onversionchange = () => got.close();
  db = got;
};

// Puts the files `paths` as they are now in the storage.
const keep = async (paths) => {
  const t = db.transaction("files", "readwrite", { durability: "relaxed" });
  const all = ended(t);
  const store = t.objectStore("files");
  for (const p of paths) {
    const f = files.get(p);
    if (f) store.put({ bytes: f.bytes, modified: f.modified }, p);
    else store.delete(p);
  }
  await all;
};

// The changes that wait for the storage: all in one step.
const waiting = new Set();
let timer = 0;
let writing = Promise.resolve();
const write = () => {
  clearTimeout(timer);
  timer = 0;
  if (!db || !waiting.size || closed) return writing;
  const paths = [...waiting];
  waiting.clear();
  writing = (async () => {
    try {
      try {
        await keep(paths);
      } catch (e) {
        if (e?.name === "QuotaExceededError") throw e;
        // A browser can end the connection (Safari does it to a page that
        // was in the back): a new one, one time.
        await connect();
        await keep(paths);
      }
      // (Not when a later write failed while this one went on: its files
      // still wait.)
      if (problem && !waiting.size) {
        problem = "";
        changed();
      }
      tabs?.postMessage({ paths });
    } catch (e) {
      // They are still in memory; the next change tries them again.
      for (const p of paths) waiting.add(p);
      problem = e?.name === "QuotaExceededError" ? "full" : "off";
      changed();
    }
    measure();
  })();
  return writing;
};
// The page loads again with other data: nothing more goes to the storage.
let closed = false;
const later = (path) => {
  if (inMemory(path)) return;
  changes.set(path, ++turn);
  waiting.add(path);
  timer ||= setTimeout(write, 0);
};

// The room that the browser gives: a part of it stays free, so the last
// write of a design does not fail.
const measure = async () => {
  try {
    const { quota, usage } = await navigator.storage.estimate();
    persisted = await navigator.storage.persisted();
    // The files of the page itself (the service worker) use the same room.
    if (quota) limit = Math.max(used, used + 0.9 * (quota - (usage ?? 0)));
  } catch {}
};

// Opens the storage and reads all files. The program starts after it.
export async function openDisk() {
  try {
    await connect();
    const store = db.transaction("files").objectStore("files");
    const [names, all] = await Promise.all([done(store.getAllKeys()), done(store.getAll())]);
    names.forEach((n, i) => place(n, all[i]));
    // Each file has its folders: with a folder that is not there, no list
    // would show the file.
    for (const n of names) {
      for (let at = n.lastIndexOf("/"); at > 0; at = n.lastIndexOf("/", at - 1)) {
        const folder = n.slice(0, at);
        if (!files.has(folder)) place(folder, { bytes: null, modified: Date.now() });
      }
    }
    const kept = db.transaction("handles").objectStore("handles");
    const [of, links] = await Promise.all([done(kept.getAllKeys()), done(kept.getAll())]);
    of.forEach((n, i) => handles.set(n, links[i]));
    problem = "";
  } catch {
    db = null;
    problem = "off";
  }
  for (const p of ["/Uploads", "/Downloads"]) files.set(p, { bytes: null, modified: 0 });
  // The settings of the version before were in another place.
  try {
    const old = localStorage.getItem("shokujodx-settings");
    if (old && !files.has("/ShokujoDX/settings.json")) {
      disk.put("/ShokujoDX", null);
      disk.put("/ShokujoDX/settings.json", new TextEncoder().encode(old));
      await write();
    }
    if (old && !problem) localStorage.removeItem("shokujodx-settings");
  } catch {}
  await measure();
  await findTabs();
}

// Each open tab holds a lock with its number, so a new tab knows which
// sessions of the backups still run (a reload is not one).
const me = crypto.getRandomValues(new Uint32Array(1))[0];
let running = [];
const findTabs = async () => {
  try {
    const { held } = await navigator.locks.query();
    running = held.map((l) => l.name).filter((n) => n.startsWith("tab-")).map((n) => Number(n.slice(4)));
    navigator.locks.request("tab-" + me, () => new Promise(() => {}));
  } catch {}
};

// The files of the user that a design was saved in (Chrome and Edge): the
// path of the design in this browser -> its file on the computer.
const handles = new Map();
// The file of the computer goes with its design: another design with the same
// name, later, must not go in this file.
const unlink = (path) => {
  if (!handles.delete(path)) return;
  try {
    db?.transaction("handles", "readwrite").objectStore("handles").delete(path);
  } catch {}
};
// The last write in the file of each design: two writes at the same time
// could end in the wrong order, and the file would have the older design.
const giving = new Map();

const download = (name, bytes) => {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
};

const under = (path) => (path === "/" ? "/" : path + "/");
export const disk = {
  // [folder (0 or 1), length, ms]
  stat(path) {
    const f = files.get(path);
    return f ? [f.bytes ? 0 : 1, f.bytes?.byteLength ?? 0, f.modified] : null;
  },
  list(path) {
    const at = under(path);
    const out = [];
    for (const p of files.keys()) if (p.startsWith(at) && !p.includes("/", at.length)) out.push(p.slice(at.length));
    return out;
  },
  read: (path) => files.get(path)?.bytes ?? null,
  // "" or why not: "full".
  put(path, bytes) {
    const file = { bytes: bytes && bytes.slice(), modified: Date.now() };
    if (!inMemory(path) && used + size(file) - (files.has(path) ? size(files.get(path)) : 0) > limit) {
      problem = "full";
      return "full";
    }
    place(path, file);
    later(path);
    return "";
  },
  remove(path) {
    unlink(path);
    place(path, null);
    later(path);
  },
  // The state of the storage, for the window of the program (JSON).
  state: () => JSON.stringify({ problem, used, limit: Number.isFinite(limit) ? limit : 0, persisted, me, running }),
  // All that waits goes to the storage now (the page closes or hides).
  flush: write,
  // Import All: puts `all` ([path, bytes or null for a folder], …) in the
  // storage, all of them or none, and nothing after them: the page loads
  // again then. With an error, the page goes on as before.
  async replace(all) {
    if (!db) throw new Error("off");
    const more = all.reduce((n, [path, bytes]) => n + size({ bytes }) - (files.has(path) ? size(files.get(path)) : 0), 0);
    if (used + more > limit) throw new Error("full");
    await write();
    if (waiting.size) await write();
    if (waiting.size) throw new Error(problem);
    closed = true;
    try {
      const t = db.transaction("files", "readwrite");
      const end = ended(t);
      try {
        const store = t.objectStore("files");
        for (const [path, bytes] of all) store.put({ bytes, modified: Date.now() }, path);
      } catch (e) {
        end.catch(() => {});
        t.abort();
        throw e;
      }
      await end;
      tabs?.postMessage({ paths: all.map(([path]) => path) });
    } catch (e) {
      closed = false;
      write();
      throw e?.name === "QuotaExceededError" ? new Error("full") : e;
    }
  },
  // Deletes all files, here, in the storage and in the other tabs, and the
  // embroidery fonts that came (web/parts.js).
  async clear() {
    closed = true;
    await writing;
    const paths = [...files.keys()].filter((p) => !inMemory(p));
    try {
      await caches.delete("shokujodx-parts");
    } catch {}
    if (db) {
      try {
        const t = db.transaction(["files", "handles"], "readwrite");
        t.objectStore("files").clear();
        t.objectStore("handles").clear();
        await ended(t);
      } catch (e) {
        // Nothing is deleted: the page goes on, and keeps what comes.
        closed = false;
        write();
        throw e;
      }
      tabs?.postMessage({ paths });
    }
    waiting.clear();
    files.clear();
    handles.clear();
    used = 0;
  },
  // The user wants the browser to keep the data (it can ask the user).
  async keep() {
    try {
      persisted = await navigator.storage.persist();
    } catch {}
    changed();
  },
  // After the first save of a design. (Firefox asks the user about it: only
  // the window of the data does that.)
  keepQuietly() {
    if (!persisted && !navigator.userAgent.includes("Firefox")) this.keep();
  },
  // The user has work that this browser does not keep: the browser asks
  // before it closes the page.
  unsaved(yes) {
    onbeforeunload = yes ? (e) => e.preventDefault() : null;
  },
  onchange(f) {
    changed = f;
  },
  download,
  // The pictures that the user pastes with the keys go to `f`.
  onPicture(f) {
    addEventListener("paste", async (e) => {
      const file = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
      if (file) f(new Uint8Array(await file.arrayBuffer()));
    });
  },
  // A promise of the picture of the clipboard (PNG bytes), or null.
  async pastePicture() {
    try {
      for (const item of await navigator.clipboard.read()) {
        const type = item.types.find((t) => t.startsWith("image/"));
        if (type) return new Uint8Array(await (await item.getType(type)).arrayBuffer());
      }
    } catch {}
    return null;
  },
  // Asks for the file to save in: a promise of the file, `null` if the user
  // closed the question, `false` if the browser cannot ask now. A browser
  // that has no such question gives `undefined` (and no promise).
  askSave(name, label, ext) {
    if (!self.showSaveFilePicker) return undefined;
    const types = [{ description: label, accept: { "application/x-shokujodx": [ext] } }];
    return showSaveFilePicker({ suggestedName: name, types }).then(
      async (handle) => {
        // The path of the design that is saved in this file already.
        for (const [path, h] of handles) if (files.has(path) && (await h.isSameEntry(handle))) return { name: handle.name, handle, path };
        return { name: handle.name, handle };
      },
      (e) => (e?.name === "AbortError" ? null : false),
    );
  },
  // The design at `path` is saved in the file `handle` of the computer.
  link(path, handle) {
    handles.set(path, handle);
    try {
      db?.transaction("handles", "readwrite").objectStore("handles").put(handle, path);
    } catch {}
  },
  // Gives the saved design to the user: in its file, or as a download. The
  // promise has why the file could not be written ("": it was).
  async give(path, name, bytes) {
    const handle = handles.get(path);
    if (!handle) {
      download(name, bytes);
      return "";
    }
    const before = giving.get(path);
    let ended;
    const mine = new Promise((ok) => (ended = ok));
    giving.set(path, mine);
    try {
      await before;
      // A newer save waits already.
      if (giving.get(path) !== mine) return "";
      const how = { mode: "readwrite" };
      if ((await handle.queryPermission(how)) !== "granted" && (await handle.requestPermission(how)) !== "granted")
        throw new Error("no permission");
      const out = await handle.createWritable();
      await out.write(bytes);
      await out.close();
      return "";
    } catch (e) {
      download(name, bytes);
      return String(e?.message ?? e);
    } finally {
      ended();
      if (giving.get(path) === mine) giving.delete(path);
    }
  },
};
addEventListener("pagehide", write);
