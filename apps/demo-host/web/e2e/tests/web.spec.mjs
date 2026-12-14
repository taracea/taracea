import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

async function ready(page) {
  await page.goto("/");
  await page.waitForFunction(() => window.taracea?.frame?.nodes?.length > 0);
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

function domNodes(page) {
  return page.evaluate(() =>
    Array.from(document.querySelectorAll("#stage [data-id]")).map((element) => ({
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
    })),
  );
}

async function expectMirror(page) {
  const state = await frame(page);
  const dom = await domNodes(page);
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

  const descendant = await page.getAttribute("#stage", "aria-activedescendant");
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

test("the accessible snapshot stays stable", async ({ page }) => {
  await ready(page);
  await expect(page.locator("#stage")).toMatchAriaSnapshot();
});

test("axe reports no violations", async ({ page }) => {
  await ready(page);
  const results = await new AxeBuilder({ page }).include("#stage").analyze();
  const violations = results.violations.map((violation) => ({
    id: violation.id,
    impact: violation.impact,
    nodes: violation.nodes.map((node) => node.target),
  }));
  expect(violations).toEqual([]);
});
