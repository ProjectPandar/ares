// Phone case for the Dependencies dialog (`Tab.cpp:8593-8720`): the dialog fits the
// viewport and its rows and buttons are 44 px high.
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const cube = `${repositoryRoot}tests/parity/cube10.stl`;

async function openDependencies(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const panel = page.getByRole("button", { name: "Settings panel", exact: true });
  if (await panel.isVisible()) await panel.click();
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const slider = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (slider.width * 5) / 6, y: slider.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const settings = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(settings).toBeVisible();
  await settings.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const widget = settings.locator('[data-option="compatible_printers"]');
  const all = widget.getByRole("checkbox", { name: "All", exact: true });
  if (await all.isChecked()) await all.uncheck();
  await widget.getByRole("button", { name: "Set...", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Compatible printers", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("dependency dialog fits the phone and keeps 44 px rows and buttons", async ({ page }) => {
  test.setTimeout(120_000);
  const dialog = await openDependencies(page);
  const viewport = page.viewportSize()!;
  const box = (await dialog.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
  const option = dialog.locator(".dependency-option").first();
  await expect(option).toBeVisible();
  expect((await option.boundingBox())!.height).toBeGreaterThanOrEqual(44);
  for (const name of ["OK", "Cancel"]) {
    const button = dialog.getByRole("button", { name, exact: true });
    expect((await button.boundingBox())!.height).toBeGreaterThanOrEqual(44);
  }
});
