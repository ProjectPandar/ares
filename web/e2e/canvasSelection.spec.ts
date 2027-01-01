import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, volumeWorldPoint } from "./cameraProjection";
import { uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const FIXTURE = new URL("../../tests/parity/canvas-selection/four-objects.3mf", import.meta.url).pathname;

async function open(page: Page) {
  page.setDefaultTimeout(20_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  for (const button of await page.getByTestId("object-list").getByRole("button", { name: "Toggle parts" }).all()) {
    await button.click();
    await page.waitForTimeout(50);
  }
  await expect.poll(() => selected(page)).toEqual([]);
}

async function point(page: Page, object: string, volume: string, instance = 0): Promise<[number, number]> {
  const probe = await uiProbe(page);
  const found = probe.objects.find((item) => item.name === object)!;
  const foundVolume = found.volumes.find((item) => item.name === volume)!;
  return project(page, volumeWorldPoint(found.instances[instance].matrix, foundVolume.matrix));
}

async function click(page: Page, at: [number, number], modifiers: string[] = []) {
  const viewport = shownTab(page).getByTestId("viewport");
  await viewport.locator("canvas").waitFor();
  await page.waitForFunction(
    (element) => element.getAttribute("data-drawing") === null,
    await viewport.elementHandle(),
  );
  const box = (await viewport.locator("canvas").boundingBox())!;
  for (const key of modifiers) await page.keyboard.down(key);
  await page.mouse.click(box.x + at[0], box.y + at[1]);
  for (const key of [...modifiers].reverse()) await page.keyboard.up(key);
}

async function clickEmpty(page: Page, modifiers: string[] = []) {
  const viewport = shownTab(page).getByTestId("viewport");
  const box = (await viewport.locator("canvas").boundingBox())!;
  for (const world of [
    [110, 300, 0],
    [110, -80, 0],
    [300, 110, 0],
    [-80, 110, 0],
  ]) {
    const at = await project(page, world);
    if (at[0] > 20 && at[0] < box.width - 20 && at[1] > 20 && at[1] < box.height - 20) {
      await click(page, at, modifiers);
      return;
    }
  }
  throw new Error("no empty canvas point");
}

async function selected(page: Page) {
  return page
    .getByTestId("object-list")
    .locator("[data-list-row][aria-selected='true']")
    .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-list-row")));
}

async function expectSelected(page: Page, rows: string[]) {
  await expect.poll(() => selected(page)).toEqual(rows);
}

async function gizmo(page: Page, name: "Rotate" | "Move") {
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true }).click();
}

test("1. A; Ctrl+C; Ctrl+C again", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"));
  await click(page, await point(page, "C", "Part 1"), ["Control"]);
  await click(page, await point(page, "C", "Part 1"), ["Control"]);
  await expectSelected(page, ["object:4"]);
});

test("2. A, Ctrl+C, then plain click on A keeps both", async ({ page }) => {
  await open(page);
  const a = await point(page, "A", "Part 1");
  await click(page, a);
  await click(page, await point(page, "C", "Part 1"), ["Control"]);
  await click(page, a);
  await expectSelected(page, ["object:4", "object:6"]);
});

test("3. A, Ctrl+C, plain click on D", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"));
  await click(page, await point(page, "C", "Part 1"), ["Control"]);
  await click(page, await point(page, "D", "Part 1"));
  await expectSelected(page, ["object:7"]);
});

test("4. first copy of B; Ctrl+second copy; Ctrl+first copy", async ({ page }) => {
  await open(page);
  const first = await point(page, "B", "Part 1", 0);
  const second = await point(page, "B", "Part 1", 1);
  await click(page, first);
  await click(page, second, ["Control"]);
  await click(page, first, ["Control"]);
  await expectSelected(page, ["instance:5:1"]);
});

test("5. Alt adds and removes parts, but keeps the only part", async ({ page }) => {
  await open(page);
  const first = await point(page, "A", "Part 1");
  const second = await point(page, "A", "Part 2");
  await click(page, first, ["Alt"]);
  await click(page, second, ["Alt"]);
  await click(page, second, ["Alt"]);
  await click(page, first, ["Alt"]);
  await expectSelected(page, ["part:4:1"]);
});

test("6. A selected: Alt+Part 1 selects the part", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"));
  await click(page, await point(page, "A", "Part 1"), ["Alt"]);
  await expectSelected(page, ["part:4:1"]);
});

test("7. Part 1 (Alt), then Ctrl+C selects C alone", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"), ["Alt"]);
  await click(page, await point(page, "C", "Part 1"), ["Control"]);
  await expectSelected(page, ["object:6"]);
});

test("8. Part 1 (Alt), plain Part 1, plain Part 2 selects A", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"), ["Alt"]);
  await click(page, await point(page, "A", "Part 1"));
  await click(page, await point(page, "A", "Part 2"));
  await expectSelected(page, ["object:4"]);
});

test("9. plain modifier, then Ctrl+Part 1 selects A", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Modifier"));
  await click(page, await point(page, "A", "Part 1"), ["Control"]);
  await expectSelected(page, ["object:4"]);
});

test("10. Rotate open Ctrl+C keeps C; Move open Ctrl+C clears it", async ({ page }) => {
  await open(page);
  const c = await point(page, "C", "Part 1");
  await click(page, c);
  await gizmo(page, "Rotate");
  await click(page, c, ["Control"]);
  await expectSelected(page, ["object:6"]);
  await gizmo(page, "Rotate");
  await clickEmpty(page);
  await expectSelected(page, []);
  await click(page, c);
  await gizmo(page, "Move");
  await click(page, c, ["Control"]);
  await expectSelected(page, []);
});

test("11. Shift+click C while A is selected selects C", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"));
  await click(page, await point(page, "C", "Part 1"), ["Shift"]);
  await expectSelected(page, ["object:6"]);
});

test("12. Shift+empty and Rotate-open Ctrl+empty keep A", async ({ page }) => {
  await open(page);
  await click(page, await point(page, "A", "Part 1"));
  await clickEmpty(page, ["Shift"]);
  await expectSelected(page, ["object:4"]);
  await gizmo(page, "Rotate");
  await clickEmpty(page, ["Control"]);
  await expectSelected(page, ["object:4"]);
});
