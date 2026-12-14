//! The app and host event loop.
//!
//! This module owns both wasm components and the `dispatch` → `apply` loop. It
//! runs inside a worker by default; `?inline` runs it on the main thread for
//! debugging. Nothing here touches the DOM.

import { init, dispatch } from "./generated/app/files.js";
import { host } from "./generated/host/host.js";

const CALL_BUDGET = 64;

export function createEngine() {
  let context = null;
  let theme = "dark";
  let color = "srgb";
  let chain = Promise.resolve();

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
      });
      if (!reply.ok) throw new Error(await reply.text());
      response = await reply.json();
    } catch (error) {
      response = {
        ok: false,
        payload: [],
        code: "failed",
        message: String(error),
      };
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
      queue.push(...applied.events);
      for (const effect of update.effects) {
        await effectToEvent(effect, queue);
      }
    }
    return current.frame;
  }

  async function start({ viewport, theme: nextTheme, color: nextColor, metrics }) {
    theme = nextTheme ?? theme;
    color = nextColor ?? color;
    context = host.makeContext(viewport, theme, color);
    if (metrics) {
      try {
        host.setMetrics(metrics);
      } catch (error) {
        console.warn("taracea: keeping deterministic text metrics", error);
      }
    }
    const update = init(context);
    let frame = await settle(host.mount(update, context), update.effects);
    // The demo starts with a listing request.
    frame = await settle(
      host.key({
        code: "char",
        text: "r",
        ctrl: true,
        alt: false,
        shift: false,
        meta: false,
      }),
    );
    return frame;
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
      case "composition-start":
        return settle(host.compositionStart());
      case "composition-update":
        return settle(host.compositionUpdate(payload));
      case "composition-end":
        return settle(host.compositionEnd(payload));
      case "pointer":
        return settle(host.pointer(payload.x, payload.y));
      case "click":
        return settle(host.click(payload.x, payload.y));
      case "wheel":
        return settle(host.wheel(payload.x, payload.y, payload.lines));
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
    get context() {
      return context;
    },
    get host() {
      return host;
    },
  };
}
