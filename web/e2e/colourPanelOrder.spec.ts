// Color Painting panel order and bottom row (GLGizmoMmuSegmentation.cpp:440-760).
import { expect, type Locator, type Page } from "@playwright/test";
import { fresh, openPainted, PAINTED, saveProject, triangles } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const colourPanel = (page: Page) => page.getByRole("region", { name: "Color Painting", exact: true });
const gizmoButton = (page: Page) =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Color Painting", exact: true });
const space = (page: Page) => shownTab(page).getByTestId("viewport");

async function openColour(page: Page) {
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await gizmoButton(page).click();
  await expect(colourPanel(page)).toBeVisible();
  await colourPanel(page)
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Circle", exact: true })
    .click();
}

async function box(locator: Locator) {
  await expect(locator).toBeVisible();
  const value = await locator.boundingBox();
  expect(value, await locator.evaluate((element) => element.outerHTML)).not.toBeNull();
  return value!;
}

async function topTriangles(page: Page): Promise<Record<2 | 3, [number, number]>> {
  await expect
    .poll(async () => JSON.parse((await space(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("mmuSegmentation");
  const { corners } = JSON.parse((await space(page).getAttribute("data-gizmo"))!) as { corners: [number, number][] };
  const centre = (...indices: number[]): [number, number] =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as [
      number,
      number,
    ];
  return { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
}

async function press(page: Page, [x, y]: [number, number]) {
  const canvas = (await space(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + x, canvas.y + y);
}

async function paintAndClose(page: Page, name: string, close: () => Promise<void>) {
  await openColour(page);
  const top = await topTriangles(page);
  await colourPanel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();
  await press(page, top[2]);
  await close();
  await expect(colourPanel(page)).toBeHidden();
  const work = fresh("colour-panel-order", name);
  const painted = `${work}painted.3mf`;
  await saveProject(page, painted);
  await page.keyboard.press("Control+z");
  await page.waitForTimeout(400);
  await expect(colourPanel(page)).toBeVisible();
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  return { painted: triangles(painted), undone: triangles(undone) };
}

test("Color Painting rows follow the original order, with Remap below the swatches and one bottom row", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openColour(page);
  const panel = colourPanel(page);
  const filamentsLabel = panel.getByText("Filaments", { exact: true });
  const swatches = panel.getByRole("group", { name: "Filaments", exact: true });
  const remap = panel.getByText("Remap filaments", { exact: true });
  const toolLabel = panel.getByText("Tool type", { exact: true });
  const tools = panel.getByRole("group", { name: "Tool type", exact: true });
  const valueRow = panel.getByText("Brush size", { exact: true });
  const vertical = panel.getByText("Vertical", { exact: true });
  const horizontal = panel.getByText("Horizontal", { exact: true });
  const separator = panel.getByRole("separator");
  const erase = panel.getByRole("button", { name: "Erase all", exact: true });
  const done = panel.getByRole("button", { name: "Done", exact: true });

  const order = [filamentsLabel, swatches, remap, toolLabel, tools, valueRow, vertical, horizontal, separator];
  const boxes = await Promise.all(order.map(box));
  for (let index = 1; index < boxes.length; index += 1) {
    expect(
      boxes[index].y,
      `${await order[index - 1].evaluate((element) => element.textContent)} above ${await order[index].evaluate((element) => element.textContent)}`,
    ).toBeGreaterThan(boxes[index - 1].y);
  }
  // Vertical and Horizontal are two left aligned rows.
  expect(boxes[7].y).toBeGreaterThanOrEqual(boxes[6].y + boxes[6].height - 1);
  expect(Math.abs(boxes[7].x - boxes[6].x)).toBeLessThanOrEqual(1);

  const panelBox = await box(panel);
  const eraseBox = await box(erase);
  const doneBox = await box(done);
  expect(Math.abs(eraseBox.y - doneBox.y)).toBeLessThan(2);
  expect(eraseBox.x).toBeLessThan(doneBox.x);
  expect(doneBox.x + doneBox.width).toBeGreaterThan(panelBox.x + panelBox.width / 2);
  expect(eraseBox.x).toBeLessThan(panelBox.x + panelBox.width / 2);
  await erase.click();
  await expect(erase).toBeDisabled();
});

test("Ten filaments wrap after the eighth item", async ({ page }) => {
  test.setTimeout(240_000);
  await openColour(page);
  const add = page.getByRole("button", { name: "Add one filament", exact: true });
  for (let index = 0; index < 8; index += 1) await add.click();
  const swatches = colourPanel(page).getByRole("group", { name: "Filaments", exact: true }).getByRole("button");
  await expect(swatches).toHaveCount(10);
  const boxes = await swatches.evaluateAll((buttons) =>
    buttons.map((button) => {
      const rect = button.getBoundingClientRect();
      return { x: rect.x, y: rect.y };
    }),
  );
  for (let index = 1; index < 8; index += 1) expect(Math.abs(boxes[index].y - boxes[0].y)).toBeLessThan(1);
  expect(boxes[8].y).toBeGreaterThan(boxes[0].y);
  expect(Math.abs(boxes[8].y - boxes[9].y)).toBeLessThan(1);
});

test("Done closes the panel like its gizmo button, keeping the painting and its undo row", async ({ page }) => {
  test.setTimeout(400_000);
  const viaDone = await paintAndClose(page, "done", () =>
    colourPanel(page).getByRole("button", { name: "Done", exact: true }).click(),
  );
  await page.reload();
  const viaHead = await paintAndClose(page, "head", () => gizmoButton(page).click());
  expect(viaDone.painted).not.toEqual(triangles(PAINTED));
  expect(viaDone.painted).toEqual(viaHead.painted);
  expect(viaDone.undone).toEqual(triangles(PAINTED));
  expect(viaDone.undone).toEqual(viaHead.undone);
});

test("Fill puts Smart fill angle above Edge detection and the labels keep their original punctuation", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openColour(page);
  const panel = colourPanel(page);
  const tool = (name: string) =>
    panel.getByRole("group", { name: "Tool type", exact: true }).getByRole("button", { name, exact: true });

  await tool("Fill").click();
  const angle = panel.getByText("Smart fill angle", { exact: true });
  const edge = panel.getByText("Edge detection", { exact: true });
  const angleBox = await box(angle);
  const edgeBox = await box(edge);
  expect(angleBox.y).toBeLessThan(edgeBox.y);

  await tool("Height Range").click();
  await expect(panel.getByText("Height range:", { exact: true })).toBeVisible();
  await tool("Gap Fill").click();
  await expect(panel.getByText("Gap area:", { exact: true })).toBeVisible();
  await tool("Circle").click();
  await expect(panel.getByText("Brush size", { exact: true })).toBeVisible();
});

test("Vertical and Horizontal check boxes keep the page's check box gap", async ({ page }) => {
  test.setTimeout(240_000);
  await openColour(page);
  const panel = colourPanel(page);
  await panel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Fill", exact: true })
    .click();
  const gap = (label: Locator) =>
    label.evaluate((element) => {
      const input = element.querySelector("input")!;
      const text = [...element.childNodes].find((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim());
      const range = document.createRange();
      range.selectNodeContents(text!);
      return range.getBoundingClientRect().left - input.getBoundingClientRect().right;
    });
  const edgeGap = await gap(panel.getByText("Edge detection", { exact: true }));
  await panel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Circle", exact: true })
    .click();
  const verticalGap = await gap(panel.getByText("Vertical", { exact: true }));
  expect(verticalGap).toBeCloseTo(edgeGap, 1);
  expect(verticalGap).toBeGreaterThanOrEqual(5);
});

test("Tool buttons are 16 px icons in 24 px buttons in one row at 320 and 390 px", async ({ page }) => {
  test.setTimeout(240_000);
  await openColour(page);
  const panel = colourPanel(page);
  const group = panel.getByRole("group", { name: "Tool type", exact: true });
  const names = ["Circle", "Sphere", "Triangle", "Height Range", "Fill", "Gap Fill"];
  for (const width of [320, 390]) {
    await page.setViewportSize({ width, height: 800 });
    await expect(group).toBeVisible();
    const buttons = group.getByRole("button");
    await expect(buttons).toHaveCount(6);
    for (const name of names) await expect(group.getByRole("button", { name, exact: true })).toBeVisible();
    const boxes = await buttons.evaluateAll((items) =>
      items.map((item) => {
        const button = item.getBoundingClientRect();
        const icon = [...item.querySelectorAll("img.orca-icon")].find(
          (image) => getComputedStyle(image).display !== "none",
        );
        const image = icon?.getBoundingClientRect();
        return {
          top: button.top,
          width: button.width,
          height: button.height,
          icon: image ? [image.width, image.height] : null,
        };
      }),
    );
    expect(Math.max(...boxes.map(({ top }) => top)) - Math.min(...boxes.map(({ top }) => top))).toBeLessThan(1);
    for (const item of boxes) {
      expect(item.width).toBeCloseTo(24, 0);
      expect(item.height).toBeCloseTo(24, 0);
      expect(item.icon).toEqual([expect.closeTo(16, 0), expect.closeTo(16, 0)]);
    }
  }
});

test("Filament swatches name their shortcut key", async ({ page }) => {
  test.setTimeout(240_000);
  await openColour(page);
  const swatches = colourPanel(page).getByRole("group", { name: "Filaments", exact: true });
  await expect(swatches.getByRole("button", { name: "Filament 1", exact: true })).toHaveAttribute(
    "title",
    "Shortcut Key 1",
  );
  await expect(swatches.getByRole("button", { name: "Filament 2", exact: true })).toHaveAttribute(
    "title",
    "Shortcut Key 2",
  );
});

test("Help shows the active tool's shortcuts and changes with the tool", async ({ page }) => {
  test.setTimeout(300_000);
  await openColour(page);
  const panel = colourPanel(page);
  const help = panel.getByRole("button", { name: "Shortcuts", exact: true });
  const tip = panel.getByRole("tooltip");
  await help.hover();
  await expect(tip).toBeVisible();
  await expect(tip).toContainText("Left mouse button");
  await expect(tip).toContainText("Paint");
  await expect(tip).toContainText("Ctrl+Shift+Enter");
  await expect(tip).toContainText("Toggle Wireframe");
  await expect(tip).not.toContainText("Gap area");
  await panel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Fill", exact: true })
    .click();
  await help.focus();
  await expect(tip).toBeVisible();
  await expect(tip).toContainText("Smart fill angle");
  await expect(tip).not.toContainText("Brush size");
  await panel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Gap Fill", exact: true })
    .click();
  await help.focus();
  await expect(tip).toContainText("Gap area");
  await expect(tip).toContainText("Toggle Wireframe");

  const closeAndOpen = async (button: string, region: string) => {
    await page.getByRole("button", { name: "Done", exact: true }).click();
    await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: button, exact: true }).click();
    await expect(page.getByRole("region", { name: region, exact: true })).toBeVisible();
  };
  for (const [button, region, expected] of [
    ["Support Painting", "Support Painting", "Enforce supports"],
    ["Seam painting", "Seam painting", "Enforce seam"],
    ["Paint-on fuzzy skin", "Paint-on fuzzy skin", "Add fuzzy skin"],
  ] as const) {
    await closeAndOpen(button, region);
    const other = page.getByRole("region", { name: region, exact: true });
    const otherHelp = other.getByRole("button", { name: "Shortcuts", exact: true });
    await otherHelp.hover();
    await expect(other.getByRole("tooltip")).toBeVisible();
    await expect(other.getByRole("tooltip")).toContainText(expected);
  }
});
