// Opening a `.gcode` file for preview: default view and the Settings block
// (`Plater.cpp:18215-18390`; `GCodeViewer.cpp:5359-5416`).
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/open-gcode-preview/", import.meta.url));
const settings = (page: Page) => page.getByTestId("legend-settings");

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function sliceAndExport(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
}

test("opening a G-code file previews it and shows Settings in Line Type only", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const path = `${artifacts}plate_1.gcode`;
  await ready(page);
  await sliceAndExport(page, path);

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("view-type")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId("view-type")).toHaveValue("FeatureType");
  await expect(settings(page)).toBeVisible();
  await expect(settings(page)).toContainText("Settings");
  await expect(settings(page)).toContainText("Printer:");
  await expect(settings(page)).toContainText("Print settings:");
  await expect(settings(page)).toContainText("Filament:");

  await page.getByTestId("view-type").selectOption("Summary");
  await expect(settings(page)).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("ColorPrint");
  await expect(settings(page)).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("FeatureType");
  await expect(settings(page)).toBeVisible();
});

test("a sliced project has no Settings block", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await expect(settings(page)).toHaveCount(0);
});
