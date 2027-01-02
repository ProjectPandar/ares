import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("Control+P opens Preferences; other dialogs and modified chords do not", async ({ page }) => {
  await ready(page);
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await page.keyboard.press("Control+p");
  await expect(preferences).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);

  await page.keyboard.press("Control+Shift+p");
  await expect(preferences).toHaveCount(0);
  await page.keyboard.press("Control+Alt+p");
  await expect(preferences).toHaveCount(0);

  await page.keyboard.press("?");
  const shortcuts = page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true });
  await expect(shortcuts).toBeVisible();
  await page.keyboard.press("Control+p");
  await expect(preferences).toHaveCount(0);
  await expect(shortcuts).toBeVisible();
});

test("the top menu holds Preferences directly", async ({ page }) => {
  await ready(page);
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Menu", exact: true });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem")).toHaveText([/Preferences/, /View/]);
  await expect(page.getByRole("button", { name: "View", exact: true })).toHaveCount(0);
  await menu.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("one invalid preference falls back to its default and keeps the rest of the config", async ({ page }) => {
  await ready(page);
  const stored = await page.evaluate(() => {
    const config = JSON.parse(localStorage.getItem("ares.config")!) as Record<string, unknown>;
    config.theme = "light";
    config.useInches = true;
    config.preferences = {
      autoCalculateFlush: "bogus",
      autoArrange: "yes",
      projectLoadBehaviour: "nonsense",
      groupFilamentPresets: "9",
      previewDefaultViewType: 7,
      cameraNavigationStyle: "2",
      cameraOrbitMult: "99",
      leftMouseDragAction: 8,
      previewDimPreviousLayersBrightness: 500,
      noWarnWhenModifiedGcodes: true,
    };
    localStorage.setItem("ares.config", JSON.stringify(config));
    return { printer: config.printer as string | null, printers: config.printers as Record<string, unknown> };
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  const kept = await page.evaluate(() => {
    const config = JSON.parse(localStorage.getItem("ares.config")!) as Record<string, any>;
    return {
      exists: config !== null,
      printer: config.printer,
      printerCount: Object.keys(config.printers ?? {}).length,
      useInches: config.useInches,
    };
  });
  expect(kept).toEqual({
    exists: true,
    printer: stored.printer,
    printerCount: Object.keys(stored.printers).length,
    useInches: true,
  });
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("combobox", { name: "Group user filament presets" })).toHaveValue("1");
  await expect(dialog.getByRole("combobox", { name: "Load behavior" })).toHaveValue("load_all");
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await expect(dialog.getByRole("combobox", { name: "Auto flush after changing..." })).toHaveValue("all");
  await expect(dialog.getByRole("checkbox", { name: "Auto arrange plate after cloning" })).toBeChecked();
  await expect(dialog.getByRole("combobox", { name: "Camera style" })).toHaveValue("0");
  await expect(dialog.getByRole("textbox", { name: "Orbit speed multiplier" })).toHaveValue("1.0");
  await expect(dialog.getByRole("combobox", { name: "Left Mouse Drag" })).toHaveValue("2");
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  await expect(dialog.getByRole("combobox", { name: "Default view type" })).toHaveValue("auto");
  await expect(dialog.getByRole("spinbutton", { name: "Dimmed layer brightness" })).toHaveValue("40");
});

test("the General page has no shortcut hint line", async ({ page }) => {
  await ready(page);
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".preferences-shortcut")).toHaveCount(0);
  await expect(dialog.getByText(/opens this dialog/)).toHaveCount(0);
});
