import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

async function ready(page) {
  await page.goto("/");
  await booted(page);
}

async function booted(page) {
  await page.waitForFunction(() => window.taracea?.frame?.nodes?.length > 0);
  await page.evaluate(() => window.taracea.booted);
}

async function slowCalls(page, delay) {
  await page.route("**/api/call", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, delay));
    try {
      await route.continue();
    } catch {
      // The client aborted the call; the request is already gone.
    }
  });
}

function frame(page) {
  return page.evaluate(() => window.taracea.frame);
}

async function settle(page, revision) {
  await page.waitForFunction(
    (previous) => window.taracea.frame.revision > previous,
    revision,
  );
  return frame(page);
}

// Sample the frame, the DOM and the active descendant in one task: a frame can
// land between two evaluations, and that would compare different revisions.
function mirrorSnapshot(page) {
  return page.evaluate(() => ({
    state: window.taracea.frame,
    descendant: document
      .getElementById("stage")
      .getAttribute("aria-activedescendant"),
    dom: Array.from(document.querySelectorAll("#stage [data-id]")).map(
      (element) => ({
        id: Number(element.dataset.id),
        kind: element.dataset.kind,
        role: element.dataset.role,
        label: element.getAttribute("aria-label"),
        selected: element.getAttribute("aria-selected"),
        checked: element.getAttribute("aria-checked"),
        expanded: element.getAttribute("aria-expanded"),
        lines: Array.from(element.querySelectorAll(":scope > .line")).map(
          (line) => line.textContent,
        ),
      }),
    ),
  }));
}

async function expectMirror(page) {
  const { state, dom, descendant } = await mirrorSnapshot(page);
  expect(dom.map((node) => node.id)).toEqual(state.nodes.map((node) => node.id));

  for (const [index, node] of state.nodes.entries()) {
    const element = dom[index];
    const at = `node ${node.id} (${node.kind})`;
    expect(element.kind, `kind at ${at}`).toBe(node.kind);
    expect(element.role, `role at ${at}`).toBe(node.role);
    // The renderer names a node with its label, falling back to its text.
    expect(element.label, `label at ${at}`).toBe(
      node.label ?? node.text ?? null,
    );
    expect(element.selected, `selected at ${at}`).toBe(
      node.selected == null ? null : String(node.selected),
    );
    expect(element.checked, `checked at ${at}`).toBe(
      node.checked == null ? null : String(node.checked),
    );
    expect(element.expanded, `expanded at ${at}`).toBe(
      node.expanded == null ? null : String(node.expanded),
    );
    expect(element.lines, `lines at ${at}`).toEqual(
      node.lines.map((line) => line.text),
    );
  }

  if (state.focus == null) {
    expect(descendant).toBe("");
  } else {
    expect(descendant).toBe(`node-${state.focus}`);
    await expect(page.locator(`#node-${state.focus}`)).toHaveClass(/focus/);
  }
  return state;
}

test("the DOM mirrors the host frame", async ({ page }) => {
  await ready(page);
  await expectMirror(page);
});

test("runs the engine in a worker", async ({ page }) => {
  await ready(page);
  expect(await page.evaluate(() => window.taracea.mode)).toBe("worker");
});

test("the inline fallback renders the same mirror", async ({ page }) => {
  await page.goto("/?inline");
  await booted(page);
  expect(await page.evaluate(() => window.taracea.mode)).toBe("inline");
  await expectMirror(page);
});

test("a slow call times out explicitly", async ({ page }) => {
  await slowCalls(page, 2500);
  await page.goto("/?call-timeout=500");
  await page.waitForFunction(() => window.taracea?.frame?.nodes?.length > 0);
  await page.waitForFunction(() =>
    window.taracea.frame.nodes.some((node) =>
      node.lines.some((line) => line.text.includes("timed out")),
    ),
  );
  await expectMirror(page);
});

