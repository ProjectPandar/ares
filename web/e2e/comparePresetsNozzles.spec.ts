import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { choosePrinterOption } from "./printerOptions";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/compare-nozzles/`;
const CONFIG = "Metadata/project_settings.config";
const CUBE = `${root}tests/parity/cube10.stl`;
const H2D_REFERENCE = `${root}tests/parity/nozzle-id-diameters/h2d-canonical-startup.3mf`;

test.use({ firstRunConfig: false });

async function setup(page: Page) {
  test.setTimeout(240_000);
  await page.goto("/");
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("button", { name: "BBL", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 120_000 });
  await expect(filaments).toHaveCount(0, { timeout: 120_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true })
    .click();
  await choosePrinterOption(page.getByRole("button", { name: "Nozzle diameter", exact: true }), "0.4 mm");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab X1 Carbon 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const boxOf = (page: Page) => page.getByRole("dialog", { name: "Compare presets", exact: true });

async function openCompare(page: Page) {
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = boxOf(page);
  await expect(box).toBeVisible();
  return box;
}

async function pickIn(box: ReturnType<typeof boxOf>, combo: string, option: string) {
  await box.getByRole("button", { name: combo, exact: true }).click();
  await box
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

const rowFor = (box: ReturnType<typeof boxOf>, page: Page, label: string) =>
  box.locator(".compare-option").filter({ has: page.getByText(label, { exact: true }) });

async function transferOnly(page: Page, box: ReturnType<typeof boxOf>, label: string) {
  await expect(box).toHaveAttribute("aria-busy", "false");
  await box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true }).check();
  const rows = box.locator(".compare-option");
  for (let index = 0; index < (await rows.count()); index++) await rows.nth(index).getByRole("checkbox").uncheck();
  const row = rowFor(box, page, label);
  await expect(row).toHaveCount(1);
  await row.getByRole("checkbox").check();
  await box.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(box).toHaveCount(0);
}

function configOf(path: string) {
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[CONFIG]!)) as Record<string, unknown>;
}

test("transfer X1C to H2D keeps the original values per variant in the saved project", async ({ page }) => {
  test.setTimeout(360_000);
  mkdirSync(artifacts, { recursive: true });
  await setup(page);
  const box = await openCompare(page);
  await pickIn(box, "Right printer preset", "Bambu Lab H2D 0.4 nozzle");
  await transferOnly(page, box, "Extruder count");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const saved = `${artifacts}x1c-to-h2d.3mf`;
  await downloadProjectFile(page, saved);
  const config = configOf(saved);
  const original = configOf(H2D_REFERENCE);
  const variants = (config.printer_extruder_variant as unknown[]).length;
  const originalVariants = (original.printer_extruder_variant as unknown[]).length;
  for (const key of ["printer_extruder_id", "retraction_length", "z_hop", "wipe_distance", "machine_max_speed_x"]) {
    const values = (config[key] as unknown[]).length;
    const originalValues = (original[key] as unknown[]).length;
    expect(values / variants, key).toBe(originalValues / originalVariants);
  }
  expect((config.nozzle_diameter as unknown[]).length).toBe(1);
});
