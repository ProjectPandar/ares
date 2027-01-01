import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { project, volumeWorldPoint } from "./cameraProjection";
import { uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";
import { downloadProjectFile } from "./projectDownload";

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
  await click(page, [60, 60], modifiers);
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

async function gizmo(page: Page, name: "Rotate" | "Move", openGizmo = true) {
  const button = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true });
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", String(openGizmo));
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
  await gizmo(page, "Rotate", false);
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

test("13. object row selected, Ctrl+first copy, Delete leaves the first copy", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await page.getByTestId("object-list").locator('[data-list-row="object:5"]').click();
  await expectSelected(page, ["object:5"]);
  await click(page, await point(page, "B", "Part 1", 0), ["Control"]);
  await page.keyboard.press("Delete");
  const path = test.info().outputPath("after-delete.3mf");
  await downloadProjectFile(page, path);
  const model = strFromU8(unzipSync(readFileSync(path))["3D/3dmodel.model"]);
  const items = [...model.matchAll(/<item\b[^>]*objectid="5"[^>]*>/g)].map((match) => match[0]);
  expect(items).toHaveLength(1);
  expect(items[0]).toContain("90 100 0");
});