test("a pending call can be cancelled", async ({ page }) => {
  await slowCalls(page, 5000);
  await page.goto("/?call-timeout=9000");
  await page.waitForFunction(() => window.taracea?.frame?.nodes?.length > 0);
  await page.waitForFunction(() =>
    window.taracea.frame.nodes.some((node) =>
      node.lines.some((line) => line.text === "Loading…"),
    ),
  );
  const frame = await page.evaluate(() =>
    window.taracea.command("cancel-pending"),
  );
  expect(frame).toBeTruthy();
  await page.waitForFunction(() =>
    window.taracea.frame.nodes.some((node) =>
      node.lines.some((line) => line.text.includes("cancelled")),
    ),
  );
  await expectMirror(page);
});

test("semantic elements carry the roles", async ({ page }) => {
  await ready(page);
  const nodes = await page.evaluate(() =>
    window.taracea.frame.nodes.map((node) => {
      const element = document.getElementById(`node-${node.id}`);
      return {
        role: node.role,
        tag: element.tagName.toLowerCase(),
        tabindex: element.getAttribute("tabindex"),
      };
    }),
  );
  const buttons = nodes.filter(
    (node) => node.role === "button" || node.role === "tab",
  );
  expect(buttons.length).toBeGreaterThan(0);
  for (const node of buttons) {
    expect(node.tag).toBe("button");
    expect(node.tabindex).toBe("-1");
  }
  for (const node of nodes.filter((node) => node.role === "heading")) {
    expect(node.tag).toBe("h2");
  }
  for (const node of nodes.filter((node) => node.role === "status")) {
    expect(node.tag).toBe("output");
  }
});

test("clicking a native button keeps host focus", async ({ page }) => {
  await ready(page);
  const id = await page.evaluate(
    () =>
      window.taracea.frame.nodes.find(
        (node) => node.role === "button" && node.text === "Refresh",
      )?.id,
  );
  expect(id).toBeTruthy();
  await page.locator(`#node-${id}`).click();
  await page.waitForFunction(
    (wanted) => window.taracea.frame.focus === wanted,
    id,
  );
  const active = await page.evaluate(() => document.activeElement?.id);
  expect(["stage", "ime"]).toContain(active);
});

test("the mirror follows focus and text edits", async ({ page }) => {
  await ready(page);
  const initial = await frame(page);

  // The filter textbox is the first focusable widget in the tree.
  await page.keyboard.press("Tab");
  const focused = await settle(page, initial.revision);
  expect(focused.focus).not.toBeNull();
  await expectMirror(page);

  await page.keyboard.type("log");
  await page.waitForFunction(() =>
    window.taracea.frame.nodes.some(
      (node) =>
        node.kind === "textbox" &&
        node.lines.some((line) => line.text === "log"),
    ),
  );
  await expectMirror(page);
});

test("a viewport resize relayouts the DOM", async ({ page }) => {
  await ready(page);
  const before = await page.evaluate(() => {
    const frame = window.taracea.frame;
    const root = frame.nodes[0];
    return {
      id: root.id,
      width: root.rect.width,
    };
  });

  await page.setViewportSize({ width: 900, height: 700 });
  // The resize event is debounced, and a font-metrics frame can land first, so
  // wait for the viewport itself instead of any revision bump.
  await page.waitForFunction(() => window.taracea.frame.viewport.width === 900);

  const after = await page.evaluate((id) => {
    const frame = window.taracea.frame;
    const root = frame.nodes[0];
    const element = document.getElementById(`node-${id}`);
    return {
      viewport: frame.viewport.width,
      rectWidth: root.rect.width,
      elementWidth: element.style.width,
    };
  }, before.id);

  expect(before.width).not.toBe(after.rectWidth);
  expect(after.viewport).toBe(900);
  expect(after.elementWidth).toBe(`${Math.max(0, after.rectWidth)}px`);
});

