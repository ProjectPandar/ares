// Filament settings page rules and questions (TabFilament, Tab.cpp; ConfigManipulation.cpp).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const artifacts = `${root}target/web-e2e/filament-settings-rules/`;

function patched(name: string, patch: Record<string, string | string[]>) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, patch);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
}

const rulesDialog = (page: Page) => page.getByTestId("config-rules-dialog");

test("filament settings ask the max-speed and nozzle-range questions and grey pressure advance", async ({ page }) => {
  test.setTimeout(300_000);
  await open(
    page,
    patched("filament-questions", {
      filament_max_volumetric_speed: ["0.2"],
      enable_pressure_advance: ["0"],
      filament_type: ["PLA"],
      nozzle_temperature_range_low: ["180"],
      nozzle_temperature_range_high: ["240"],
      nozzle_temperature: ["230"],
    }),
  );
  await page.getByRole("button", { name: "Edit filament 1 settings" }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings" });
  await expect(filament).toBeVisible();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText("Too small max volumetric speed.\nValue was reset to 0.5");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const pressure = filament.locator('[data-option="pressure_advance"]');
  await expect(pressure).toBeDisabled();
  await expect(pressure).toHaveAttribute("title", /Enable pressure advance to use this setting\./);
  await expect(filament.locator('[data-option="filament_max_volumetric_speed"]')).toHaveValue("0.5");
  const temperature = filament.locator('[data-option="nozzle_temperature"]');
  await temperature.fill("260");
  await temperature.blur();
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText(
    "The nozzle may become clogged when the temperature is out of the recommended range.\nPlease make sure whether to use this temperature to print.\n\nThe recommended nozzle temperature for this filament type is [180, 240] degrees Celsius.",
  );
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});
