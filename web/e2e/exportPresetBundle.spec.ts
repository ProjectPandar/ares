import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PRESET = `${repositoryRoot}tests/presets/My X1C 0.4 nozzle.orca_printer`;
const PRINTER_JSON = `${repositoryRoot}target/web-e2e/My X1C 0.4 nozzle.json`;

async function openDialog(page: import("@playwright/test").Page) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export Preset Bundle…", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Export Preset Bundle" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test.use({ firstRunConfig: false });

test("the Export Preset Bundle dialog starts empty and exports the checked printer bundle", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(`${repositoryRoot}target/web-e2e/`, { recursive: true });
  await page.addInitScript(() => {
    if (localStorage.getItem("ares.config") === null) {
      localStorage.setItem(
        "ares.config",
        JSON.stringify({
          version: 1,
          theme: "dark",
          mode: "simple",
          gcodeWindow: true,
          installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
          printer: null,
          printers: {},
          installedFilaments: [],
          nozzleVolumeTypes: {},
          preferredFilamentMapMode: "Auto For Flush",
        }),
      );
    }
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const printerMember = unzipSync(readFileSync(PRESET))["printer/My X1C 0.4 nozzle.json"];
  writeFileSync(PRINTER_JSON, strFromU8(printerMember!));
  await page.getByTestId("preset-import-input").setInputFiles(PRINTER_JSON);
  const printerButton = page.getByRole("button", { name: "Printer preset", exact: true });
  const userPrinter = page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets" })
    .getByRole("option", { name: "My X1C 0.4 nozzle", exact: true });
  await expect
    .poll(
      async () => {
        await printerButton.click();
        const shown = await userPrinter.count();
        await page.keyboard.press("Escape");
        return shown;
      },
      { timeout: 30_000 },
    )
    .toBe(1);
  await printerButton.click();
  await userPrinter.click();
  await expect(printerButton).toHaveText("My X1C 0.4 nozzle");

  const dialog = await openDialog(page);
  await expect(dialog).toContainText("Please select a preset type you want to export");
  for (const label of [
    "Printer config bundle(.orca_printer)",
    "Filament bundle(.orca_filament)",
    "Printer presets(.zip)",
    "Filament presets(.zip)",
    "Process presets(.zip)",
  ]) {
    await expect(dialog.getByRole("radio", { name: new RegExp(label.replace(/[()]/g, "\\$&")) })).toBeVisible();
  }
  const bed = dialog.getByRole("checkbox", { name: "Include custom bed texture and model" });
  await expect(bed).toBeChecked();
  await expect(bed).toBeDisabled();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Please select at least one printer or filament.");

  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  await expect(bed).toBeEnabled();
  await expect(dialog).toContainText("User presets");
  const printer = dialog.getByRole("checkbox", { name: "My X1C 0.4 nozzle", exact: true });
  await expect(printer).toBeVisible();
  await printer.check();
  const [archive] = await Promise.all([
    page.waitForEvent("download"),
    dialog.getByRole("button", { name: "OK", exact: true }).click(),
  ]);
  expect(archive.suggestedFilename()).toBe("My X1C 0.4 nozzle.orca_printer");
  await archive.saveAs(`${repositoryRoot}target/web-e2e/export-preset-bundle.orca_printer`);
  expect(readFileSync(`${repositoryRoot}target/web-e2e/export-preset-bundle.orca_printer`).length).toBeGreaterThan(0);
  await expect(dialog).toHaveCount(0);
});
