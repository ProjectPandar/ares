// Printer settings IDEX/IQEX mode table (`IMEXModesCtrl.cpp`, `Tab.cpp:6190-6319`).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/imex-modes-table/`;
const source = `${root}tests/parity/imex-plate-routing/window-single-primary.3mf`;
type Icon = { plate: number; action: string; x: number; y: number; tooltip?: string };

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      theme: "light",
      mode: "advanced",
      installedPrinters: {
        BBL: { "Bambu Lab P1S": ["0.4"] },
        Vivedino: { "Xplorer IDEX": ["0.4"], "Xplorer IQEX": ["0.4"] },
      },
      developerMode: true,
    },
  );
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}
async function choosePrinter(page: Page, name: string) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Printer preset", exact: true });
  await expect(list).toBeVisible();
  await list.getByRole("option", { name, exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}
async function openPrinterSettings(page: Page) {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  await expect(dialog.getByTestId("imex-modes")).toBeVisible({ timeout: 60_000 });
  return dialog;
}
async function savePreset(page: Page, dialog: ReturnType<Page["getByRole"]>, name: string) {
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  const field = save.getByRole("textbox");
  await expect.poll(() => field.inputValue()).not.toBe("");
  await field.fill(name);
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
}
async function expectPlateMode(page: Page, mode: string) {
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "imexMode")).toBe(true);
  const item = (await icons(page)).find(({ plate, action }) => plate === 0 && action === "imexMode")!;
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + item.x, box.y + item.y, { button: "right" });
  const menu = page.getByRole("menu", { name: "IDEX/IQEX mode", exact: true });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitemradio", { name: mode, exact: true })).toBeVisible();
}

test("IDEX printer settings adds, renames, cycles a mode and keeps it after reload", async ({ page }) => {
  test.setTimeout(120_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, source);
  await choosePrinter(page, "Xplorer IDEX");
  const dialog = await openPrinterSettings(page);
  const rows = dialog.getByTestId("imex-mode-row");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toHaveAttribute("data-mode-name", "primary");
  await expect(rows.nth(1)).toHaveAttribute("data-mode-name", "copy");
  await expect(rows.nth(2)).toHaveAttribute("data-mode-name", "mirror");
  await expect(dialog.getByLabel("Role legend")).toContainText("Primary");
  await expect(dialog.getByLabel("Role legend")).toContainText("Copy");
  await expect(dialog.getByLabel("Role legend")).toContainText("Mirror");
  await expect(dialog.getByLabel("Role legend")).not.toContainText("Span");

  await dialog.getByRole("button", { name: "Add Mode", exact: true }).click();
  await expect(rows).toHaveCount(4);
  const added = dialog.locator('[data-testid="imex-mode-row"][data-mode-row="3"]');
  await expect(added).toHaveAttribute("data-mode-name", "Mode 2");
  const nameInput = added.getByRole("textbox", { name: "Mode name", exact: true });
  await expect(nameInput).toHaveValue("Mode 2");
  await expect(added.getByRole("button", { name: "T1", exact: true })).toHaveAttribute("data-role", "primary");
  await expect(added.getByRole("button", { name: "T1", exact: true })).toBeDisabled();
  await expect(added.getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "inactive");
  await expect(added.getByRole("button", { name: "Reset mode", exact: true })).toHaveCount(0);
  await expect(added.getByRole("button", { name: "Mode name suggestions", exact: true })).toBeDisabled();

  await nameInput.fill("my-mode");
  await nameInput.blur();
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-name="my-mode"]')).toBeVisible({
    timeout: 30_000,
  });

  const row = dialog.locator('[data-testid="imex-mode-row"][data-mode-name="my-mode"]');
  const tool2 = row.getByRole("button", { name: "T2", exact: true });
  await tool2.click();
  await expect(row.getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "copy", {
    timeout: 30_000,
  });
  await row.getByRole("button", { name: "T2", exact: true }).click();
  await expect(row.getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "mirror", {
    timeout: 30_000,
  });

  await savePreset(page, dialog, "My IDEX");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute("title", "My IDEX", {
    timeout: 60_000,
  });
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(source);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await choosePrinter(page, "My IDEX");
  await expectPlateMode(page, "my-mode");
});

