import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";
import { choosePrinterOption } from "./printerOptions";

const OTHER = "0.14mm Detail @LH Stinger";
const dialog = (page: Page) => page.getByRole("dialog", { name: "Compare presets", exact: true });

test.use({ firstRunConfig: false });

async function setup(page: Page) {
  await page.goto("/");
  const printers = page.getByRole("dialog", { name: "Printer Selection" });
  await printers.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await printers.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await printers.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 60_000 });
  await expect(filaments).toHaveCount(0, { timeout: 60_000 });
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

test("Compare presets shows per-type boxes, equal buttons and both value columns", async ({ page }) => {
  await setup(page);
  const sidebar = page.getByTestId("sidebar");
  const compare = sidebar.getByRole("button", { name: "Compare presets", exact: true });
  await expect(compare).toBeVisible();
  await compare.click();

  const printer = (await sidebar.getByRole("button", { name: "Printer preset", exact: true }).getAttribute("title"))!;
  const box = dialog(page);
  await expect(box).toBeVisible();
  await expect(box.getByText("Select presets to compare", { exact: true })).toBeVisible();
  await expect(box.getByRole("button", { name: "Left printer preset", exact: true })).toHaveText(printer);
  await expect(box.getByRole("button", { name: "Right printer preset", exact: true })).toHaveText(printer);
  await expect(box.getByRole("button", { name: "Left filament preset", exact: true })).toHaveText(PRESETS.filament);
  await expect(box.getByRole("button", { name: "Right filament preset", exact: true })).toHaveText(PRESETS.filament);
  await expect(box.getByRole("button", { name: "Left process preset", exact: true })).toHaveText(PRESETS.process);
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(PRESETS.process);
  const showAll = box.getByRole("checkbox", { name: "Show all presets (including incompatible)", exact: true });
  await expect(showAll).not.toBeChecked();
  for (const kind of ["machine", "filament", "process"])
    await expect(box.getByTestId(`compare-equal-${kind}`)).toHaveAttribute("data-status", "equal");
  await expect(box.getByRole("table", { name: "Preset comparison" })).toHaveCount(0);

  await box.getByRole("button", { name: "Right process preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Right process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(OTHER);
  await expect(box.getByTestId("compare-equal-process")).toHaveAttribute("data-status", "not_equal");
  await expect(box.getByTestId("compare-equal-filament")).toHaveAttribute("data-status", "equal");
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  await expect(box.getByText(`"${PRESETS.process}" vs "${OTHER}"`, { exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Left Preset Value", exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Right Preset Value", exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Preset value", exact: true })).toBeVisible();
  const row = box.locator('[data-option="layer_height"]');
  await expect(row).toContainText("Layer height");
  await expect(row).toContainText("0.2");
  await expect(row).toContainText("0.14");
  await expect(box.getByText("Strength", { exact: true })).toBeVisible();
  await expect(box.getByText("Walls", { exact: true })).toBeVisible();

  await box.getByTestId("compare-equal-process").click();
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(PRESETS.process);
  await expect(box.getByTestId("compare-equal-process")).toHaveAttribute("data-status", "equal");
  await expect(box.getByTestId("compare-tree")).toHaveCount(0);

  await box.locator("header button.close").click();
  await expect(box).toHaveCount(0);
  await expect(compare).toBeVisible();
});

async function pick(page: Page, combo: string, option: string) {
  await page.getByRole("button", { name: combo, exact: true }).click();
  await page
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

async function pickIn(target: ReturnType<typeof dialog>, combo: string, option: string) {
  await target.getByRole("button", { name: combo, exact: true }).click();
  await target
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

async function expectRow(box: ReturnType<typeof dialog>, label: string, oldValue: string, newValue: string) {
  const row = box.locator(".compare-option").filter({ has: box.page().getByText(label, { exact: true }) });
  await expect(row).toHaveCount(1);
  await expect(row.locator("td").nth(1)).toHaveText(oldValue);
  await expect(row.locator("td").nth(2)).toHaveText(newValue);
}

test("Compare presets matches the 2.5.5 printer, process and filament rows", async ({ page }) => {
  test.setTimeout(180_000);
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await page.goto("/");
  await wizard.getByRole("button", { name: "BBL", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Creality", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "Creality Ender-3", exact: true }).check();
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 120_000 });
  await expect(filaments).toHaveCount(0, { timeout: 120_000 });
  await pick(page, "Printer preset", "Bambu Lab X1 Carbon");
  await choosePrinterOption(page.getByRole("button", { name: "Nozzle diameter", exact: true }), "0.4 mm");
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await expect(printer).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await pick(page, "Process preset", "0.20mm Standard @BBL X1C");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await pick(page, "Filament 1 preset", "Bambu PLA Basic @BBL X1C");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });

  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = dialog(page);
  await expect(box).toBeVisible();

  // Printer pair from the 2.5.5 printer-diff picture.
  await pickIn(box, "Left printer preset", "Creality Ender-3 0.4 nozzle");
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(
    box.getByText('"Creality Ender-3 0.4 nozzle" vs "Bambu Lab X1 Carbon 0.4 nozzle"', { exact: true }),
  ).toBeVisible();
  await expectRow(box, "Printable area", "0x0, 220x0, 220x220, 0x220", "0x0, 256x0, 256x256, 0x256");
  await expectRow(box, "Excluded bed area", "0x0", "0x0,18x0,18x28,0x28");
  await expectRow(box, "Printer structure", "I3", "CoreXY");
  await expectRow(box, "Use 3MF instead of G-code", "false", "true");
  await expectRow(box, "Scan first layer", "false", "true");
  await expectRow(box, "Radius", "47", "68");
  await expectRow(box, "Distance to rod", "40", "33");
  await expectRow(box, "Height to rod", "25", "34");
  await expectRow(box, "Height to lid", "25", "90");
  await expectRow(box, "Auxiliary part cooling fan", "false", "true");
  await expectRow(box, "Fan direction", "Undefined", "Left");
  await pickIn(box, "Left printer preset", "Bambu Lab X1 Carbon 0.4 nozzle");
  await expect(box.getByTestId("compare-tree")).toHaveCount(0);

  // Process pair from the 2.5.5 process-diff picture.
  await pickIn(box, "Right process preset", "0.20mm Strength @BBL X1C");
  await expect(
    box.getByText('"0.20mm Standard @BBL X1C" vs "0.20mm Strength @BBL X1C"', { exact: true }),
  ).toBeVisible();
  await expectRow(box, "Wall loops", "2", "6");
  await expectRow(box, "Sparse infill density", "15%", "25%");
  await expectRow(box, "Skin infill density", "15%", "25%");
  await expectRow(box, "Skeleton infill density", "15%", "25%");
  await box.getByTestId("compare-equal-process").click();
  await expect(box.getByTestId("compare-tree")).toHaveCount(0);

  // Filament pair from the 2.5.5 filament-diff picture; vectors show the value at N.
  await pickIn(box, "Right filament preset", "Bambu PLA Matte @BBL X1C");
  await expect(
    box.getByText('"Bambu PLA Basic @BBL X1C" vs "Bambu PLA Matte @BBL X1C"', { exact: true }),
  ).toBeVisible();
  await expectRow(box, "Filament ramming length", "5", "10");
  await expectRow(box, "Density", "1.26", "1.32");
  await expectRow(box, "Flow ratio", "0.98", "0.985");
  await expectRow(box, "Max volumetric speed", "21", "22");
  await expectRow(box, "Filament change", "30", "45");
  await box.locator("header button.close").click();
  await expect(box).toHaveCount(0);
});
