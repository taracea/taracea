import assert from "node:assert/strict";
import { init, dispatch } from "../apps/demo-host/web/generated/app/files.js";
import { host } from "../apps/demo-host/web/generated/host/host.js";

const context = host.makeContext(
  { width: 900, height: 500 },
  "dark",
  "srgb",
);
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function broker(call) {
  const params = JSON.parse(decoder.decode(call.params));
  const path = params.path ?? ".";
  const entries =
    path === "logs"
      ? [{ name: "inner.txt", size: 7, dir: false }]
      : [
          { name: "alpha.txt", size: 6, dir: false },
          { name: "logs", size: 0, dir: true },
        ];
  return encoder.encode(JSON.stringify({ path, entries, truncated: false }));
}

function run(step) {
  let frame = step.frame;
  const queue = [...step.events];
  let budget = 64;
  while (queue.length > 0) {
    assert.ok(budget-- > 0, "event loop");
    const event = queue.shift();
    const update = dispatch(context, event);
    const applied = host.apply(update);
    frame = applied.frame;
    queue.push(...applied.events);
    for (const effect of update.effects) {
      if (effect.tag !== "call") continue;
      const call = effect.val;
      queue.push(
        host.resultEvent({
          request: call.request,
          ok: true,
          payload: broker(call),
          code: "",
          message: "",
        }),
      );
    }
  }
  return frame;
}

function text(frame) {
  return frame.nodes
    .flatMap((node) => node.lines.map((line) => line.text))
    .filter(Boolean);
}

let frame = run(host.mount(init(context), context));
frame = run(
  host.key({
    code: "char",
    text: "r",
    ctrl: true,
    alt: false,
    shift: false,
    meta: false,
  }),
);
assert.ok(text(frame).includes("alpha.txt"), text(frame).join(" | "));
assert.ok(text(frame).includes("logs/"));
assert.equal(
  frame.nodes.find((node) => node.role === "status")?.text,
  "2 entries",
);

const cell = frame.nodes.find((node) =>
  node.lines.some((line) => line.text === "logs/"),
);
assert.ok(cell, "logs row");
frame = run(host.click(cell.rect.x + 4, cell.rect.y + 8));
assert.ok(text(frame).includes("Files · logs"), text(frame).join(" | "));
assert.ok(text(frame).includes("inner.txt"));

const filter = frame.nodes.find((node) => node.role === "textbox");
frame = run(host.click(filter.rect.x + 4, filter.rect.y + 8));
for (const character of ["i", "n"]) {
  frame = run(
    host.key({
      code: "char",
      text: character,
      ctrl: false,
      alt: false,
      shift: false,
      meta: false,
    }),
  );
}
assert.ok(text(frame).includes("in"));
assert.ok(text(frame).includes("inner.txt"));
assert.ok(frame.caret, "caret");

console.log("web wasm smoke: ok");
