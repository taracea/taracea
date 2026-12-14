//! The app and host event loop.
//!
//! This module owns both wasm components and the `dispatch` → `apply` loop. It
//! runs inside a worker by default; `?inline` runs it on the main thread for
//! debugging. Nothing here touches the DOM.

import { init, dispatch } from "./generated/app/files.js";
import { host } from "./generated/host/host.js";

const CALL_BUDGET = 64;
const DEFAULT_CALL_TIMEOUT_MS = 8000;

export function createEngine({ onFrame } = {}) {
  let context = null;
  let theme = "dark";
  let color = "srgb";
  let callTimeout = DEFAULT_CALL_TIMEOUT_MS;
  let chain = Promise.resolve();
  const inFlight = new Set();

  function emit(frame) {
    if (onFrame && frame) {
      onFrame(frame);
    }
  }

  function enqueue(task) {
    const run = chain.then(task);
    chain = run.then(
      () => {},
      () => {},
    );
    return run;
  }

  async function effectToEvent(effect, queue) {
    if (effect.tag !== "call") {
      return;
    }
    const call = effect.val;
    const controller = new AbortController();
    inFlight.add(controller);
    const timer = setTimeout(
      () => controller.abort("timeout"),
      callTimeout,
    );
    let response;
    try {
      const reply = await fetch("/api/call", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          request: call.request,
          op: call.op,
          params: Array.from(call.params),
        }),
        signal: controller.signal,
      });
      if (!reply.ok) throw new Error(await reply.text());
      response = await reply.json();
    } catch (error) {
      const reason = controller.signal.aborted
        ? controller.signal.reason
        : null;
      if (reason === "timeout") {
        response = {
          ok: false,
          payload: [],
          code: "timeout",
          message: `call timed out after ${callTimeout} ms`,
        };
      } else if (reason === "cancel") {
        response = {
          ok: false,
          payload: [],
          code: "cancelled",
          message: "call cancelled",
        };
      } else {
        response = {
          ok: false,
          payload: [],
          code: "failed",
          message: String(error),
        };
      }
    } finally {
      clearTimeout(timer);
      inFlight.delete(controller);
    }
    queue.push(
      host.resultEvent({
        request: call.request,
        ok: response.ok,
        payload: new Uint8Array(response.payload ?? []),
        code: response.code ?? "",
        message: response.message ?? "",
      }),
    );
  }

  // Aborts every call still waiting for the embedder. The event loop turns each
  // abort into an explicit `cancelled` result.
  function cancelPending() {
    for (const controller of inFlight) {
      controller.abort("cancel");
    }
  }

  async function settle(step, effects = []) {
    let current = step;
    const queue = [...step.events];
    for (const effect of effects) {
      await effectToEvent(effect, queue);
    }
    let budget = CALL_BUDGET;
    while (queue.length > 0) {
      if (budget-- <= 0) {
        throw new Error("effects kept producing events");
      }
      const event = queue.shift();
      const update = dispatch(context, event);
      const applied = host.apply(update);
      current = applied;
      // Show the state that is about to wait on the embedder (for example
      // "Loading…") before the call resolves, cancels or times out.
      if (update.effects.some((effect) => effect.tag === "call")) {
        emit(applied.frame);
      }
      queue.push(...applied.events);
      for (const effect of update.effects) {
        await effectToEvent(effect, queue);
      }
    }
    return current.frame;
  }

  async function start({ viewport, theme: nextTheme, color: nextColor, metrics, callTimeout: timeout }) {
    theme = nextTheme ?? theme;
    color = nextColor ?? color;
    if (Number.isFinite(timeout) && timeout > 0) {
      callTimeout = timeout;
    }
    context = host.makeContext(viewport, theme, color);
    if (metrics) {
      try {
        host.setMetrics(metrics);
      } catch (error) {
        console.warn("taracea: keeping deterministic text metrics", error);
      }
    }
    const update = init(context);
    return settle(host.mount(update, context), update.effects);
  }

  async function refresh() {
    return settle(
      host.key({
        code: "char",
        text: "r",
        ctrl: true,
        alt: false,
        shift: false,
        meta: false,
      }),
    );
  }

  async function resize(viewport) {
    context = host.makeContext(viewport, theme, color);
    let frame = await settle(host.resize(viewport));
    const update = dispatch(context, host.contextEvent());
    frame = await settle(host.apply(update), update.effects);
    return frame;
  }

  async function runCommand(name, payload) {
    switch (name) {
      case "key":
        return settle(host.key(payload));
      case "refresh":
        return refresh();
      case "cancel-pending":
        cancelPending();
        return host.current();
      case "composition-start":
        return settle(host.compositionStart());
      case "composition-update":
        return settle(host.compositionUpdate(payload));
      case "composition-end":
        return settle(host.compositionEnd(payload));
      case "paste":
        return settle(host.paste(payload));
      case "cut":
        return settle(host.cut());
      case "pointer":
        return settle(host.pointer(payload.x, payload.y));
      case "click":
        return settle(host.click(payload.x, payload.y));
      case "wheel":
        return settle(host.wheel(payload.x, payload.y, payload.lines));
      case "wheel-h":
        return settle(host.wheelH(payload.x, payload.y, payload.columns));
      case "resize":
        return resize(payload.viewport);
      case "metrics":
        host.setMetrics(payload.metrics);
        return settle(host.resize(payload.viewport));
      default:
        throw new Error(`unknown command: ${name}`);
    }
  }

  return {
    start: (payload) => enqueue(() => start(payload)),
    command: (name, payload) => enqueue(() => runCommand(name, payload)),
    cancelPending,
    frame: () => (context ? host.current() : null),
    get context() {
      return context;
    },
    get host() {
      return host;
    },
  };
}