test("IME composition replaces the preview and keeps the caret", async ({
  page,
  context,
}) => {
  await ready(page);
  await page.keyboard.press("Tab");
  await page.waitForFunction(() => document.activeElement?.id === "ime");

  const client = await context.newCDPSession(page);
  const value = () =>
    page.evaluate(() => {
      const textbox = window.taracea.frame.nodes.find(
        (node) => node.kind === "textbox",
      );
      return textbox?.lines.map((line) => line.text).join("");
    });

  await client.send("Input.imeSetComposition", {
    text: "にほん",
    selectionStart: 3,
    selectionEnd: 3,
  });
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes
        .find((node) => node.kind === "textbox")
        ?.lines.some((line) => line.text === "にほん"),
  );
  expect(await value()).toBe("にほん");

  // A second update must replace the pre-edit text, not append to it.
  await client.send("Input.imeSetComposition", {
    text: "日本",
    selectionStart: 2,
    selectionEnd: 2,
  });
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes
        .find((node) => node.kind === "textbox")
        ?.lines.some((line) => line.text === "日本"),
  );
  expect(await value()).toBe("日本");

  // Committing keeps the text and leaves the caret at its end.
  await client.send("Input.insertText", { text: "日本" });
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes
        .find((node) => node.kind === "textbox")
        ?.lines.some((line) => line.text === "日本"),
  );
  await page.keyboard.type("!");
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes
        .find((node) => node.kind === "textbox")
        ?.lines.some((line) => line.text === "日本!"),
  );
  await expectMirror(page);
});

test("line widths come from the rendered font", async ({ page }) => {
  await ready(page);
  const line = await page.evaluate(() => {
    const heading = window.taracea.frame.nodes.find(
      (node) => node.kind === "heading",
    );
    const first = heading.lines[0];
    const context = document.createElement("canvas").getContext("2d");
    const style = getComputedStyle(document.body);
    context.font = style.font || `${style.fontSize} ${style.fontFamily}`;
    return {
      text: first.text,
      width: first.width,
      measured: context.measureText(first.text).width,
    };
  });
  expect(line.text).toContain("Files");
  expect(Math.abs(line.measured - line.width)).toBeLessThanOrEqual(2);
});

test("a text selection is copied to the clipboard", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await ready(page);

  // The filter textbox is the first focusable widget.
  await page.keyboard.press("Tab");
  await page.keyboard.type("hello");
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await expect(page.locator("#stage .selection").first()).toBeVisible();

  await page.keyboard.press("Control+c");
  await page.waitForFunction(
    async () => (await navigator.clipboard.readText()) === "he",
  );
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("he");
  await expectMirror(page);
});

test("cut and paste update the textbox", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await ready(page);
  await page.keyboard.press("Tab");
  await page.keyboard.type("hello");
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Control+x");
  await page.waitForFunction(
    async () => (await navigator.clipboard.readText()) === "he",
  );
  const value = () =>
    page.evaluate(
      () =>
        window.taracea.frame.nodes.find((node) => node.kind === "textbox")
          ?.text,
    );
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes.find((node) => node.kind === "textbox")
        ?.text === "llo",
  );

  await page.evaluate(() => navigator.clipboard.writeText("XY"));
  await page.keyboard.press("Control+v");
  await page.waitForFunction(
    () =>
      window.taracea.frame.nodes.find((node) => node.kind === "textbox")
        ?.text === "XYllo",
  );
  await expectMirror(page);
});

test("the accessible snapshot stays stable", async ({ page }) => {
  await ready(page);
  await expect(page.locator("#stage")).toMatchAriaSnapshot();
});

test("axe reports no violations", async ({ page }) => {
  await ready(page);
  // The composition input takes DOM focus when a textbox is active; the
  // accessible tree must stay clean in that state too.
  await page.keyboard.press("Tab");
  await page.waitForFunction(() => document.activeElement?.id === "ime");
  const results = await new AxeBuilder({ page }).include("#stage").analyze();
  const violations = results.violations.map((violation) => ({
    id: violation.id,
    impact: violation.impact,
    nodes: violation.nodes.map((node) => node.target),
  }));
  expect(violations).toEqual([]);
});
