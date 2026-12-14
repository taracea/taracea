//! Worker entry: owns the app and host wasm components.
//!
//! The main thread only renders frames and forwards input. Each command is
//! serialized by the engine, and the answer is the committed frame.
//!
//! The engine is imported dynamically: Chromium does not finish module
//! evaluation of a worker whose *static* import graph contains top-level await,
//! and the generated component bindings use it to instantiate the wasm.

let engine = null;

async function instance() {
  if (!engine) {
    const module = await import("./engine.js");
    engine = module.createEngine({
      onFrame: (frame) => self.postMessage({ interim: true, frame }),
    });
  }
  return engine;
}

self.onmessage = async (event) => {
  const { id, cmd, payload } = event.data ?? {};
  try {
    const current = await instance();
    // Cancellation must not queue behind the call it aborts.
    if (cmd === "cancel-pending") {
      current.cancelPending();
      self.postMessage({ id, frame: current.frame() });
      return;
    }
    const frame =
      cmd === "start"
        ? await current.start(payload)
        : await current.command(cmd, payload);
    self.postMessage({ id, frame });
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
