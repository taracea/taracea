import { init, dispatch } from "./generated/app/files.js";
import { host } from "./generated/host/host.js";

const stage = document.getElementById("stage");
const ime = document.getElementById("ime");
const THEME = "dark";
const COLOR = "srgb";

const PALETTE = [
  ["surface", "surface"],
  ["surface-raised", "surfaceRaised"],
  ["text", "text"],
  ["text-muted", "textMuted"],
  ["accent", "accent"],
  ["accent-text", "accentText"],
  ["danger", "danger"],
  ["focus", "focus"],
  ["selection", "selection"],
  ["disabled", "disabled"],
];

let context = host.makeContext(
  { width: innerWidth, height: innerHeight },
  THEME,
  COLOR,
);
let chain = Promise.resolve();
let renderedRevision = -1;
let lastHover = null;
let hoverElement = null;

// Measures the same font the DOM renders with. The host keeps layout; it only
// consumes the advances and the font box. ASCII is enough for the demo; other
// code points fall back to the deterministic cell width in the host.
function measureTextMetrics() {
  try {
    const context = document.createElement("canvas").getContext("2d");
    if (!context) return null;
    const style = getComputedStyle(document.body);
    context.font = style.font || `${style.fontSize} ${style.fontFamily}`;
    const sample = context.measureText("Mg");
    const ascent =
      sample.fontBoundingBoxAscent ?? sample.actualBoundingBoxAscent;
    const descent =
      sample.fontBoundingBoxDescent ?? sample.actualBoundingBoxDescent;
    if (!Number.isFinite(ascent) || !Number.isFinite(descent)) return null;

    const lineHeight = Number.parseFloat(style.lineHeight) || ascent + descent;
    const height = Math.max(Math.ceil(lineHeight), Math.ceil(ascent + descent));
    const baseline = ascent + (height - (ascent + descent)) / 2;

    const first = 32;
    // Latin-1 and its punctuation cover the demo copy (`·`, `…`, accents).
    // Anything above falls back to the deterministic cell width in the host.
    const last = 0x2ff;
    const advances = [];
    for (let code = first; code <= last; code += 1) {
      advances.push(context.measureText(String.fromCharCode(code)).width);
    }
    const cellWidth = context.measureText("0").width;
    if (!(cellWidth > 0) || !(height > 0)) return null;

    return {
      cellWidth,
      cellHeight: height,
      baseline,
      firstCodepoint: first,
      advances,
    };
  } catch {
    return null;
  }
}

function useMeasuredMetrics(metrics) {
  if (!metrics) return;
  try {
    host.setMetrics(metrics);
  } catch (error) {
    console.warn("taracea: keeping deterministic text metrics", error);
  }
}

function applyPalette(palette) {
  const root = document.documentElement;
  for (const [token, field] of PALETTE) {
    root.style.setProperty(`--${token}`, palette[field]);
  }
}

function point(event) {
  const rect = stage.getBoundingClientRect();
  return { x: event.clientX - rect.left, y: event.clientY - rect.top };
}

function setLocalHover(id) {
  if (hoverElement) hoverElement.classList.remove("hover");
  hoverElement = id == null ? null : document.getElementById(`node-${id}`);
  if (
    hoverElement &&
    hoverElement.dataset.interactive === "true" &&
    !hoverElement.classList.contains("focus")
  ) {
    hoverElement.classList.add("hover");
  }
}

function ariaRole(role) {
  switch (role) {
    case "none":
      return null;
    case "columnheader":
      return "columnheader";
    case "rowheader":
      return "rowheader";
    default:
      return role;
  }
}

