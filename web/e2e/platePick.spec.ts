import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const TWO_PLATES = fixture("custom-gcode-overview/two-plates.3mf");
const DOME = fixture("object-layer-profiles/dome.3mf");

const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
const objectRows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const canvas = (page: Page) => shownTab(page).getByTestId("viewport").locator("canvas");
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function load(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** Clicks the empty corner of plate `index`'s bed in the 3D view, zooming out until it is on screen. */
async function pickPlateBed(page: Page, index: number) {
  const view = viewport(page);
  const box = (await canvas(page).boundingBox())!;
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const picks = JSON.parse((await view.getAttribute("data-plate-picks")) ?? "[]") as [number, number][];
    const pick = picks[index];
    if (pick && pick[0] >= 0 && pick[0] <= box.width && pick[1] >= 0 && pick[1] <= box.height) {
      await page.mouse.click(box.x + pick[0], box.y + pick[1]);
      return;
    }
    const before = await view.getAttribute("data-plate-picks");
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 400);
    await expect.poll(() => view.getAttribute("data-plate-picks")).not.toBe(before);
  }
  throw new Error(`plate ${index + 1} bed is not visible in the 3D view`);
}

test("a click on an empty plate selects that plate, including the current one, and deselects objects", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await load(page, TWO_PLATES);
  const object = objectRows(page).nth(1);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await pickPlateBed(page, 0);
  await expect(object).toHaveAttribute("aria-selected", "false");
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");

  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await pickPlateBed(page, 1);
  await expect(plateRow(page, 2)).toHaveAttribute("aria-selected", "true");
  await expect(object).toHaveAttribute("aria-selected", "false");
  await pickPlateBed(page, 0);
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");
});

test("a click on the preview canvas changes neither the current plate nor the selection", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, TWO_PLATES);
  const object = objectRows(page).nth(1);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await plateRow(page, 2).locator(".object-name").click();
  await expect(plateRow(page, 2)).toHaveAttribute("aria-selected", "true");
  await expect(object).toHaveAttribute("aria-selected", "true");
  await page.getByRole("link", { name: "Preview" }).click();
  const view = viewport(page);
  await expect(view).toBeVisible();
  await expect.poll(async () => JSON.parse((await view.getAttribute("data-plates"))!).current).toBe(0);
  const before = await view.getAttribute("data-plates");
  await pickPlateBed(page, 0);
  await expect.poll(() => view.getAttribute("data-plates")).toBe(before);
  await expect(object).toHaveAttribute("aria-selected", "true");
});

test("from below the bed, a click on an object selects the object instead of the plate", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, TWO_PLATES);
  const box = (await canvas(page).boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const object = objectRows(page).nth(1);
  await page.mouse.click(x, y);
  await expect(object).toHaveAttribute("aria-selected", "true");
  const view = viewport(page);
  const before = await view.getAttribute("data-plate-picks");
  await page.keyboard.press("Control+2");
  await expect.poll(() => view.getAttribute("data-plate-picks")).not.toBe(before);
  await page.mouse.click(x, y);
  await expect(object).toHaveAttribute("aria-selected", "true");
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");
});

test("with variable layer height open, a canvas click keeps the object selection", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, DOME);
  const object = objectRows(page).filter({ hasText: "fixed.stl" });
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  await expect(page.getByRole("group", { name: "Layer height brush" })).toHaveAttribute("aria-busy", "false");
  await pickPlateBed(page, 0);
  await expect(object).toHaveAttribute("aria-selected", "true");
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");
});
