import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { projectDropDialog } from "./projectDrop";
import { test } from "./failureDiagnostics";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const PRINTER = "Bambu Lab X1 Carbon 0.4 nozzle";
const PLA = "Bambu PLA Basic @BBL X1C";
const STORED = [0, 205, 229, 211, 0, 237, 241, 253, 0];

async function installBambuLab(page: Page) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function rememberPrinter(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await installBambuLab(page);
  await page.evaluate(
    ({ name, pla, matrix }) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!);
      config.printers = {
        ...config.printers,
        [name]: {
          process: "0.20mm Standard @BBL X1C",
          filaments: [pla, pla, pla],
          filamentColours: ["#CF3020", "#307CC0", "#00C1AE"],
          filamentMultiColours: ["#CF3020", "#307CC0", "#00C1AE"],
          filamentColourTypes: ["1", "1", "1"],
          flushVolumesMatrix: matrix,
          flushVolumesVector: [140, 140, 140, 140, 140, 140],
          flushMultiplier: [0.3],
        },
      };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { name: PRINTER, pla: PLA, matrix: STORED },
  );
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function importCube(page: Page) {
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function choosePrinter(page: Page) {
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await printerPreset.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printerPreset).toHaveAttribute("title", PRINTER, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

const remembered = (page: Page) =>
  page.evaluate(
    (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name] as Record<string, number[]>,
    PRINTER,
  );

async function openPreferences(page: Page) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function setAutoFlush(page: Page, label: "All" | "Color" | "None") {
  const dialog = await openPreferences(page);
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await dialog.getByRole("combobox", { name: "Auto flush after changing..." }).selectOption({ label });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function recolourSlot(page: Page) {
  await page.getByTestId("filament-swatch-1").click();
  const picker = page.getByRole("dialog", { name: "Color Picker" });
  await expect(picker).toBeVisible();
  await picker.getByRole("textbox", { name: "Hex color" }).fill("#123456");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
}

test("the Preferences dialog stores theme, STEP defaults and Control values", async ({ page }) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  let dialog = await openPreferences(page);
  await expect(dialog.getByRole("tab", { name: "General", exact: true })).toHaveAttribute("aria-selected", "true");
  await dialog.getByRole("checkbox", { name: "Enable dark Mode" }).uncheck();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await dialog.getByRole("spinbutton", { name: "STEP importing: linear deflection" }).fill("0.02");
  await dialog.getByRole("spinbutton", { name: "STEP importing: angle deflection" }).fill("0.3");
  await dialog.getByRole("checkbox", { name: "STEP importing: Split into multiple objects" }).check();
  await expect(dialog.getByLabel("Quality level for Draco export", { exact: true })).toHaveValue("0");
  await dialog.getByLabel("Quality level for Draco export", { exact: true }).fill("8");
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await dialog.getByRole("combobox", { name: "Auto flush after changing..." }).selectOption({ label: "Color" });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  expect(
    await page.evaluate(() => {
      const config = JSON.parse(localStorage.getItem("ares.config")!) as {
        theme: string;
        stepImport: { linearDeflection: number; angleDeflection: number; splitCompound: boolean };
        preferences: { autoCalculateFlush: string; drcBits: number };
      };
      return {
        ...config.stepImport,
        theme: config.theme,
        autoFlush: config.preferences.autoCalculateFlush,
        drcBits: config.preferences.drcBits,
      };
    }),
  ).toEqual({
    linearDeflection: 0.02,
    angleDeflection: 0.3,
    splitCompound: true,
    theme: "light",
    autoFlush: "color change",
    drcBits: 8,
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  dialog = await openPreferences(page);
  await expect(dialog.getByRole("checkbox", { name: "Enable dark Mode" })).not.toBeChecked();
  await expect(dialog.getByRole("spinbutton", { name: "STEP importing: linear deflection" })).toHaveValue("0.02");
  await expect(dialog.getByRole("spinbutton", { name: "STEP importing: angle deflection" })).toHaveValue("0.3");
  await expect(dialog.getByRole("checkbox", { name: "STEP importing: Split into multiple objects" })).toBeChecked();
  await expect(dialog.getByLabel("Quality level for Draco export", { exact: true })).toHaveValue("8");
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await expect(dialog.getByRole("combobox", { name: "Auto flush after changing..." })).toHaveValue("color change");
});

test("Draco export quality accepts typed digits, clamps on Enter and keeps 0 lossless", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const dialog = await openPreferences(page);
  const draco = dialog.getByLabel("Quality level for Draco export", { exact: true });
  const stored = () =>
    page.evaluate(
      () =>
        (JSON.parse(localStorage.getItem("ares.config")!) as { preferences: { drcBits: number } }).preferences.drcBits,
    );
  await expect(draco).toHaveValue("0");
  await draco.fill("");
  await draco.pressSequentially("12");
  await expect(draco).toHaveValue("12");
  await expect.poll(stored).toBe(12);
  await draco.fill("");
  await draco.pressSequentially("5");
  await draco.press("Enter");
  await expect(draco).toHaveValue("8");
  await expect.poll(stored).toBe(8);
  await draco.fill("");
  await draco.pressSequentially("0");
  await expect(draco).toHaveValue("0");
  await expect.poll(stored).toBe(0);
});

test("Auto flush Color recalculates colours but not printer or filament changes", async ({ page }) => {
  test.setTimeout(240_000);
  await rememberPrinter(page);
  await setAutoFlush(page, "Color");
  await choosePrinter(page);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).toEqual(STORED);
  await importCube(page);
  const combo = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await combo.click();
  const other = page.getByRole("option").filter({ hasNotText: PLA }).filter({ hasText: "@BBL X1C" }).first();
  await other.click();
  await expect(combo).toHaveAttribute("title", /@BBL X1C/);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).toEqual(STORED);
  await recolourSlot(page);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).not.toEqual(STORED);
  const stored = (await remembered(page)).flushVolumesMatrix;
  expect([stored[5], stored[7]]).toEqual([STORED[5], STORED[7]]);
});