function render(next) {
  if (!next || next.revision === renderedRevision) {
    return;
  }
  renderedRevision = next.revision;
  applyPalette(next.palette);
  document.documentElement.style.colorScheme =
    next.theme === "light" ? "light" : "dark";
  document.title = `Taracea · ${next.theme} · ${next.nodes.length} nodes`;
  stage.replaceChildren();

  const byId = new Map();
  const elements = new Map();
  for (const node of next.nodes) {
    byId.set(node.id, node);
  }

  for (const node of next.nodes) {
    // Tech debt: every node is a div with an ARIA role. The host owns focus and
    // input, so native elements stay out until they cannot steal either. See
    // docs/design/web.md#tech-debt.
    const element = document.createElement("div");
    element.className = `node kind-${node.kind} role-${node.role}`;
    element.id = `node-${node.id}`;
    element.dataset.id = node.id;
    element.dataset.kind = node.kind;
    element.dataset.role = node.role;
    if (node.clips) element.classList.add("clips");
    if (node.disabled) element.classList.add("disabled");
    if (node.id === next.focus) element.classList.add("focus");
    element.dataset.interactive = String(
      node.focusable || node.action != null,
    );

    const parent = node.parent == null ? null : byId.get(node.parent);
    const parentX = parent ? parent.rect.x : 0;
    const parentY = parent ? parent.rect.y : 0;
    element.style.left = `${node.rect.x - parentX}px`;
    element.style.top = `${node.rect.y - parentY}px`;
    element.style.width = `${Math.max(0, node.rect.width)}px`;
    element.style.height = `${Math.max(0, node.rect.height)}px`;
    element.style.color = node.style.color;
    if (node.style.background) {
      element.style.background = node.style.background;
    }
    if (node.style.bold) {
      element.style.fontWeight = "600";
    }

    const role = ariaRole(node.role);
    if (role) element.setAttribute("role", role);
    const name = node.label || node.text;
    if (name) element.setAttribute("aria-label", name);
    if (node.disabled) element.setAttribute("aria-disabled", "true");
    if (node.selected != null) {
      element.setAttribute("aria-selected", String(node.selected));
    }
    if (node.checked != null) {
      element.setAttribute("aria-checked", String(node.checked));
    }
    if (node.expanded != null) {
      element.setAttribute("aria-expanded", String(node.expanded));
    }
    if (node.role === "heading") {
      element.setAttribute("aria-level", "2");
    }
    if (node.role === "status") {
      element.setAttribute("aria-live", "polite");
    }

    for (const line of node.lines) {
      const span = document.createElement("div");
      span.className = "line";
      span.textContent = line.text;
      span.style.left = `${line.x - node.rect.x}px`;
      span.style.top = `${line.y - node.rect.y}px`;
      span.style.width = `${Math.max(0, line.width)}px`;
      span.style.height = `${Math.max(0, line.height)}px`;
      element.appendChild(span);
    }
    elements.set(node.id, element);
  }

  for (const node of next.nodes) {
    const element = elements.get(node.id);
    const parent =
      node.parent == null ? null : elements.get(node.parent);
    (parent || stage).appendChild(element);
  }

  if (next.caret) {
    const node = byId.get(next.caret.node);
    const element = elements.get(next.caret.node);
    if (node && element) {
      const caret = document.createElement("div");
      caret.className = "caret";
      caret.style.left = `${next.caret.x - node.rect.x}px`;
      caret.style.top = `${next.caret.y - node.rect.y}px`;
      caret.style.height = `${next.caret.height}px`;
      element.appendChild(caret);
    }
  }

  stage.setAttribute(
    "aria-activedescendant",
    next.focus == null ? "" : `node-${next.focus}`,
  );

  const focused = next.focus == null ? null : byId.get(next.focus);
  if (focused?.kind === "textbox") {
    // Focus a real editable element so the browser runs the IME, and put it
    // where the caret is so the candidate window opens next to it. The host
    // still owns the text, the caret and the scroll.
    const caret = next.caret;
    ime.style.left = `${caret ? caret.x : focused.rect.x}px`;
    ime.style.top = `${caret ? caret.y : focused.rect.y}px`;
    ime.style.height = `${caret ? caret.height : 16}px`;
    if (document.activeElement !== ime) ime.focus({ preventScroll: true });
  } else if (document.activeElement !== stage) {
    stage.focus({ preventScroll: true });
  }

  setLocalHover(lastHover);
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
  let budget = 64;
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

function enqueue(task) {
  chain = chain.then(task).catch((error) => {
    console.error("taracea:", error);
    showError(error);
  });
  return chain;
}

function showError(error) {
  stage.replaceChildren();
  const box = document.createElement("pre");
  box.className = "error";
  box.textContent = `Taracea failed:\n${error}`;
  stage.appendChild(box);
}

function mapKey(event) {
  const base = {
    ctrl: event.ctrlKey,
    alt: event.altKey,
    shift: event.shiftKey,
    meta: event.metaKey,
  };
  switch (event.key) {
    case "Tab":
      return { ...base, code: "tab" };
    case "Enter":
      return { ...base, code: "enter" };
    case " ":
      return { ...base, code: "space" };
    case "Escape":
      return { ...base, code: "escape" };
    case "Backspace":
      return { ...base, code: "backspace" };
    case "Delete":
      return { ...base, code: "delete" };
    case "Insert":
      return { ...base, code: "insert" };
    case "Home":
      return { ...base, code: "home" };
    case "End":
      return { ...base, code: "end" };
    case "PageUp":
      return { ...base, code: "pageup" };
    case "PageDown":
      return { ...base, code: "pagedown" };
    case "ArrowUp":
      return { ...base, code: "up" };
    case "ArrowDown":
      return { ...base, code: "down" };
    case "ArrowLeft":
      return { ...base, code: "left" };
    case "ArrowRight":
      return { ...base, code: "right" };
    default:
      break;
  }
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.key)) {
    return null;
  }
  if (event.key.length === 1) {
    return { ...base, code: "char", text: event.key };
  }
  return null;
}

