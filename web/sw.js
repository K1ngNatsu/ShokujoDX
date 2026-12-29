// The service worker of the browser version (P15 step 3): it keeps the
// files of one version, so the page works offline and as an app from the
// home screen. tools/build-web.py puts the version in place of @VERSION@
// (a hash of the program); a new version gets a new cache. The new worker
// starts at once and removes the old cache, so the next load of the page
// (a reload) is the new version; a page that is open keeps the program that
// it loaded.
const CACHE = "shokujodx-@VERSION@";
// The files of the page (tools/build-web.py writes the list).
const FILES = @FILES@;
// The size of the program after the browser unpacks it.
const WASM_BYTES = Number("@WASM_BYTES@") || 0;

// Tells the open pages which part of the program came (0 to 1). The page
// of File > Check for Updates > Reload Now shows it in the hoop of its
// loader while the new version downloads (web/index.html).
const tell = async (part) => {
  const pages = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
  for (const page of pages) page.postMessage({ kind: "download", part });
};

// Keeps the program in the cache, and counts its bytes as they come.
const keepCounted = async (cache, request) => {
  const r = await fetch(request);
  if (!r.ok) throw new Error("HTTP " + r.status + " for " + request.url);
  if (!r.body || !WASM_BYTES) return cache.put(request, r);
  const reader = r.body.getReader();
  let got = 0;
  let percent = -1;
  const body = new ReadableStream({
    async pull(controller) {
      const { done, value } = await reader.read();
      if (done) {
        controller.close();
        return;
      }
      got += value.byteLength;
      const now = Math.min(Math.floor((got / WASM_BYTES) * 100), 100);
      if (now !== percent) {
        percent = now;
        tell(now / 100);
      }
      controller.enqueue(value);
    },
  });
  // The body is unpacked: the headers of the packed file (its encoding and
  // length) do not go with it.
  const headers = new Headers(r.headers);
  headers.delete("content-encoding");
  headers.delete("content-length");
  return cache.put(request, new Response(body, { status: r.status, statusText: r.statusText, headers }));
};

self.addEventListener("install", (event) => {
  // The program and its glue have the version in their address: the cache
  // of the browser can give them (the page has just downloaded them, so a
  // first visit downloads them one time). The other files come from the
  // network (the cache of the browser can keep the files of the version
  // before for some minutes).
  const request = (f) => new Request(f, { cache: f.includes("?v=") ? "default" : "reload" });
  const program = (f) => f.includes("_bg.wasm");
  event.waitUntil(
    caches
      .open(CACHE)
      .then((cache) =>
        Promise.all([
          cache.addAll(FILES.filter((f) => !program(f)).map(request)),
          ...FILES.filter(program).map((f) => keepCounted(cache, request(f))),
        ]),
      )
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => /^shokujodx-(?!parts$)/.test(k) && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") return;
  // The fonts and the help pictures that come when they are needed:
  // web/parts.js keeps them. The website of the help (help/) is not a part
  // of the program: it comes from the server each time.
  if (/\/(fonts|help-pictures|help)\//.test(new URL(event.request.url).pathname)) return;
  // The files of this version first; the address of a measure (?stress=)
  // is the page too.
  event.respondWith(caches.match(event.request, { ignoreSearch: true }).then((hit) => hit || fetch(event.request)));
});
