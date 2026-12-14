const stage = document.getElementById("stage");

let state = null;
let queue = Promise.resolve();
let lastMove = 0;

const TOKENS = [
  "surface",
  "surface-raised",
  "text",
  "text-muted",
  "accent",
  "accent-text",
  "danger",
  "focus",
  "selection",
  "disabled",
];

function applyPalette(palette) {
  const root = document.documentElement;
  for (const token of TOKENS) {
    const key = token.replaceAll("-", "_");
    root.style.setProperty(`--${token}`, palette[key]);
  }
}

function point(event) {
  const rect = stage.getBoundingClientRect();
  return { x: event.clientX - rect.left, y: event.clientY - rect.top };
}

function send(event) {
  queue = queue
    .then(async () => {
      const response = await fetch("/api/event", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(event),
      });
      if (!response.ok) {
        throw new Error(await response.text());
      }
      render(await response.json());
    })
    .catch((error) => console.error("taracea:", error));
  return queue;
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
  state = next;
  applyPalette(state.palette);
  document.documentElement.style.colorScheme =
    state.theme === "light" ? "light" : "dark";
  document.title = `Taracea · ${state.theme} · ${state.nodes.length} nodes`;
  stage.replaceChildren();

  const byId = new Map();
  const elements = new Map();
  for (const node of state.nodes) {
    byId.set(node.id, node);
  }

  for (const node of state.nodes) {
    const element = document.createElement("div");
    element.className = `node kind-${node.kind} role-${node.role}`;
    element.id = `node-${node.id}`;
    element.dataset.id = node.id;
    if (node.clips) element.classList.add("clips");
    if (node.disabled) element.classList.add("disabled");
    if (node.id === state.focus) element.classList.add("focus");
    if (
      node.id === state.hover &&
      node.id !== state.focus &&
      (node.focusable || node.action != null)
    ) {
      element.classList.add("hover");
    }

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

  for (const node of state.nodes) {
    const element = elements.get(node.id);
    const parent =
      node.parent == null ? null : elements.get(node.parent);
    (parent || stage).appendChild(element);
  }

  if (state.caret) {
    const node = byId.get(state.caret.node);
    const element = elements.get(state.caret.node);
    if (node && element) {
      const caret = document.createElement("div");
      caret.className = "caret";
      caret.style.left = `${state.caret.x - node.rect.x}px`;
      caret.style.top = `${state.caret.y - node.rect.y}px`;
      caret.style.height = `${state.caret.height}px`;
      element.appendChild(caret);
    }
  }

  stage.setAttribute(
    "aria-activedescendant",
    state.focus == null ? "" : `node-${state.focus}`,
  );
}

function mapKey(event) {
  const base = {
    type: "key",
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

stage.addEventListener("click", (event) => {
  stage.focus();
  const { x, y } = point(event);
  send({ type: "click", x, y });
});

stage.addEventListener("mousemove", (event) => {
  const now = performance.now();
  if (now - lastMove < 40) return;
  lastMove = now;
  const { x, y } = point(event);
  send({ type: "move", x, y });
});

stage.addEventListener(
  "wheel",
  (event) => {
    event.preventDefault();
    const { x, y } = point(event);
    send({ type: "wheel", x, y, lines: event.deltaY > 0 ? 1 : -1 });
  },
  { passive: false },
);

const RESERVED = new Set(["r", "w", "t", "n", "l", "k"]);

window.addEventListener("keydown", (event) => {
  if (
    (event.ctrlKey || event.metaKey) &&
    RESERVED.has(event.key.toLowerCase())
  ) {
    return;
  }
  const mapped = mapKey(event);
  if (!mapped) return;
  event.preventDefault();
  send(mapped);
});

let resizeTimer = 0;
window.addEventListener("resize", () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    send({ type: "resize", width: innerWidth, height: innerHeight });
  }, 80);
});

render({
  theme: "dark",
  palette: {
    surface: "#0f1419",
    surface_raised: "#171d24",
    text: "#e6edf3",
    text_muted: "#9aa7b3",
    accent: "#4c9aff",
    accent_text: "#08111a",
    danger: "#ff7b72",
    focus: "#4c9aff",
    selection: "#1f3a5f",
    disabled: "#5c6773",
  },
  focus: null,
  hover: null,
  caret: null,
  nodes: [],
});

send({ type: "resize", width: innerWidth, height: innerHeight }).then(() =>
  stage.focus(),
);
