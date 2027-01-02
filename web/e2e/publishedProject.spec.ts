import { basename } from "node:path";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { chooseProjectDrop, discardProject, projectDropDialog } from "./projectDrop";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/published-project/", import.meta.url));
const BASE = `${repositoryRoot}tests/parity/published-load/published-cube.3mf`;
const ORDINARY = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const P2_NO_LIST = `${repositoryRoot}tests/parity/opened-preset-selection/p2-no-list.3mf`;
const OTHER_GEOMETRY = `${repositoryRoot}tests/parity/three-mf-geometry-import/other-absent.3mf`;
const CUBE_STL = `${repositoryRoot}tests/parity/cube10.stl`;
const PROCESS = "0.20mm Standard @Creality Ender3 0.2";
const FILAMENT = "Generic PLA @Creality";

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const configValue = (gcode: string, key: string) => gcode.match(new RegExp(`^; ${key} = (.*)$`, "m"))?.[1];
const saveItem = (page: Page) => page.getByRole("menuitem", { name: "Save Project", exact: true });
const loadProjectDialog = (page: Page) => page.getByRole("dialog", { name: "Load project" });

function xml(value: string) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function colourEntry(slot: number, colour: string) {
  return {
    material: { filament_type: "PLA", filament_vendor: "Generic", filament_id: "", setting_id: "", name: "" },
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
  const modes = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  await modes.press("End");
}

async function openPublished(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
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

test("a published project shows overlay edits without stars, is dirty and resets row and page", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-edits.3mf",
    "layer_height = 0.16\nwall_loops = 4\n",
    ["layer_height", "wall_loops", "missing_key"],
    [petgEntry()],
  );
  await page.goto("/");
  await ensureReceiver(page);
  await openPublished(page, fixture);

  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares");
  await expect(combo(page, "Printer preset")).toHaveText("Creality Ender-3");
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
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
  await expect(page.getByTestId("load-warning")).toContainText("Some published settings could not be applied:");
  await expect(page.getByTestId("load-warning")).toContainText("-missing_key");

  await page.getByRole("button", { name: "File", exact: true }).click();
  await expect(saveItem(page)).toBeEnabled();
  await saveItem(page).hover();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  const unsaved = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(unsaved).toBeVisible();
  await unsaved.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(unsaved).toHaveCount(0);
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares");

  await settings.getByRole("button", { name: "Revert layer_height", exact: true }).click();
  const rules = page.getByTestId("config-rules-dialog");
  await expect(rules).toBeVisible();
  await rules.getByRole("button", { name: "Ignore", exact: true }).click();
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
  await page.getByTestId("process-edited").getByRole("button", { name: "Reset all", exact: true }).click();
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");

  await settings.getByRole("textbox", { name: "initial_layer_print_height", exact: true }).fill("0.15");
  await settings.getByRole("textbox", { name: "initial_layer_print_height", exact: true }).press("Enter");
  await expect(combo(page, "Process preset")).toHaveText(`* ${PROCESS}`);
  await expect(settings.getByRole("button", { name: "Revert initial_layer_print_height", exact: true })).toBeVisible();
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares");
});

test("a published overlay equal to the receiver values opens clean and Save is greyed", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-equal.3mf",
    "layer_height = 0.20\nwall_loops = 2\n",
    ["layer_height", "wall_loops"],
    [],
  );
  await page.goto("/");
  await ensureReceiver(page);
  await openPublished(page, fixture);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");
  await expect(combo(page, "Process preset")).toHaveText(PROCESS);
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await expect(saveItem(page)).toHaveAttribute("aria-disabled", "true");
  await expect(saveItem(page)).toHaveAccessibleDescription("No unsaved changes.");
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
  await expect(page.getByRole("alertdialog", { name: "Ares - Save" })).toHaveCount(0);
  await expect(page.getByRole("dialog", { name: "Creating a new project" })).toHaveCount(0);
});

test("a published project saves as a new project, reopens and slices with the overlay values", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-slice.3mf",
    "layer_height = 0.16\nwall_loops = 4\n",
    ["layer_height", "wall_loops"],
    [],
  );
  await page.goto("/");
  await ensureReceiver(page);
  await openPublished(page, fixture);
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares");
  const gcode = await sliceAndExport(page, `${artifacts}published.gcode`);
  expect(configValue(gcode, "layer_height")).toBe("0.16");
  expect(configValue(gcode, "wall_loops")).toBe("4");

  await page.getByRole("button", { name: "File", exact: true }).click();
  await saveItem(page).click();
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

  await page.getByTestId("import-input").setInputFiles(saved);
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Open as project");
  await expect(loadProjectDialog(page)).toBeVisible();
  await loadProjectDialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("Published Copy.3mf - Ares");
  await expect(combo(page, "Process preset")).toHaveText(`* ${PROCESS}`);
  await expect(page.getByTestId("process-edited")).toContainText("2 modified options");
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
  await ensureReceiver(page);
  await page.getByTestId("import-input").setInputFiles(ORDINARY);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const layerHeight = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.1");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.1");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Open as project");
  const unsaved = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(unsaved).toBeVisible();
  await discardProject(page);
  await expect(loadProjectDialog(page)).toBeVisible();
  await loadProjectDialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares", { timeout: 60_000 });
  await expect(combo(page, "Process preset")).toContainText("0.20mm");
  await expect(combo(page, "Process preset")).toHaveText(/^\* 0\.20mm/);
});