function iqexFixture(path: string) {
  const entries = unzipSync(readFileSync(source));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  const profile = JSON.parse(
    readFileSync(`${root}OrcaSlicer/resources/profiles/Vivedino/machine/Xplorer IQEX 0.4 nozzle.json`, "utf8"),
  ) as Record<string, unknown>;
  for (const key of [
    "is_imex",
    "imex_firmware_managed_zones",
    "imex_gantry_count",
    "imex_tools_per_gantry",
    "imex_tool_layout",
    "imex_nozzle_clearance_x",
    "imex_nozzle_clearance_y",
    "imex_carriage_margin",
    "imex_viz_theme",
    "imex_mode_names",
    "imex_mode_active_tools",
    "imex_mode_gcodes",
    "nozzle_diameter",
    "printer_extruder_id",
    "printer_extruder_variant",
    "extruder_type",
    "extruder_variant_list",
  ]) {
    if (key in profile) settings[key] = profile[key];
  }
  settings.printer_settings_id = "Xplorer IQEX 0.4 nozzle";
  settings.printer_model = "Xplorer IQEX";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(path, zipSync(entries));
}

test("reset arrows follow saved rows, reset restores saved values and suggestions filter taken names", async ({
  page,
}) => {
  test.setTimeout(180_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, source);
  await choosePrinter(page, "Xplorer IDEX");
  const dialog = await openPrinterSettings(page);
  const rows = dialog.getByTestId("imex-mode-row");
  await expect(rows).toHaveCount(3);
  await expect(dialog.getByRole("button", { name: "Reset mode", exact: true })).toHaveCount(3);
  await expect(rows.nth(0).getByRole("button", { name: "T1", exact: true })).toHaveAttribute("data-role", "primary");
  await expect(rows.nth(0).getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "inactive");
  await expect(rows.nth(1).getByRole("button", { name: "T1", exact: true })).toBeDisabled();
  await expect(rows.nth(1).getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "copy");
  await expect(rows.nth(2).getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "mirror");

  await dialog.getByRole("button", { name: "Add Mode", exact: true }).click();
  await expect(rows).toHaveCount(4);
  const added = rows.nth(3);
  await expect(added).toHaveAttribute("data-mode-name", "Mode 2");
  await expect(added.getByRole("button", { name: "Reset mode", exact: true })).toHaveCount(0);

  const copyRow = rows.nth(1);
  await copyRow.getByRole("button", { name: "T2", exact: true }).click();
  await expect(copyRow.getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "mirror", {
    timeout: 30_000,
  });
  const copyReset = copyRow.getByRole("button", { name: "Reset mode", exact: true });
  await expect(copyReset).toHaveClass(/dirty/);
  await copyReset.click();
  await expect(copyRow.getByRole("button", { name: "T2", exact: true })).toHaveAttribute("data-role", "copy", {
    timeout: 30_000,
  });
  await expect(copyReset).not.toHaveClass(/dirty/);

  await copyRow.getByRole("button", { name: "Edit G-code", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Edit G-code", exact: true });
  await expect(editor).toBeVisible();
  await editor.getByRole("textbox", { name: "Edit G-code", exact: true }).fill("G28");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(copyRow.getByRole("textbox", { name: "G-code", exact: true })).toHaveValue("G28");
  await expect(copyReset).toHaveClass(/dirty/);
  await copyReset.click();
  await expect(copyRow.getByRole("textbox", { name: "G-code", exact: true })).toHaveValue("SET_PRINT_MODE MODE=COPY", {
    timeout: 30_000,
  });

  const mirrorName = rows.nth(2).getByRole("textbox", { name: "Mode name", exact: true });
  await mirrorName.fill("custom-mirror");
  await mirrorName.blur();
  await expect(dialog.locator('[data-mode-name="custom-mirror"]')).toBeVisible({ timeout: 30_000 });
  const newRow = dialog.locator('[data-testid="imex-mode-row"][data-mode-row="3"]');
  await newRow.getByRole("button", { name: "Mode name suggestions", exact: true }).click();
  const suggestions = newRow.getByRole("listbox", { name: "Mode name suggestions" });
  await expect(suggestions.getByRole("option")).toHaveText(["mirror"]);
  await suggestions.getByRole("option", { name: "mirror", exact: true }).click();
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-row="3"]')).toHaveAttribute(
    "data-mode-name",
    "mirror",
    { timeout: 30_000 },
  );

  const duplicate = dialog.locator('[data-testid="imex-mode-row"][data-mode-row="2"]');
  const duplicateName = duplicate.getByRole("textbox", { name: "Mode name", exact: true });
  await duplicateName.fill("copy");
  await duplicateName.blur();
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-row="2"]')).toHaveAttribute(
    "data-mode-name",
    "copy 2",
    { timeout: 30_000 },
  );
  const blank = dialog.locator('[data-testid="imex-mode-row"][data-mode-row="1"]');
  const blankName = blank.getByRole("textbox", { name: "Mode name", exact: true });
  await blankName.fill("Primary");
  await blankName.blur();
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-row="1"]')).toHaveAttribute(
    "data-mode-name",
    "Mode 2",
    { timeout: 30_000 },
  );
});

