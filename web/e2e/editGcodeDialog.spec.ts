// Edit Custom G-code dialog (`EditGCodeDialog.cpp`, `Tab.cpp:4401-4458`).
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/edit-gcode/`;
const fixture = `${root}tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf`;

async function developerConfig(page: Page) {
  mkdirSync(artifacts, { recursive: true });
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      theme: "light",
      mode: "advanced",
      installedPrinters: {
        BBL: { "Bambu Lab P1S": ["0.4"], "Bambu Lab X1 Carbon": ["0.4"] },
        Vivedino: { "Xplorer IDEX": ["0.4"], "Xplorer IQEX": ["0.4"] },
      },
      developerMode: true,
    },
  );
}

async function openFixture(page: Page) {
  await developerConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openPrinterSettings(page: Page) {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Machine G-code", exact: true }).click();
  return printer;
}

async function openDialog(page: Page, scope: Locator, key: string) {
  await scope.locator(`[data-edit-gcode="${key}"]`).click();
  const dialog = page.getByRole("dialog", { name: `Edit Custom G-code (${key})`, exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("treeitem", { name: "Presets", exact: true })).toBeVisible({ timeout: 60_000 });
  return dialog;
}

async function openFilamentAdvanced(page: Page) {
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(filament).toBeVisible();
  await filament.getByRole("tab", { name: "Advanced", exact: true }).click();
  return filament;
}

test("tree rows insert scalar and vector placeholders with the right selection, groups disable +, arrow keys move and undo restores", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const printer = await openPrinterSettings(page);
  const dialog = await openDialog(page, printer, "change_filament_gcode");
  const editor = dialog.getByRole("textbox", { name: "G-code", exact: true });
  const plus = dialog.getByRole("button", { name: "+", exact: true });

  // The specific group is expanded on open; selecting a group disables +, a parameter enables it.
  const specific = dialog.getByRole("treeitem", { name: "Specific for change_filament_gcode", exact: true });
  await expect(specific).toHaveAttribute("aria-expanded", "true");
  await specific.click();
  await expect(plus).toBeDisabled();
  await page.keyboard.press("ArrowDown");
  const layerNum = dialog.getByRole("treeitem", { name: "layer_num", exact: true });
  await expect(layerNum).toHaveAttribute("aria-selected", "true");
  await expect(plus).toBeEnabled();
  await page.keyboard.press("ArrowDown");
  await expect(dialog.getByRole("treeitem", { name: "layer_z", exact: true })).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowUp");
  await expect(layerNum).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowLeft");
  await expect(specific).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowLeft");
  await expect(specific).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("ArrowRight");
  await expect(specific).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("ArrowRight");
  await expect(layerNum).toHaveAttribute("aria-selected", "true");

  // Scalar in the middle of the text: only the node text is inserted, caret after it.
  await editor.fill("G1 X1");
  await editor.evaluate((element: HTMLTextAreaElement) => element.setSelectionRange(3, 3));
  await layerNum.click();
  await plus.click();
  await expect(editor).toHaveValue("G1 layer_numX1");
  expect(
    await editor.evaluate((element: HTMLTextAreaElement) => [element.selectionStart, element.selectionEnd]),
  ).toEqual([12, 12]);

  // A scalar at the end gets the leading newline.
  await editor.fill("G1 X1");
  await editor.evaluate((element: HTMLTextAreaElement) => element.setSelectionRange(5, 5));
  await layerNum.click();
  await plus.click();
  await expect(editor).toHaveValue("G1 X1\nlayer_num");
  expect(
    await editor.evaluate((element: HTMLTextAreaElement) => [element.selectionStart, element.selectionEnd]),
  ).toEqual([15, 15]);

  // Vector: position[] and the caret lands between the brackets.
  await dialog.getByRole("searchbox", { name: "Search G-code placeholders", exact: true }).fill("position");
  const position = dialog.getByRole("treeitem", { name: "position[]", exact: true });
  await expect(position).toBeVisible();
  await editor.fill("G1");
  await editor.evaluate((element: HTMLTextAreaElement) => element.setSelectionRange(2, 2));
  await position.click();
  await plus.click();
  const vectorValue = "G1\nposition[]";
  await expect(editor).toHaveValue(vectorValue);
  const vectorCaret = vectorValue.indexOf("[") + 1;
  expect(
    await editor.evaluate((element: HTMLTextAreaElement) => [element.selectionStart, element.selectionEnd]),
  ).toEqual([vectorCaret, vectorCaret]);

  // Undo after the insertion restores the text before it.
  await dialog.getByRole("searchbox", { name: "Search G-code placeholders", exact: true }).fill("");
  await editor.fill("M104 S200");
  await editor.evaluate((element: HTMLTextAreaElement) => element.setSelectionRange(10, 10));
  await dialog.getByRole("treeitem", { name: "layer_num", exact: true }).dblclick();
  await expect(editor).toHaveValue("M104 S200\nlayer_num");
  await page.keyboard.press("Control+z");
  await expect(editor).toHaveValue("M104 S200");

  // Escape and Cancel change nothing.
  await editor.fill("changed");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await openDialog(page, printer, "change_filament_gcode");
  const again = page.getByRole("dialog", { name: "Edit Custom G-code (change_filament_gcode)", exact: true });
  await expect(again.getByRole("textbox", { name: "G-code", exact: true })).not.toHaveValue("changed");
  await again.getByRole("textbox", { name: "G-code", exact: true }).fill("changed again");
  await again.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(again).toHaveCount(0);
});

test("search filters by key text only, keeps hit ancestors, marks the first hit and restores expansion", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const printer = await openPrinterSettings(page);
  const dialog = await openDialog(page, printer, "change_filament_gcode");
  const search = dialog.getByRole("searchbox", { name: "Search G-code placeholders", exact: true });
  const timestamps = dialog.getByRole("treeitem", { name: "Timestamps", exact: true });
  const objects = dialog.getByRole("treeitem", { name: "Objects Info", exact: true });
  await expect(objects).toHaveAttribute("aria-expanded", "false");
  await timestamps.locator(".edit-gcode-expander").click();
  await expect(timestamps).toHaveAttribute("aria-expanded", "true");

  await search.fill("position");
  await expect(dialog.getByRole("treeitem", { name: "[Global] Slicing State", exact: true })).toBeVisible();
  await expect(dialog.getByRole("treeitem", { name: "Read Write", exact: true })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await expect(dialog.getByRole("treeitem", { name: "position[]", exact: true })).toBeVisible();
  await expect(dialog.getByRole("treeitem", { name: "Objects Info", exact: true })).toHaveCount(0);
  await expect(dialog.locator("mark.edit-gcode-hit")).toHaveCount(1);
  await expect(dialog.locator("mark.edit-gcode-hit")).toHaveText("position");

  // Label words are not searched: only placeholder key text is.
  await search.fill("Layer number");
  await expect(dialog.getByRole("treeitem")).toHaveCount(0);

  await search.fill("");
  await expect(dialog.getByRole("treeitem", { name: "Objects Info", exact: true })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await expect(dialog.getByRole("treeitem", { name: "Timestamps", exact: true })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await expect(dialog.getByRole("treeitem", { name: "Presets", exact: true })).toBeVisible();
});

test("reserved keywords warn once or twice after an in-place edit and after OK writes the value", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const filament = await openFilamentAdvanced(page);
  const field = filament.locator('[data-option="filament_start_gcode"]');
  const warning = page.getByRole("alertdialog", { name: "Reserved keywords found in Filament start G-code" });

  await field.fill(";TYPE:Custom");
  await field.blur();
  await expect(warning).toBeVisible({ timeout: 30_000 });
  await expect(warning).toContainText("Following line :");
  await expect(warning).toContainText(";TYPE:Custom");
  await expect(warning).toContainText(
    "Please remove it, or G-code visualization and print time estimation will be broken.",
  );
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toHaveCount(0);

  await field.fill(";TYPE:Custom\n;WIPE_START");
  await field.blur();
  await expect(warning).toBeVisible({ timeout: 30_000 });
  await expect(warning).toContainText("Following lines :");
  await expect(warning).toContainText(";TYPE:Custom");
  await expect(warning).toContainText(";WIPE_START");
  await expect(warning).toContainText(
    "Please remove them, or G-code visualization and print time estimation will be broken.",
  );
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toHaveCount(0);

  let dialog = await openDialog(page, filament, "filament_start_gcode");
  await dialog.getByRole("textbox", { name: "G-code", exact: true }).fill(";TYPE:Custom");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(warning).toBeVisible({ timeout: 30_000 });
  await expect(warning).toContainText("Following line :");
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(field).toHaveValue(";TYPE:Custom, ; Filament gcode\n");

  dialog = await openDialog(page, filament, "filament_start_gcode");
  await dialog.getByRole("textbox", { name: "G-code", exact: true }).fill(";TYPE:Custom\n;WIPE_START");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(warning).toBeVisible({ timeout: 30_000 });
  await expect(warning).toContainText("Following lines :");
  await expect(warning).toContainText(";WIPE_START");
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(field).toHaveValue(";TYPE:Custom\n;WIPE_START, ; Filament gcode\n");
});

test("machine start, specific group, search hits and reserved keyword pictures match the document states", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const printer = await openPrinterSettings(page);

  let dialog = await openDialog(page, printer, "machine_start_gcode");
  await page.screenshot({ path: `${artifacts}machine-start-opened.png` });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  dialog = await openDialog(page, printer, "change_filament_gcode");
  const next = dialog.getByRole("treeitem", { name: "next_extruder", exact: true });
  await next.click();
  await expect(dialog.locator(".edit-gcode-detail-label")).toContainText("Next extruder");
  await expect(dialog.locator(".edit-gcode-detail-label")).toContainText("(integer)");
  await expect(dialog.locator(".edit-gcode-detail-tooltip")).toContainText(
    "Index of the filament that is being loaded",
  );
  await page.screenshot({ path: `${artifacts}change-filament-specific.png` });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  dialog = await openDialog(page, printer, "change_filament_gcode");
  await dialog.getByRole("searchbox", { name: "Search G-code placeholders", exact: true }).fill("layer");
  await expect(dialog.locator("mark.edit-gcode-hit").first()).toBeVisible();
  await page.screenshot({ path: `${artifacts}search-hits.png` });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  dialog = await openDialog(page, printer, "machine_start_gcode");
  const editor = dialog.getByRole("textbox", { name: "G-code", exact: true });
  await editor.fill(`${await editor.inputValue()}\n;TYPE:Custom`);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = page.getByRole("alertdialog", { name: "Reserved keywords found in Machine start G-code" });
  await expect(warning).toBeVisible({ timeout: 30_000 });
  await expect(warning).toContainText(";TYPE:Custom");
  await page.screenshot({ path: `${artifacts}reserved-keyword.png` });
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(printer.locator('[data-option="machine_start_gcode"]')).toHaveValue(/TYPE:Custom/);
});

test("phone layout shows the list above the editor with 44 px rows and controls", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const printer = await openPrinterSettings(page);
  const dialog = await openDialog(page, printer, "machine_start_gcode");
  await page.setViewportSize({ width: 390, height: 844 });
  const tree = dialog.getByRole("tree");
  const editor = dialog.getByRole("textbox", { name: "G-code", exact: true });
  const treeBox = (await tree.boundingBox())!;
  const editorBox = (await editor.boundingBox())!;
  expect(treeBox.y + treeBox.height).toBeLessThanOrEqual(editorBox.y + 1);
  const row = dialog.getByRole("treeitem", { name: "[Global] Slicing State", exact: true });
  const rowBox = (await row.boundingBox())!;
  expect(rowBox.height).toBeGreaterThanOrEqual(44);
  const plusBox = (await dialog.getByRole("button", { name: "+", exact: true }).boundingBox())!;
  expect(plusBox.width).toBeGreaterThanOrEqual(44);
  expect(plusBox.height).toBeGreaterThanOrEqual(44);
  const okBox = (await dialog.getByRole("button", { name: "OK", exact: true }).boundingBox())!;
  expect(okBox.height).toBeGreaterThanOrEqual(44);
  await page.screenshot({ path: `${artifacts}edit-gcode-phone.png` });
});

test("Presets tree has one page from each preset group and appends options without a page", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  const printer = await openPrinterSettings(page);
  const dialog = await openDialog(page, printer, "machine_start_gcode");
  const expander = (name: string) =>
    dialog.getByRole("treeitem", { name, exact: true }).locator(".edit-gcode-expander");
  await expander("Presets").click();
  for (const name of ["filament_preset", "physical_printer_preset", "print_preset", "printer_preset"]) {
    await expect(dialog.getByRole("treeitem", { name, exact: true })).toHaveAttribute("aria-level", "2");
  }

  // Print settings: the Quality page and the print option that is on no page (inherits).
  await expander("Print settings").click();
  await expect(dialog.getByRole("treeitem", { name: "Quality", exact: true })).toHaveAttribute("aria-level", "3");
  await expander("Quality").click();
  await expect(dialog.getByRole("treeitem", { name: "layer_height", exact: true })).toHaveAttribute("aria-level", "4");
  await expect(dialog.getByRole("treeitem", { name: "enforce_support_layers", exact: true })).toHaveAttribute(
    "aria-level",
    "3",
  );
  await expect(dialog.getByRole("treeitem", { name: "inherits", exact: true })).toHaveCount(0);
  await page.screenshot({ path: `${artifacts}presets-print-settings.png` });
  await expander("Print settings").click();

  // Filament settings: the Advanced page and its page-less option.
  await expander("Filament settings").click();
  await expect(dialog.getByRole("treeitem", { name: "Advanced", exact: true })).toHaveAttribute("aria-level", "3");
  await expander("Advanced").click();
  await expect(dialog.getByRole("treeitem", { name: "filament_start_gcode[]", exact: true })).toHaveAttribute(
    "aria-level",
    "4",
  );
  await expect(dialog.getByRole("treeitem", { name: "filament_extruder_variant[]", exact: true })).toHaveAttribute(
    "aria-level",
    "3",
  );
  await page.screenshot({ path: `${artifacts}presets-filament-settings.png` });
  await expander("Filament settings").click();

  // Printer settings: the Machine G-code page and its page-less option.
  await expander("Printer settings").click();
  await expect(dialog.getByRole("treeitem", { name: "Machine G-code", exact: true })).toHaveAttribute(
    "aria-level",
    "3",
  );
  await expander("Machine G-code").click();
  await expect(dialog.getByRole("treeitem", { name: "machine_start_gcode", exact: true })).toHaveAttribute(
    "aria-level",
    "4",
  );
  await expect(dialog.getByRole("treeitem", { name: "bed_custom_texture", exact: true })).toHaveAttribute(
    "aria-level",
    "3",
  );
  await page.screenshot({ path: `${artifacts}presets-printer-settings.png` });
});