test("an ordinary project opened afterwards has no published state left over", async ({ page }) => {
  const fixture = publishedFixture(
    "overlay-cleanup.3mf",
    "layer_height = 0.16\n",
    ["layer_height", "missing_key"],
    [colourEntry(0, "#123456")],
  );
  await page.goto("/");
  await ensureReceiver(page);
  await openPublished(page, fixture);
  await expect(page.getByTestId("load-warning")).toContainText("Some published settings could not be applied:");
  await page.getByTestId("import-input").setInputFiles(ORDINARY);
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Open as project");
  await expect(page.getByRole("alertdialog", { name: "Ares - Save" })).toBeVisible();
  await discardProject(page);
  await expect(loadProjectDialog(page)).toBeVisible();
  await loadProjectDialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(`${basename(ORDINARY)} - Ares`);
  await expect(page.getByTestId("load-warning")).toHaveCount(0);
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
  await expect(combo(page, "Process preset")).not.toContainText("*");
});

test("a published project keeps the external presets of an opened ordinary project and slices with its untouched edit", async ({
  page,
}) => {
  const fixture = publishedFixture("overlay-external-receiver.3mf", "layer_height = 0.16\n", ["layer_height"], []);
  await page.goto("/");
  await ensureReceiver(page);
  await page.getByTestId("import-input").setInputFiles(ORDINARY);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const settings = page.getByTestId("process-settings");
  await settings.getByRole("tab", { name: "Quality", exact: true }).click();
  const layerHeight = settings.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.1");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.1");
  await settings.getByRole("tab", { name: "Strength", exact: true }).click();
  const wallLoops = settings.getByRole("spinbutton", { name: "wall_loops", exact: true });
  await wallLoops.fill("5");
  await wallLoops.press("Enter");
  await expect(wallLoops).toHaveValue("5");
  await expect(page.locator(".titlebar-title")).toContainText("*");

  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Open as project");
  await expect(page.getByRole("alertdialog", { name: "Ares - Save" })).toBeVisible();
  await discardProject(page);
  await expect(loadProjectDialog(page)).toBeVisible();
  await loadProjectDialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares", { timeout: 60_000 });
  await expect(combo(page, "Process preset")).toContainText("0.20mm");
  await expect(combo(page, "Process preset")).toHaveText(/^\* 0\.20mm/);

  for (const name of ["Printer preset", "Process preset", "Filament 1 preset"]) {
    await combo(page, name).click();
    const list = page.getByRole("listbox", { name, exact: true });
    await expect(list.getByRole("option").first()).toBeVisible();
    await page.keyboard.press("Escape");
  }
  const gcode = await sliceAndExport(page, `${artifacts}external-receiver.gcode`);
  expect(configValue(gcode, "layer_height")).toBe("0.16");
  expect(configValue(gcode, "wall_loops")).toBe("5");
});

test("a geometry-only import leaves the opened ordinary project's preset lists unchanged", async ({ page }) => {
  await installPrinters(page, "Creality Ender-3");
  await page.getByTestId("import-input").setInputFiles(ORDINARY);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(OTHER_GEOMETRY);
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Import geometry only");
  await expect(page.getByTestId("object-count")).toHaveText("2", { timeout: 60_000 });
  await combo(page, "Printer preset").click();
  const list = page.getByRole("listbox", { name: "Printer preset", exact: true });
  await expect(
    list.getByRole("option", { name: `Creality Ender-3 0.4 nozzle(${basename(ORDINARY)})`, exact: true }),
  ).toHaveCount(0);
});

test("a superseded published import leaves none of its presets in the lists", async ({ page }) => {
  await page.addInitScript(installReplyHold, "parsePresetBundle");
  await installPrinters(page, "Creality Ender-3");
  const fixture = publishedFixture(
    "stale-published.3mf",
    "layer_height = 0.16\nwall_loops = 4\n",
    ["layer_height", "wall_loops"],
    [petgEntry()],
  );
  await holdReplies(page);
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBeGreaterThan(0);
  await page.getByTestId("import-input").setInputFiles(CUBE_STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await releaseReplies(page);
  await page.waitForTimeout(500);
  await combo(page, "Filament 1 preset").click();
  const list = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(list.getByRole("group", { name: "Project presets", exact: true })).toHaveCount(0);
  await expect(list.getByRole("option", { name: "Generic PETG", exact: true })).toHaveCount(0);
});

test("an ordinary project with a system filament and its own offers both in slots 1 and 2", async ({ page }) => {
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(P2_NO_LIST);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  for (const name of ["Filament 1 preset", "Filament 2 preset"]) {
    await combo(page, name).click();
    const list = page.getByRole("listbox", { name, exact: true });
    await expect(list.getByRole("option", { name: "P2 PLA", exact: true })).toBeVisible();
    await expect(list.getByRole("option", { name: "Bambu PLA Basic @BBL X1C", exact: true })).toBeVisible();
    await page.keyboard.press("Escape");
  }
});
