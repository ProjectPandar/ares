import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const h2c = "Bambu Lab H2C";
const p1s = "Bambu Lab P1S";
const h2cPreset = `${h2c} 0.4 nozzle`;
const p1sPreset = `${p1s} 0.4 nozzle`;
const h2cPla = "Bambu PLA Basic @BBL H2C 0.4 nozzle";
const p1sPla = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const flow = (page: Page, title: string) => page.getByRole("combobox", { name: `${title} flow`, exact: true });
const stored = (page: Page) =>
  page.evaluate(
    () =>
      (JSON.parse(localStorage.getItem("ares.config")!) as { nozzleVolumeTypes: Record<string, string[]> })
        .nozzleVolumeTypes,
  );

test.use({ firstRunConfig: false });

async function start(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { [h2c]: ["0.4"], [p1s]: ["0.4"] } },
      installedFilaments: [h2cPla, p1sPla],
      printer: h2cPreset,
      printers: {
        [h2cPreset]: { filaments: [h2cPla], process: "0.20mm Standard @BBL H2C" },
        [p1sPreset]: { filaments: [p1sPla], process: "0.20mm Standard @BBL P1S" },
      },
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", h2cPreset, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function switchPrinter(page: Page, option: string, preset: string) {
  await printer(page).click();
  await page.getByRole("option", { name: option, exact: true }).click();
  await expect(printer(page)).toHaveAttribute("title", preset, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

test("Hybrid is stored as Standard and comes back Standard across printer switches and reload", async ({ page }) => {
  await start(page);
  await flow(page, "Right Nozzle").selectOption("Hybrid");
  await expect(flow(page, "Right Nozzle")).toHaveValue("Hybrid");
  expect(await stored(page)).toEqual({ [h2cPreset]: ["Standard", "Standard"] });

  await switchPrinter(page, p1s, p1sPreset);
  await switchPrinter(page, h2c, h2cPreset);
  await expect(flow(page, "Left Nozzle")).toHaveValue("Standard");
  await expect(flow(page, "Right Nozzle")).toHaveValue("Standard");
  expect(await stored(page)).toEqual({ [h2cPreset]: ["Standard", "Standard"] });

  await flow(page, "Right Nozzle").selectOption("Hybrid");
  await expect(flow(page, "Right Nozzle")).toHaveValue("Hybrid");
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", h2cPreset, { timeout: 60_000 });
  await expect(flow(page, "Left Nozzle")).toHaveValue("Standard");
  await expect(flow(page, "Right Nozzle")).toHaveValue("Standard");
  expect(await stored(page)).toEqual({ [h2cPreset]: ["Standard", "Standard"] });
});
