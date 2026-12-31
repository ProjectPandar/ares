// Preview legend Filament Grouping block (GCodeViewer.cpp:3770-4037, 5623-5625).
import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { plateGroupingProject } from "./plateGroupingProject";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/preview-filament-grouping/", import.meta.url));

const status = (page: Page) => page.getByTestId("status");
const block = (page: Page) => page.getByTestId("filament-grouping");

async function installBambu(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function importAndSlice(page: Page, project: string) {
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("view-type")).toBeVisible({ timeout: 120_000 });
}

const fresh = (name: string) => {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
};

test("Filament Grouping appears on a BBL multi-nozzle slice in Filament and Summary only", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("block");
  await installBambu(page);
  await importAndSlice(page, plateGroupingProject(`${work}grouping.3mf`));
  const viewType = page.getByTestId("view-type");
  await viewType.selectOption("ColorPrint");
  await expect(block(page)).toBeVisible();
  await expect(block(page)).toContainText("Filament Grouping");
  await expect(block(page)).toContainText("Left nozzle");
  await expect(block(page)).toContainText("Right nozzle");
  await expect(block(page)).toContainText("Please place filaments on the printer based on grouping result.");
  await expect(block(page)).toContainText("Regroup filament");
  await expect(block(page).locator(".filament-group-item").first()).toContainText("PLA");

  await viewType.selectOption("Summary");
  await expect(block(page)).toBeVisible();
  await viewType.selectOption("Speed");
  await expect(block(page)).toHaveCount(0);
  await viewType.selectOption("FeatureType");
  await expect(block(page)).toHaveCount(0);

  await viewType.selectOption("ColorPrint");
  await block(page).getByRole("button", { name: "Regroup filament", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Filament grouping" })).toBeVisible();
});
