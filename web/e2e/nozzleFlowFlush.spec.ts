import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { PROJECT_CONFIG } from "./presetSelectOracle";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const flow = (page: Page) => page.getByRole("combobox", { name: "Right Nozzle flow", exact: true });

function legalProject(out: string) {
  const entries = unzipSync(readFileSync(fixture("master-extruder-id/stock-right-only.3mf")));
  const settings = JSON.parse(strFromU8(entries[PROJECT_CONFIG]));
  settings.master_extruder_id = "2";
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(settings));
  writeFileSync(out, zipSync(entries));
  return out;
}

async function openProject(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function savedMatrix(page: Page, path: string): Promise<number[]> {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const save = page.getByRole("menuitem", { name: "Save Project", exact: true });
  await expect(save).toBeEnabled({ timeout: 5_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), save.click()]);
  await download.saveAs(path);
  const settings = JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]));
  return (settings.flush_volumes_matrix as string[]).map(Number);
}

async function sliceMatrix(page: Page): Promise<number[]> {
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const stream = await download.createReadStream();
  const chunks: Buffer[] = [];
  for await (const chunk of stream) chunks.push(Buffer.from(chunk));
  const gcode = Buffer.concat(chunks).toString("utf8");
  const line = /^; flush_volumes_matrix = (.+)$/m.exec(gcode);
  expect(line, "G-code header has flush_volumes_matrix").not.toBeNull();
  return line![1].split(",").map(Number);
}

const cell = (dialog: Locator, from: number, to: number) =>
  dialog.getByRole("spinbutton", { name: `Flushing volume from filament ${from} to filament ${to}`, exact: true });

// Tab.cpp:2604-2609 runs auto_calc_flushing_volumes(-1, extruder_idx) on a flow switch; Plater.cpp:7004-7134
// recalculates only that nozzle's block and writes it into project values. The minimum comes from the
// variant-resolved full_config (Plater.cpp:1251-1314, PrintConfig.cpp:11702-11796): right High Flow is
// 148 mm3 and right Standard is 145 mm3 on this project.
test("switching the right nozzle to High Flow recalculates its flushing block", async ({ page }, info) => {
  test.setTimeout(180_000);
  await openProject(page, legalProject(info.outputPath("legal.3mf")));
  await flow(page).selectOption("High Flow");
  expect(await savedMatrix(page, info.outputPath("high-flow.3mf"))).toEqual([0, 140, 140, 0, 0, 395, 677, 0]);
});

test("a flow switch replaces the switched nozzle's dialog edits and keeps the other block", async ({ page }, info) => {
  test.setTimeout(180_000);
  await openProject(page, legalProject(info.outputPath("legal.3mf")));
  await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  await cell(dialog, 1, 2).fill("300");
  await dialog.getByRole("combobox", { name: "Extruder", exact: true }).selectOption({ label: "Right extruder" });
  await cell(dialog, 1, 2).fill("400");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await flow(page).selectOption("High Flow");
  expect(await savedMatrix(page, info.outputPath("edited.3mf"))).toEqual([0, 300, 140, 0, 0, 395, 677, 0]);
});

test("switching High Flow and back to Standard recalculates twice", async ({ page }, info) => {
  test.setTimeout(180_000);
  await openProject(page, legalProject(info.outputPath("legal.3mf")));
  await flow(page).selectOption("High Flow");
  await flow(page).selectOption("Standard");
  expect(await savedMatrix(page, info.outputPath("back-standard.3mf"))).toEqual([0, 140, 140, 0, 0, 392, 674, 0]);
});

test("auto flush off keeps the flushing matrix on a flow switch", async ({ page }, info) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await page.evaluate(() => {
    localStorage.setItem(
      "ares.config",
      JSON.stringify({
        version: 1,
        theme: "dark",
        mode: "simple",
        gcodeWindow: true,
        installedPrinters: {},
        printer: null,
        printers: {},
        installedFilaments: [],
        nozzleVolumeTypes: {},
        preferredFilamentMapMode: "Auto For Flush",
        useInches: false,
        preferences: { autoCalculateFlush: "disabled" },
      }),
    );
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await expect(wizard).toBeVisible({ timeout: 60_000 });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filamentStep = page.getByRole("dialog", { name: "Filament Selection", exact: true });
  await expect(filamentStep).toBeVisible({ timeout: 60_000 });
  await filamentStep.getByRole("button", { name: "Finish", exact: true }).click();
  await expect(filamentStep).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(legalProject(info.outputPath("legal-off.3mf")));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Bambu Lab H2D", exact: true }).click();
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab H2D 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await flow(page).selectOption("High Flow");
  await expect(flow(page)).toHaveValue("High Flow");
  const saved = await savedMatrix(page, info.outputPath("off.3mf"));
  expect(saved).toEqual([0, 0]);
  expect(await sliceMatrix(page)).toEqual(saved);
});

test("auto flush on writes the recalculated matrix to the saved project and the slice", async ({ page }, info) => {
  test.setTimeout(240_000);
  await openProject(page, legalProject(info.outputPath("legal-on.3mf")));
  await flow(page).selectOption("High Flow");
  const saved = await savedMatrix(page, info.outputPath("on.3mf"));
  expect(saved).toEqual([0, 140, 140, 0, 0, 395, 677, 0]);
  expect(await sliceMatrix(page)).toEqual(saved);
});