test("IQEX table draws four tiles in two rows, Span legend, light and dark themes and 390px touch targets", async ({
  page,
}) => {
  test.setTimeout(180_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}iqex.3mf`;
  iqexFixture(input);
  await developerConfig(page);
  await openProject(page, input);
  await choosePrinter(page, "Xplorer IQEX");
  let dialog = await openPrinterSettings(page);
  const rows = dialog.getByTestId("imex-mode-row");
  await expect(rows).toHaveCount(7);
  await expect(dialog.getByLabel("Role legend")).toContainText("Span");
  const primary = rows.nth(0);
  await expect(primary.getByRole("button", { name: /^T\d$/ })).toHaveCount(4);
  const boxes = await primary.locator(".imex-tile").evaluateAll((elements) =>
    elements.map((element) => ({
      label: element.textContent,
      x: Math.round(element.getBoundingClientRect().x),
      y: Math.round(element.getBoundingClientRect().y),
    })),
  );
  const at = (label: string) => boxes.find((box) => box.label === label)!;
  expect(at("T1").y).toBe(at("T2").y);
  expect(at("T3").y).toBe(at("T4").y);
  expect(at("T1").y).toBeLessThan(at("T3").y);
  expect(at("T1").x).toBeLessThan(at("T2").x);
  expect(at("T3").x).toBeLessThan(at("T4").x);
  await dialog.getByTestId("imex-modes").scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${artifacts}iqex-light.png` });
  await dialog.locator("header button.close").first().click();
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  dialog = await openPrinterSettings(page);
  await expect(dialog.getByTestId("imex-modes")).toBeVisible();
  await dialog.getByTestId("imex-modes").scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${artifacts}iqex-dark.png` });
  await dialog.locator("header button.close").first().click();
  await page.getByRole("button", { name: "Light theme", exact: true }).click();

  await page.setViewportSize({ width: 390, height: 844 });
  await openProject(page, source);
  const panelToggle = page.getByRole("button", { name: "Settings panel", exact: true });
  if (await panelToggle.isVisible()) await panelToggle.click();
  await choosePrinter(page, "Xplorer IDEX");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  await expect(dialog.getByTestId("imex-modes")).toBeVisible({ timeout: 60_000 });
  const touch = await dialog
    .getByTestId("imex-mode-row")
    .first()
    .locator(".imex-tile")
    .evaluateAll((elements) =>
      elements.map((element) => {
        const rect = element.getBoundingClientRect();
        return [Math.round(rect.width), Math.round(rect.height)];
      }),
    );
  for (const [width, height] of touch) {
    expect(width).toBeGreaterThanOrEqual(44);
    expect(height).toBeGreaterThanOrEqual(44);
  }
  const overflow = await dialog
    .getByTestId("imex-modes")
    .evaluate((element) => element.scrollWidth - element.clientWidth);
  expect(overflow).toBeLessThanOrEqual(1);
  await dialog.getByTestId("imex-modes").evaluate((element) => {
    let node = element.parentElement;
    while (node) {
      if (node.scrollHeight > node.clientHeight + 2 && /(auto|scroll)/.test(getComputedStyle(node).overflowY)) {
        const rect = element.getBoundingClientRect();
        const parentRect = node.getBoundingClientRect();
        node.scrollTop += rect.top - parentRect.top - 8;
        return `${node.className}:${node.scrollTop}`;
      }
      node = node.parentElement;
    }
    return "none";
  });
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${artifacts}idex-390.png` });
});

