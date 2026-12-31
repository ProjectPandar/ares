import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/published-project/", import.meta.url));
const BASE = `${repositoryRoot}tests/parity/published-load/published-cube.3mf`;
const ORDINARY = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const PROCESS = "0.20mm Standard @Creality Ender3 0.2";
const FILAMENT = "Generic PLA @Creality";

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const configValue = (gcode: string, key: string) => gcode.match(new RegExp(`^; ${key} = (.*)$`, "m"))?.[1];

function xml(value: string) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function colourEntry(slot: number, colour: string) {
  return {
    material: {
      filament_type: "PLA",
      filament_vendor: "Generic",
      filament_id: "",
      setting_id: "",
      name: "",
    },
    slot,
    keys: [],
    full: false,
    full_keys: [],
    publish_type: false,
    type: "",
    publish_color: true,
    color: colour,
  };
}

function petgEntry() {
  return {
    material: {
      filament_type: "PETG",
      filament_vendor: "Generic",
      filament_id: "",
      setting_id: "",
      name: "Generic PETG @Creality",
    },
    slot: 0,
    keys: [],
    full: true,
    full_keys: [],
    publish_type: false,
    type: "",
    publish_color: true,
    color: "#123456",
  };
}

function publishedFixture(name: string, payload: string, keys: string[], materials: unknown[]) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(BASE));
  const model = strFromU8(entries["3D/3dmodel.model"]).replace(
    /<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"\/>/g,
    (_, x, y, z) => `<vertex x="${Number(x) + 110}" y="${Number(y) + 110}" z="${Number(z) + 5}"/>`,
  );
  const openEnd = model.indexOf(">") + 1;
  const resources = model.indexOf("<resources");
  const metadata: Record<string, string> = {
    orca_published: "1",
    orca_published_keys: JSON.stringify(keys),
    orca_published_material_keys: JSON.stringify(materials),
    orca_published_config: payload,
    orca_published_extruder_layout: JSON.stringify({
      extruder_ids: [1],
      variants: ["Direct Drive Standard"],
      print_extruder_ids: [1],
      print_variants: ["Direct Drive Standard"],
    }),
  };
  const tags = Object.entries(metadata)
    .map(([key, value]) => `<metadata name="${key}">${xml(value)}</metadata>`)
    .join("");
  entries["3D/3dmodel.model"] = strToU8(`${model.slice(0, openEnd)}${tags}${model.slice(resources)}`);
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function ensureReceiver(page: Page) {
  await installPrinters(page, "Creality Ender-3");
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
  await expect(combo(page, "Filament 1 preset")).toHaveText(FILAMENT);
}

async function openAsProjectIfAsked(page: Page) {
  const dialog = page.getByRole("dialog", { name: "Drop project file" });
  try {
    await dialog.waitFor({ state: "visible", timeout: 2000 });
    await dialog.getByRole("radio", { name: "Open as project", exact: true }).check();
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
  } catch {}
}