test("Auto flush None leaves printer, filament and colour changes untouched", async ({ page }) => {
  test.setTimeout(240_000);
  await rememberPrinter(page);
  await setAutoFlush(page, "None");
  await choosePrinter(page);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).toEqual(STORED);
  await importCube(page);
  const combo = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await combo.click();
  const other = page.getByRole("option").filter({ hasNotText: PLA }).filter({ hasText: "@BBL X1C" }).first();
  await other.click();
  await expect(combo).toHaveAttribute("title", /@BBL X1C/);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).toEqual(STORED);
  await recolourSlot(page);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).toEqual(STORED);
});

test("Load behavior Always Ask, Load All and Load Geometry Only control 3MF opening", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const setLoadBehavior = async (label: "Load All" | "Ask When Relevant" | "Always Ask" | "Load Geometry Only") => {
    const dialog = await openPreferences(page);
    const behavior = dialog.getByRole("combobox", { name: "Load behavior" });
    await expect(behavior).toBeVisible();
    await behavior.selectOption({ label });
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
  };
  const importPath = fixture("arachne/default-prisms.3mf");
  const status = page.getByTestId("status");
  const dialog3mf = projectDropDialog(page);
  await setLoadBehavior("Always Ask");
  await page.getByTestId("import-input").setInputFiles(importPath);
  await expect(dialog3mf).toBeVisible();
  await dialog3mf.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog3mf).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("0");
  await setLoadBehavior("Load All");
  await page.getByTestId("import-input").setInputFiles(importPath);
  await expect(dialog3mf).toHaveCount(0);
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByTestId("import-input").setInputFiles(importPath);
  await expect(dialog3mf).toHaveCount(0);
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("0");
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Generic Klipper Printer", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await setLoadBehavior("Load Geometry Only");
  await page.getByTestId("import-input").setInputFiles(fixture("three-mf-geometry-import/bambu-modern-nonempty.3mf"));
  await expect(dialog3mf).toHaveCount(0);
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("@MyKlipper");
});

test("Remove mixed temperature restriction lets a mixed-temperature project slice", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("validation/allow-mix-temp/mixed.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const notice = page.getByTestId("slice-warning").filter({ hasText: "Selected nozzle temperatures are incompatible" });
  await expect(notice).toContainText("Preferences / Control / Slicing / Remove mixed temperature restriction", {
    timeout: 60_000,
  });
  await expect(notice).toHaveAttribute("data-kind", "error");
  const slicePlate = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await expect(slicePlate).toBeDisabled();
  const dialog = await openPreferences(page);
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  const mixed = dialog.getByRole("checkbox", { name: "Remove mixed temperature restriction" });
  await expect(mixed).toBeVisible();
  await mixed.check();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(notice).toHaveAttribute("data-kind", "validation");
  await slicePlate.click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(notice).toHaveAttribute("data-kind", "validation");
});

test("Preview Default view type opens the sliced preview in that view", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const setDefaultView = async (label: string) => {
    const dialog = await openPreferences(page);
    await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
    const select = dialog.getByRole("combobox", { name: "Default view type" });
    await expect(select).toBeVisible();
    await select.selectOption({ label });
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
  };
  const sliceCube = async () => {
    await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
    await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  };
  await setDefaultView("Layer Height");
  await sliceCube();
  const viewType = page.getByTestId("view-type");
  await expect(viewType).toHaveValue("Height");
  await viewType.selectOption("Width");
  await setDefaultView("Last used");
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await sliceCube();
  await expect(viewType).toHaveValue("Width");
  await setDefaultView("Automatic");
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await sliceCube();
  await expect(viewType).toHaveValue("FeatureType");
});

test("Auto arrange plate after cloning controls the Clone dialog default", async ({ page }) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  let dialog = await openPreferences(page);
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await dialog.getByRole("checkbox", { name: "Auto arrange plate after cloning" }).uncheck();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  const openClone = async () => {
    const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
    await row.click({ button: "right" });
    await page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: /Clone/ }).click();
    const clone = page.getByRole("dialog", { name: "Clone", exact: true });
    await expect(clone).toBeVisible();
    return clone;
  };
  let clone = await openClone();
  await expect(clone.getByLabel(/Auto arrange plate after cloning/)).not.toBeChecked();
  await clone.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(clone).toHaveCount(0);
  dialog = await openPreferences(page);
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await dialog.getByRole("checkbox", { name: "Auto arrange plate after cloning" }).check();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  clone = await openClone();
  await expect(clone.getByLabel(/Auto arrange plate after cloning/)).toBeChecked();
});
