import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { expectNoOverlap } from "./touch";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const PROJECT = fileURLToPath(new URL("../../tests/parity/saved-many-plates/two-objects.3mf", import.meta.url));
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Canvas toolbar" });
const button = (page: Page, name: string) => toolbar(page).getByRole("button", { name, exact: true });

async function open(page: Page, [width, height]: readonly [number, number], file = CUBE) {
  page.setDefaultTimeout(20_000);
  await page.setViewportSize({ width, height });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expectInside(window: Locator, [width, height]: readonly [number, number]) {
  await expect(window).toBeVisible();
  const box = (await window.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  expect(box.y + box.height).toBeLessThanOrEqual(height);
  return box;
}

test("canvas toolbar buttons are 36 px pictures in the original order with hover pictures", async ({ page }) => {
  await open(page, [1568, 900]);
  const buttons = ["Section view button", "View menu", "Fit camera to scene or selected object."].map((name) =>
    button(page, name),
  );
  const tops = [];
  for (const item of buttons) {
    await expect(item).toBeVisible();
    const { y, width, height } = (await item.boundingBox())!;
    expect([width, height]).toEqual([36, 36]);
    tops.push(y);
    const shown = item.locator("img:visible").first();
    expect((await shown.boundingBox())!.width).toBe(36);
    await item.hover();
    await expect(shown).toHaveAttribute("src", /_hover/);
    await page.mouse.move(0, 0);
    await expect(shown).not.toHaveAttribute("src", /_hover/);
  }
  expect(tops).toEqual([...tops].sort((a, b) => a - b));
});

for (const size of [
  [1568, 900],
  [1024, 700],
  [320, 640],
] as const)
  test(`View menu and section panel lie inside a window of ${size[0]} px`, async ({ page }) => {
    await open(page, size);
    await button(page, "View menu").click();
    const menu = page.getByRole("menu", { name: "View menu" });
    const box = await expectInside(menu, size);
    const anchor = (await button(page, "View menu").boundingBox())!;
    expect(Math.abs(box.x - anchor.x)).toBeLessThanOrEqual(1);
    for (const row of await menu.getByRole("menuitemcheckbox").all())
      if (await row.isEnabled()) await row.click({ trial: true });
    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);

    await button(page, "Section view button").click();
    const panel = page.getByRole("region", { name: "Section view" });
    await expectInside(panel, size);
    await page.screenshot({ path: test.info().outputPath("section-panel.png") });
    for (const name of ["Set viewing angle", "Reset section view"])
      await expectInside(panel.getByRole("button", { name }), size);
    expect((await panel.getByRole("slider", { name: "Section view slider" }).boundingBox())!.width).toBe(120);
    const last = (await button(page, "Section view button").boundingBox())!;
    const window = (await panel.boundingBox())!;
    expect(window.y + window.height).toBeLessThanOrEqual(last.y);
  });

test("the toolbar stays clear of the Preview's windows down to 1024 px", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, [1568, 900], PROJECT);
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await page.getByRole("link", { name: "Preview" }).click();
  const moves = page.getByRole("slider", { name: "Moves" });
  await moves.fill(String(Math.floor(Number(await moves.getAttribute("max")) / 2)));
  await expect(page.getByTestId("gcode-panel")).toBeVisible();
  for (const width of [1568, 1280, 1100, 1024]) {
    await page.setViewportSize({ width, height: 900 });
    await expectNoOverlap(page, ["view-cube-nav/view-cube-actions"]);
    await page.screenshot({ path: test.info().outputPath(`preview-${width}.png`) });
  }
});
