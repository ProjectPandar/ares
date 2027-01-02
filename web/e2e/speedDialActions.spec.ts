import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { dialog, input, openSpace, rows } from "./speedDialSupport";
import { shownTab } from "./shownTab";

test("Split to Parts from the launcher splits the selected part and matches the toolbar", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  const bytes = new Uint8Array(
    readFileSync(fileURLToPath(new URL("../../tests/parity/planar-cut/split-nonmodel-modifier.3mf", import.meta.url))),
  );
  await importAppFixture(page, "split-nonmodel-modifier.3mf", bytes);
  const object = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await object.getByRole("button", { name: "Toggle parts" }).click();
  const parts = page.getByTestId("object-list").locator(".object-row.object-part");
  await expect(parts).toHaveCount(2);
  await parts.nth(1).click();
  await expect(parts.nth(1)).toHaveAttribute("aria-selected", "true");
  const volumeSnapshot = async () =>
    (await uiProbe(page)).objects[0].volumes.map(({ name, type, digest }) => ({ name, type, digest }));

  await openSpace(page);
  await input(page).fill("Split to Parts");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(4);
  const fromLauncher = await volumeSnapshot();

  await openApp(page);
  await importAppFixture(page, "split-nonmodel-modifier.3mf", bytes);
  const freshObject = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await freshObject.getByRole("button", { name: "Toggle parts" }).click();
  const freshParts = page.getByTestId("object-list").locator(".object-row.object-part");
  await expect(freshParts).toHaveCount(2);
  await freshParts.nth(1).click();
  const toolbar = page.getByRole("toolbar", { name: "Main toolbar" });
  await expect(toolbar.getByRole("button", { name: "Split to parts", exact: true })).toBeEnabled();
  await toolbar.getByRole("button", { name: "Split to parts", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(4);
  const fromToolbar = await volumeSnapshot();
  expect(fromLauncher).toEqual(fromToolbar);
});

test("Mirror X from the launcher mirrors the selected copy, not copy one", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  const bytes = new Uint8Array(
    readFileSync(fileURLToPath(new URL("../../tests/parity/plater-scale/two-instances.3mf", import.meta.url))),
  );
  await importAppFixture(page, "two-instances.3mf", bytes);
  const object = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await object.click();
  await object.getByRole("button", { name: "Toggle parts" }).click();
  const instance = page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: "Instance 2" });
  await instance.click();
  await expect(instance).toHaveAttribute("aria-selected", "true");
  const rotation = page.getByRole("textbox", { name: "Rotate (relative) Z", exact: true });
  await rotation.fill("45");
  await rotation.press("Enter");
  const matrices = async () => (await uiProbe(page)).objects[0].instances.map(({ matrix }) => matrix);
  await expect.poll(async () => JSON.stringify((await matrices())[1])).not.toBe(JSON.stringify((await matrices())[0]));
  const before = await matrices();
  const c = Math.SQRT1_2;
  const expected = [
    [0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0],
    [-c, c, 0, 0, c, c, 0, 0, 0, 0, 1, 0],
  ];

  await openSpace(page);
  await input(page).fill("Mirror X");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(async () => JSON.stringify((await matrices())[1])).not.toBe(JSON.stringify(before[1]));
  const after = await matrices();
  for (const [index, values] of expected.entries()) {
    for (let i = 0; i < 12; i++) expect(after[index]![i], `copy ${index + 1} linear ${i}`).toBeCloseTo(values[i]!, 9);
  }
});

test("Toggle Perspective from the launcher switches projection and persists", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  const viewport = shownTab(page).getByTestId("viewport");
  await expect(viewport).toHaveAttribute("data-camera", /"projection":"perspective"/);
  await openSpace(page);
  await input(page).fill("Toggle Perspective");
  await expect(rows(page).first()).toContainText("Toggle Perspective");
  await expect(rows(page).first()).toContainText("View");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(viewport).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(false);
  await openSpace(page);
  await input(page).fill("Toggle Perspective");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(viewport).toHaveAttribute("data-camera", /"projection":"perspective"/);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(true);
});
