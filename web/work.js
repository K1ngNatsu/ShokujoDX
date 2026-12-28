// The workers of the page (ADR 0391, crates/emb-app/src/web/work.rs).

// `told(kind, value)`: "done" with the packed result, "step" with the counts
// of the progress, "ready" when the program runs there, "stopped" with the
// error (the worker is gone then), or "absent": it did not start at all.

// The files of the worker, from the start of the page. A worker can start
// much later, when the server (or the service worker) has a newer version
// already: its glue does not fit to the program of this page.
const kept = async (file) => {
  const r = await fetch(file + "?v=@VERSION@");
  if (!r.ok) throw new Error("HTTP " + r.status);
  return URL.createObjectURL(new Blob([await r.text()], { type: "text/javascript" }));
};
let files = ["./worker.js?v=@VERSION@", new URL("./emb-app.js?v=@VERSION@", location.href).href];
if (window.Worker) {
  Promise.all([kept("./worker.js"), kept("./emb-app.js")]).then(
    (all) => (files = all),
    () => {},
  );
}

export const work = {
  start(told) {
    const [file, glue] = files;
    const worker = new Worker(file, { type: "module" });
    let ready = false;
    worker.onmessage = ({ data }) => {
      ready ||= data.kind === "ready";
      told(data.kind, data.value);
    };
    worker.onerror = (e) => told(ready ? "stopped" : "absent", String(e.message ?? "the worker did not start"));
    worker.postMessage({ module: window.shokujodxModule, glue });
    return {
      run: (name, how, bytes) => worker.postMessage({ name, how, bytes }, [bytes.buffer]),
      stop() {
        // No late message: it would be the answer for the next task.
        worker.onmessage = worker.onerror = null;
        worker.terminate();
      },
    };
  },
};