async function openFile(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles(path);
  await openAsProjectIfAsked(page);
  await discardProjectPresetsIfAsked(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function discardProjectPresetsIfAsked(page: Page) {
  const button = page
    .getByRole("dialog", { name: "Load project" })
    .getByRole("button", { name: "Discard", exact: true });
  try {
    await button.waitFor({ state: "visible", timeout: 5000 });
    await button.click();
  } catch {}
}

async function sliceAndExport(page: Page, path: string) {
  await page.getByRole("button", { name: "Slice plate" }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

test("a published project keeps the receiver presets, shows the overlay as edits and reports skipped keys", async ({
  page,
}) => {
  const fixture = publishedFixture(
    "overlay-edits.3mf",
    "layer_height = 0.16\nwall_loops = 4\n",
    ["layer_height", "wall_loops", "missing_key"],
    [petgEntry()],
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await ensureReceiver(page);
  const modes = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  await modes.press("End");
  await openFile(page, fixture);

  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");
  await expect(combo(page, "Printer preset")).toHaveText("Creality Ender-3");
  await expect(combo(page, "Process preset")).toHaveText(`* ${PROCESS}`);
  await expect(combo(page, "Filament 1 preset")).toContainText("PETG");
  await expect(combo(page, "Filament 1 preset")).not.toHaveText(FILAMENT);
  await expect(page.getByTestId("filament-swatch-1")).toHaveAttribute("style", /rgb\(18, 52, 86\)/);
  await expect(combo(page, "Filament 2 preset")).toHaveCount(0);
  await combo(page, "Filament 1 preset").click();
  const projectGroup = page
    .getByRole("listbox", { name: "Filament 1 preset", exact: true })
    .getByRole("group", { name: "Project presets", exact: true });
  await expect(projectGroup.getByRole("option", { name: /PETG/ })).toBeVisible();
  await page.getByTestId("status").click();
  await expect(page.getByTestId("process-edited")).toContainText("2 modified options");
  const settings = page.getByTestId("process-settings");
  await settings.getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(settings.getByRole("textbox", { name: "layer_height", exact: true })).toHaveValue("0.16");
  await expect(page.locator(".option-row.edited").filter({ hasText: "Layer height" })).toBeVisible();
  await settings.getByRole("button", { name: "Revert layer_height", exact: true }).click();
  const rules = page.getByTestId("config-rules-dialog");
  await expect(rules).toBeVisible();
  await rules.getByRole("button", { name: "Ignore", exact: true }).click();
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
  await page.getByTestId("process-edited").getByRole("button", { name: "Reset all", exact: true }).click();
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
  await expect(page.getByTestId("load-warning")).toContainText("Some published settings could not be applied:");
  await expect(page.getByTestId("load-warning")).toContainText("-missing_key");
});

test("a published project saves as a new project, reopens and slices with the overlay values", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-slice.3mf",
    "layer_height = 0.16\nwall_loops = 4\n",
    ["layer_height", "wall_loops"],
    [],
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await ensureReceiver(page);
  await openFile(page, fixture);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");
  const gcode = await sliceAndExport(page, `${artifacts}published.gcode`);
  expect(configValue(gcode, "layer_height")).toBe("0.16");
  expect(configValue(gcode, "wall_loops")).toBe("4");

  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await expect(saveAs).toBeVisible();
  await expect(saveAs.getByRole("textbox", { name: "Project name" })).toHaveValue("Untitled");
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Published Copy");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Published Copy.3mf");
  const saved = `${artifacts}Published Copy.3mf`;
  await download.saveAs(saved);
  await expect(page.locator(".titlebar-title")).toHaveText("Published Copy - Ares");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Recent files", exact: true }).hover();
  const recent = page.getByRole("menu", { name: "Recent files", exact: true });
  await expect(recent.getByRole("menuitem", { name: "Published Copy.3mf", exact: true })).toBeVisible();
  await expect(recent.getByRole("menuitem", { name: "overlay-slice.3mf", exact: true })).toBeVisible();
  await page.getByTestId("status").click();

  await openFile(page, saved);
  await expect(page.locator(".titlebar-title")).toHaveText("Published Copy.3mf - Ares");
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  const settings = page.getByTestId("process-settings");
  await settings.getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(settings.getByRole("textbox", { name: "layer_height", exact: true })).toHaveValue("0.16");
  const reopened = await sliceAndExport(page, `${artifacts}reopened.gcode`);
  expect(configValue(reopened, "layer_height")).toBe("0.16");
  expect(configValue(reopened, "wall_loops")).toBe("4");
});

test("opening a published project over an unsaved project asks before replacing it", async ({ page }) => {
  const fixture = publishedFixture("overlay-unsaved.3mf", "layer_height = 0.16\n", ["layer_height"], []);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await ensureReceiver(page);
  await openFile(page, ORDINARY);
  const modes = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  await modes.press("End");
  const layerHeight = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.1");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.1");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await openAsProjectIfAsked(page);
  const unsaved = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(unsaved).toBeVisible();
  await unsaved.getByRole("button", { name: "No", exact: true }).click();
  await discardProjectPresetsIfAsked(page);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares", { timeout: 60_000 });
  await expect(combo(page, "Process preset")).toContainText("* ");
});

test("an ordinary project opened afterwards has no published state left over", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-cleanup.3mf",
    "layer_height = 0.16\n",
    ["layer_height", "missing_key"],
    [colourEntry(0, "#123456")],
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await ensureReceiver(page);
  await openFile(page, fixture);
  await expect(page.getByTestId("load-warning")).toContainText("Some published settings could not be applied:");
  await page.getByTestId("import-input").setInputFiles(ORDINARY);
  await openAsProjectIfAsked(page);
  await discardProjectPresetsIfAsked(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("load-warning")).toHaveCount(0);
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  await expect(combo(page, "Process preset")).not.toContainText("* ");
});
