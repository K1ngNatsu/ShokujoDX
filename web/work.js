// The workers of the page (ADR 0391, crates/emb-app/src/web/work.rs).

// `told(kind, value)`: "done" with the packed result, "step" with the counts
// of the progress, or "stopped" with the error (the worker is gone then).
export const work = {
  start(told) {
    const worker = new Worker("./worker.js?v=@VERSION@", { type: "module" });
    worker.onmessage = ({ data }) => told(data.kind, data.value);
    worker.onerror = (e) => told("stopped", String(e.message ?? "the worker did not start"));
    worker.postMessage({ module: window.shokujodxModule });
    return {
      run: (name, how, bytes) => worker.postMessage({ name, how, bytes }, [bytes.buffer]),
      stop: () => worker.terminate(),
    };
  },
};