test("removing a mode resets plates in one undo step, rename leaves the stored name and undo keeps the row removed", async ({
  page,
  context,
}) => {
  test.setTimeout(180_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, source);
  await choosePrinter(page, "Xplorer IDEX");
  const tooltip = async (target: Page) =>
    (await icons(target)).find(({ plate, action }) => plate === 0 && action === "imexMode")?.tooltip;
  const setCopy = async (target: Page) => {
    await expect.poll(async () => (await icons(target)).some(({ action }) => action === "imexMode")).toBe(true);
    const icon = (await icons(target)).find(({ plate, action }) => plate === 0 && action === "imexMode")!;
    const box = (await viewport(target).locator("canvas").boundingBox())!;
    await target.mouse.click(box.x + icon.x, box.y + icon.y);
    await expect
      .poll(async () => await tooltip(target), { timeout: 30_000 })
      .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");
  };
  await setCopy(page);

  // Rename alone: the plate keeps its stored copy name and still shows it.
  let dialog = await openPrinterSettings(page);
  const copyName = dialog
    .locator('[data-testid="imex-mode-row"][data-mode-name="copy"]')
    .getByRole("textbox", { name: "Mode name", exact: true });
  await copyName.fill("renamed");
  await copyName.blur();
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-name="renamed"]')).toBeVisible({
    timeout: 30_000,
  });
  await dialog.locator("header button.close").first().click();
  await expect
    .poll(async () => await tooltip(page))
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");

  // Removing the copy mode resets the plate using it to Primary.
  const second = await context.newPage();
  await developerConfig(second);
  await openProject(second, source);
  await choosePrinter(second, "Xplorer IDEX");
  await setCopy(second);
  dialog = await openPrinterSettings(second);
  const copyRow = dialog.locator('[data-testid="imex-mode-row"][data-mode-name="copy"]');
  await copyRow.getByRole("button", { name: "Remove mode", exact: true }).click();
  await expect(dialog.getByTestId("imex-mode-row")).toHaveCount(2, { timeout: 30_000 });
  await dialog.locator("header button.close").first().click();
  await expect
    .poll(async () => await tooltip(second), { timeout: 30_000 })
    .toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");

  const removed = `${artifacts}removed-mode.3mf`;
  await downloadProjectFile(second, removed);
  const removedModel = strFromU8(unzipSync(readFileSync(removed))["Metadata/model_settings.config"]);
  expect(removedModel).not.toContain("imex_parallel_mode");

  await second.keyboard.press("Control+z");
  await expect
    .poll(async () => await tooltip(second), { timeout: 30_000 })
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");
  const undone = `${artifacts}undone-mode.3mf`;
  await downloadProjectFile(second, undone);
  const undoneModel = strFromU8(unzipSync(readFileSync(undone))["Metadata/model_settings.config"]);
  expect(undoneModel).toContain('key="imex_parallel_mode" value="copy"');

  dialog = await openPrinterSettings(second);
  await expect(dialog.getByTestId("imex-mode-row")).toHaveCount(2);
  await expect(dialog.locator('[data-testid="imex-mode-row"][data-mode-name="copy"]')).toHaveCount(0);
});

test("disabled role tiles keep full colour and Pre-slice warnings toggles and persists", async ({ page }) => {
  test.setTimeout(120_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, source);
  await choosePrinter(page, "Xplorer IDEX");
  let dialog = await openPrinterSettings(page);
  const primaryT1 = dialog.locator('[data-testid="imex-mode-row"][data-mode-name="primary"] .imex-tile').first();
  await expect(primaryT1).toBeDisabled();
  await expect(primaryT1).toHaveCSS("opacity", "1");
  const warning = dialog.getByRole("checkbox", { name: "Pre-slice warnings", exact: true });
  await expect(warning).toBeEnabled();
  await expect(warning).toBeChecked();
  await warning.click();
  await expect(warning).not.toBeChecked();
  await expect
    .poll(() =>
      page.evaluate(() => JSON.parse(localStorage.getItem("ares.config") ?? "{}").imexPreSliceWarnings as unknown),
    )
    .toBe(false);
  await dialog.locator("header button.close").first().click();
  await page.reload();
  await openProject(page, source);
  await choosePrinter(page, "Xplorer IDEX");
  dialog = await openPrinterSettings(page);
  const persisted = dialog.getByRole("checkbox", { name: "Pre-slice warnings", exact: true });
  await expect(persisted).toBeEnabled();
  await expect(persisted).not.toBeChecked();
  await persisted.click();
  await expect(persisted).toBeChecked();
});