const RESERVED = new Set(["r", "w", "t", "n", "l", "k"]);

stage.addEventListener("click", (event) => {
  stage.focus();
  const { x, y } = point(event);
  enqueue(async () => {
    render(await settle(host.click(x, y)));
  });
});

stage.addEventListener("mousemove", (event) => {
  const target = event.target.closest?.("[data-id]");
  const id = target ? Number(target.dataset.id) : null;
  if (id === lastHover) return;
  lastHover = id;
  setLocalHover(id);
  const { x, y } = point(event);
  enqueue(async () => {
    render(await settle(host.pointer(x, y)));
  });
});

stage.addEventListener("mouseleave", () => {
  if (lastHover === null) return;
  lastHover = null;
  setLocalHover(null);
  enqueue(async () => {
    render(await settle(host.pointer(-1, -1)));
  });
});

stage.addEventListener(
  "wheel",
  (event) => {
    event.preventDefault();
    const { x, y } = point(event);
    const lines = event.deltaY > 0 ? 1 : -1;
    enqueue(async () => {
      render(await settle(host.wheel(x, y, lines)));
    });
  },
  { passive: false },
);

window.addEventListener("keydown", (event) => {
  if (event.isComposing) return;
  if (
    (event.ctrlKey || event.metaKey) &&
    RESERVED.has(event.key.toLowerCase())
  ) {
    return;
  }
  const input = mapKey(event);
  if (!input) return;
  event.preventDefault();
  enqueue(async () => {
    render(await settle(host.key(input)));
  });
});

// IME composition: the browser owns the pre-edit text, the host owns the
// committed value and the caret. Updates replace the preview in place.
ime.addEventListener("compositionstart", () => {
  enqueue(async () => render(await settle(host.compositionStart())));
});

ime.addEventListener("compositionupdate", (event) => {
  const text = event.data ?? "";
  enqueue(async () => render(await settle(host.compositionUpdate(text))));
});

ime.addEventListener("compositionend", (event) => {
  const text = event.data ?? "";
  ime.value = "";
  enqueue(async () => render(await settle(host.compositionEnd(text))));
});

let resizeTimer = 0;
window.addEventListener("resize", () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    const viewport = { width: innerWidth, height: innerHeight };
    context = host.makeContext(viewport, THEME, COLOR);
    enqueue(async () => {
      render(await settle(host.resize(viewport)));
      const update = dispatch(context, host.contextEvent());
      render(await settle(host.apply(update), update.effects));
    });
  }, 80);
});

enqueue(async () => {
  const viewport = { width: innerWidth, height: innerHeight };
  context = host.makeContext(viewport, THEME, COLOR);
  useMeasuredMetrics(measureTextMetrics());
  const update = init(context);
  let frame = await settle(host.mount(update, context), update.effects);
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
  render(frame);
  stage.focus();
});

// A webfont can finish loading after boot: measure again and relayout with the
// real box. The DOM font is the source of truth.
document.fonts?.ready.then(() => {
  const metrics = measureTextMetrics();
  if (!metrics) return;
  enqueue(async () => {
    useMeasuredMetrics(metrics);
    render(
      await settle(host.resize({ width: innerWidth, height: innerHeight })),
    );
  });
});

// Debug hook for DevTools:
//   taracea.frame       current host frame
//   taracea.host        generated host API
//   taracea.init        app init
//   taracea.dispatch    app dispatch
//   taracea.dump()      pretty-print the frame
window.taracea = {
  host,
  init,
  dispatch,
  settle,
  metrics: measureTextMetrics(),
  get context() {
    return context;
  },
  get frame() {
    return host.current();
  },
  dump() {
    console.log(JSON.stringify(host.current(), null, 2));
  },
};
