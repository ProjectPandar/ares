// A damaged stored preset document stays in browser storage and is skipped with a notice; the other
// saved presets still load and remain selectable.
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const fixture = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

test("a damaged stored preset document stays stored, the other presets load and a notice is shown", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openProject(page);
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.34");
  await density.blur();
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Stored Filament");
  await expect(save.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("button.close").first().click();

  const damaged = await page.evaluate(() => {
    const key = "ares.filamentPresets";
    const record = JSON.parse(localStorage.getItem(key)!);
    record.documents.push("{damaged");
    const raw = JSON.stringify(record);
    localStorage.setItem(key, raw);
    return raw;
  });

  await openProject(page);
  const notice = page.getByTestId("preset-load-notice");
  await expect(notice).toBeVisible({ timeout: 60_000 });
  await expect(notice).toContainText("skipped");
  expect(await page.evaluate(() => localStorage.getItem("ares.filamentPresets"))).toBe(damaged);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  await expect(page.getByRole("option", { name: "Stored Filament", exact: true })).toBeVisible();
});
