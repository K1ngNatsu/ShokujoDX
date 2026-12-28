// The second copy of the program, in a worker (ADR 0391): it makes the
// stitches and does the other long work, so the page goes on
// (crates/emb-app/src/web/work.rs). The page sends the compiled program
// first, then one task at a time.
let ready;
onmessage = async ({ data }) => {
  if (data.module) {
    ready = import(data.glue).then((program) => program.default({ module_or_path: data.module }));
    ready.then(
      () => postMessage({ kind: "ready" }),
      (e) => postMessage({ kind: "absent", value: String(e?.stack ?? e) }),
    );
    return;
  }
  try {
    await ready;
  } catch {
    return;
  }
  try {
    const out = self.shokujodxWork(data.name, data.how, data.bytes);
    postMessage({ kind: "done", value: out }, [out.buffer]);
  } catch (e) {
    postMessage({ kind: "stopped", value: String(e?.stack ?? e) });
  }
};
