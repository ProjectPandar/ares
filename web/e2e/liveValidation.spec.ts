import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/live-validation/", import.meta.url));
const CANTILEVER = `${root}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const MULTI_BED = `${root}tests/parity/validation/print-bed-multi-used.3mf`;

function patched(source: string, changes: Record<string, unknown>, name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, changes);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const warnings = (page: Page) => page.getByTestId("slice-warning");
const errors = (page: Page) => warnings(page).filter({ has: page.locator("p", { hasText: /^Error:/ }) });

test("a validation error appears before Slice and clears after the setting is fixed", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "layer-height-live.3mf");
  await open(page, project);
  const error = errors(page);
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText("Error:\nLayer height cannot exceed nozzle diameter.");
  await expect(error).toHaveAttribute("data-level", "error");
  await error.getByRole("button", { name: "Jump to [cantilever-with-gap] (layer_height)", exact: true }).click();
  const field = page.getByTestId("object-process-settings").locator('[data-option="layer_height"]');
  await expect(field).toBeFocused();
  await field.fill("0.2");
  await field.press("Enter");
  await expect(error).toHaveCount(0);
});

test("bed/filament mismatch shows the window text built from the validation parameters", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(MULTI_BED, { hot_plate_temp: ["55", "0"] }, "bed-mismatch-window.3mf");
  await open(page, project);
  const error = errors(page);
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Error:\nPlate 1: High Temp Plate is not suggested for use printing filament 2 (Bambu PLA Basic). If you still want to do this print job, please set this filament's bed temperature to a number that is not zero.",
  );
});
