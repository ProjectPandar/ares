import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const canvas = (page: Page) => shownTab(page).getByTestId("viewport").locator("canvas");

async function openGraphics(page: Page) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  return dialog;
}

async function setGraphics(page: Page, change: (dialog: ReturnType<Page["getByRole"]>) => Promise<void>) {
  const dialog = await openGraphics(page);
  await change(dialog);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function sliceCube(page: Page) {
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(shownTab(page).getByTestId("viewport")).not.toHaveAttribute("data-drawing");
}

const frame = (page: Page) => canvas(page).evaluate((element: HTMLCanvasElement) => element.toDataURL());

test("G-code Preview dimming and translucency values persist", async ({ page }) => {
  await ready(page);
  let dialog = await openGraphics(page);
  const dim = dialog.getByRole("checkbox", { name: "Dim lower layers" });
  const brightness = dialog.getByRole("spinbutton", { name: "Dimmed layer brightness" });
  const translucent = dialog.getByRole("checkbox", { name: "Translucent filaments" });
  await expect(dim).not.toBeChecked();
  await expect(brightness).toHaveValue("40");
  await expect(brightness).toBeDisabled();
  await expect(translucent).toBeChecked();
  await dim.check();
  await expect(brightness).toBeEnabled();
  await brightness.fill("20");
  await translucent.uncheck();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  expect(
    await page.evaluate(() => {
      const prefs = JSON.parse(localStorage.getItem("ares.config")!).preferences;
      return {
        dim: prefs.previewDimPreviousLayers,
        brightness: prefs.previewDimPreviousLayersBrightness,
        translucent: prefs.previewTranslucentFilaments,
      };
    }),
  ).toEqual({ dim: true, brightness: 20, translucent: false });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  dialog = await openGraphics(page);
  await expect(dialog.getByRole("checkbox", { name: "Dim lower layers" })).toBeChecked();
  await expect(dialog.getByRole("spinbutton", { name: "Dimmed layer brightness" })).toHaveValue("20");
  await expect(dialog.getByRole("checkbox", { name: "Translucent filaments" })).not.toBeChecked();
});

test("Dim lower layers and brightness change the one-layer preview", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  await sliceCube(page);
  const topLayer = page.getByRole("slider", { name: "Top layer", exact: true });
  await topLayer.focus();
  await page.keyboard.press("PageDown");
  await expect(topLayer).not.toHaveAttribute("aria-valuenow", "51");
  const normal = await frame(page);
  await setGraphics(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Dim lower layers" }).check();
  });
  await expect.poll(() => frame(page), { timeout: 15_000 }).not.toBe(normal);
  const dimmed = await frame(page);
  await setGraphics(page, async (dialog) => {
    await dialog.getByRole("spinbutton", { name: "Dimmed layer brightness" }).fill("15");
    await dialog.getByRole("spinbutton", { name: "Dimmed layer brightness" }).press("Tab");
  });
  await expect.poll(() => frame(page), { timeout: 15_000 }).not.toBe(dimmed);
});

test("Translucent filaments change the ColorPrint preview of an alpha filament", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("filament-swatch-1").click();
  const picker = page.getByRole("dialog", { name: "Color Picker" });
  await expect(picker).toBeVisible();
  await picker.getByRole("spinbutton", { name: "Opacity percent" }).fill("50");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const viewType = page.getByTestId("view-type");
  await expect(viewType).toBeVisible();
  await viewType.selectOption("ColorPrint");
  await expect(shownTab(page).getByTestId("viewport")).not.toHaveAttribute("data-drawing");
  const translucent = await frame(page);
  await setGraphics(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Translucent filaments" }).uncheck();
  });
  await expect.poll(() => frame(page), { timeout: 15_000 }).not.toBe(translucent);
});
