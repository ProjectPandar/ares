// Dynamic filament selector lists (DynamicFilamentList, Plater.cpp:1319-1419, 2777-2785):
// read-only Default + slot entries with number swatch and filament type; physical-only support/wipe
// selectors; the three visibility/editable rules; value reset on deletion; slice parity and reopen.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";
import { PROJECT_CONFIG, nativeSelection, presetSelectProbe, withSidebarValues } from "./presetSelectOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifactRoot = `${repositoryRoot}target/web-e2e/filament-selector-lists/`;
const fixture = (path: string) => `${repositoryRoot}tests/parity/${path}`;
const status = (page: Page) => page.getByTestId("status");
const process = (page: Page) => page.getByTestId("process-settings");
async function openProject(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function installBambuPrinters(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}
const field = (page: Page, key: string) => page.locator(`[data-option="${key}"]`);

async function supportTab(page: Page) {
  await process(page).getByRole("tab", { name: "Support", exact: true }).click();
}

async function featureTab(page: Page) {
  await process(page).getByRole("tab", { name: "Multimaterial", exact: true }).click();
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function menu(page: Page, key: string) {
  const trigger = field(page, key);
  await expect(trigger).toBeVisible();
  await trigger.click();
  const list = page.getByRole("menu", { name: key, exact: true });
  await expect(list).toBeVisible();
  return { trigger, list };
}

async function choose(page: Page, key: string, name: string) {
  const { trigger, list } = await menu(page, key);
  await list.getByRole("menuitemradio", { name, exact: true }).click();
  await expect(list).toHaveCount(0);
  await expect(trigger).toBeFocused();
}

async function saveProject(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]!)) as Record<string, string | string[]>;
}

async function sliceDownload(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

function patchedProject(
  source: string,
  out: string,
  edit: Record<string, unknown>,
  extra: Record<string, string> = {},
) {
  const entries = unzipSync(readFileSync(source));
  const settings = JSON.parse(strFromU8(entries[PROJECT_CONFIG]!));
  Object.assign(settings, edit);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(settings));
  for (const [name, body] of Object.entries(extra)) entries[name] = strToU8(body);
  writeFileSync(out, zipSync(entries));
  return out;
}

function configLine(gcode: string, key: string) {
  return gcode.split("\n").find((line) => line.startsWith(`; ${key} = `));
}

async function expectNative(
  page: Page,
  info: TestInfo,
  name: string,
  source: string,
  processEdit: Record<string, string>,
) {
  const browser = normalize(await sliceDownload(page, info.outputPath(`${name}-browser.gcode`)), "Ares");
  writeFileSync(info.outputPath(`${name}-browser.normalized.gcode`), browser);
  const settings = JSON.parse(strFromU8(unzipSync(readFileSync(source))[PROJECT_CONFIG]!));
  const reference = patchedProject(source, info.outputPath(`${name}-reference.3mf`), {
    ...withSidebarValues(settings),
    ...processEdit,
  });
  const body = (gcode: string) => gcode.slice(gcode.indexOf("; CONFIG_BLOCK_END"));
  for (const leg of ["official", "seeded"] as const) {
    const native = orcaPlate(reference, 1, leg);
    if (native === null) continue;
    writeFileSync(info.outputPath(`${name}-${leg}.normalized.gcode`), native);
    for (const key of Object.keys(processEdit)) {
      expect(configLine(browser, key), `${name} ${key} equals ${leg} OrcaSlicer`).toBe(configLine(native, key));
    }
    expect(body(browser) === body(native), `${name} motion equals ${leg} OrcaSlicer`).toBe(true);
  }
}

test("choosing filament 2 for support base and interface slices like OrcaSlicer and reopens", async ({
  page,
}, info) => {
  test.setTimeout(600_000);
  mkdirSync(artifactRoot, { recursive: true });
  const source = fixture("support-continuity/raft28-type1-smooth-tower.3mf");
  await openProject(page, source);
  await supportTab(page);

  // Both lists are editable (support and raft on, interface layers 2/2) and list only the two
  // physical filaments. Interface=0, base=0 hides the interface-only checkbox.
  await expect(field(page, "support_interface_not_for_body")).toHaveCount(0);
  const { trigger, list } = await menu(page, "support_interface_filament");
  await expect(list.getByRole("menuitemradio")).toHaveCount(3);
  await expect(list.getByRole("menuitemradio", { name: "Default", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await expect(list.getByRole("menuitemradio", { name: "Filament 2: PLA", exact: true })).toBeVisible();
  await page.screenshot({ path: `${artifactRoot}open-list.png` });
  await list.getByRole("menuitemradio", { name: "Filament 1: PLA", exact: true }).click();
  await expect(trigger).toHaveAttribute("data-filament-value", "1");
  await choose(page, "support_interface_filament", "Filament 2: PLA");
  await expect(trigger).toHaveAttribute("data-filament-value", "2");
  await expect(field(page, "support_interface_not_for_body")).toBeVisible();

  // Base=2 hides support_interface_not_for_body; setting base back to Default shows it again.
  await choose(page, "support_filament", "Filament 2: PLA");
  await expect(field(page, "support_interface_not_for_body")).toHaveCount(0);
  await choose(page, "support_filament", "Default");
  await expect(field(page, "support_interface_not_for_body")).toBeVisible();
  await choose(page, "support_filament", "Filament 2: PLA");

  // Saved project contains the chosen numbers and reopens with the same selection.
  const saved = await saveProject(page, info.outputPath("support-selected.3mf"));
  expect(saved.support_filament).toBe("2");
  expect(saved.support_interface_filament).toBe("2");
  await expectNative(page, info, "support-selected", source, {
    support_filament: "2",
    support_interface_filament: "2",
  });

  await page.goto("/");
  await openProject(page, info.outputPath("support-selected.3mf"));
  await supportTab(page);
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "2");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "2");
  await expect(field(page, "support_interface_not_for_body")).toHaveCount(0);
});

test("mixed filaments are offered for feature walls but not support or wipe-tower lists", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page, fixture("mixed-filament-runtime/fixed-split.3mf"));
  await expertMode(page);
  await supportTab(page);

  // Support is off, raft 0, skirt 0: both support selector controls are disabled.
  await expect(field(page, "support_filament")).toBeDisabled();
  await expect(field(page, "support_interface_filament")).toBeDisabled();
  await expect(field(page, "support_interface_not_for_body")).toHaveCount(0);
  await field(page, "enable_support").check();
  await expect(field(page, "support_filament")).toBeEnabled();
  await expect(field(page, "support_interface_filament")).toBeEnabled();

  const support = await menu(page, "support_filament");
  await expect(support.list.getByRole("menuitemradio")).toHaveCount(3);
  await expect(support.list.getByRole("menuitemradio", { name: "Filament 1: PLA", exact: true })).toBeVisible();
  await expect(support.list.getByRole("menuitemradio", { name: "Filament 2: PLA", exact: true })).toBeVisible();
  await expect(support.list.getByRole("menuitemradio", { name: /Filament 3/ })).toHaveCount(0);
  await expect(support.list.getByRole("menuitemradio", { name: /Mixed/i })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(support.list).toHaveCount(0);
  await expect(support.trigger).toBeFocused();

  await featureTab(page);
  const wall = await menu(page, "outer_wall_filament_id");
  await expect(wall.list.getByRole("menuitemradio")).toHaveCount(4);
  const mixed = wall.list.getByRole("menuitemradio", { name: "Filament 3: PLA", exact: true });
  await expect(mixed).toBeVisible();
  await expect(mixed.locator(".filament-swatch")).toHaveText("3");
  await expect(mixed.locator(".filament-swatch")).toHaveCSS("background-color", "rgb(150, 165, 59)");
  await mixed.click();
  await expect(wall.trigger).toHaveAttribute("data-filament-value", "3");
  const wipe = await menu(page, "wipe_tower_filament");
  await expect(wipe.list.getByRole("menuitemradio")).toHaveCount(3);
  await expect(wipe.list.getByRole("menuitemradio", { name: /Filament 3/ })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // The popup fits a 320 px phone viewport and stays scrollable inside it.
  await page.setViewportSize({ width: 320, height: 640 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await supportTab(page);
  const narrow = await menu(page, "support_filament");
  const bounds = (await narrow.list.boundingBox())!;
  expect(bounds.x).toBeGreaterThanOrEqual(0);
  expect(bounds.x + bounds.width).toBeLessThanOrEqual(321);
  expect(bounds.y).toBeGreaterThanOrEqual(0);
  expect(bounds.y + bounds.height).toBeLessThanOrEqual(641);
  await expect(narrow.list.getByRole("menuitemradio", { name: "Filament 2: PLA", exact: true })).toBeVisible();
  mkdirSync(artifactRoot, { recursive: true });
  await page.screenshot({ path: `${artifactRoot}open-list-320.png` });
});

test("deleting filament 2 resets support and feature selectors as upstream and saves the reset", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const source = fixture("type1-compacted-exit/x1c-two-slots.3mf");
  await openProject(page, source);
  await expertMode(page);
  await supportTab(page);
  await field(page, "enable_support").check();
  await choose(page, "support_filament", "Filament 2: PLA");
  await choose(page, "support_interface_filament", "Filament 2: PLA");
  await featureTab(page);
  await choose(page, "outer_wall_filament_id", "Filament 2: PLA");
  await expect(field(page, "outer_wall_filament_id")).toHaveAttribute("data-filament-value", "2");

  await page.getByRole("button", { name: "Remove last filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-2")).toHaveCount(0);
  await supportTab(page);
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "0");
  await featureTab(page);
  await expect(field(page, "outer_wall_filament_id")).toHaveAttribute("data-filament-value", "0");

  const saved = await saveProject(page, info.outputPath("deleted.3mf"));
  expect(saved.support_filament).toBe("0");
  expect(saved.support_interface_filament).toBe("0");
  expect(saved.outer_wall_filament_id).toBe("0");
  await page.goto("/");
  await openProject(page, info.outputPath("deleted.3mf"));
  await supportTab(page);
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "0");
});

test("support material entries show the core displayed filament type", async ({ page }, info) => {
  test.setTimeout(240_000);
  const project = patchedProject(
    fixture("support-continuity/raft28-type1-smooth-tower.3mf"),
    info.outputPath("support-display.3mf"),
    { filament_is_support: ["0", "1"], filament_ids: ["GFA00", "GFS00"] },
  );
  await openProject(page, project);
  await supportTab(page);
  const { list } = await menu(page, "support_interface_filament");
  const support = list.getByRole("menuitemradio", { name: "Filament 2: Sup.PLA", exact: true });
  await expect(support).toBeVisible({ timeout: 10_000 });
  await expect(support).toContainText("Sup.PLA");
});

test("choosing a process preset and deleting a filament leaves Default and nothing modified", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const project = patchedProject(
    fixture("support-continuity/raft28-type1-smooth-tower.3mf"),
    info.outputPath("preset-delete.3mf"),
    { support_filament: "2", support_interface_filament: "2", enable_support: "1" },
  );
  await installBambuPrinters(page);
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await supportTab(page);
  // The preset values are Default, not the project's 2.
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "0");

  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Process preset", exact: true }).click();
  await page.getByRole("option", { name: "0.16mm Optimal @BBL X1C", exact: true }).click();
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText(
    "0.16mm Optimal @BBL X1C",
  );
  await supportTab(page);
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "0");

  await page.getByRole("button", { name: "Filament 1 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-2")).toHaveCount(0);
  await supportTab(page);
  await expect(field(page, "support_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(field(page, "support_interface_filament")).toHaveAttribute("data-filament-value", "0");
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
});

test("slicing and saving clamp support selectors and reset feature selectors for one filament", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const project = patchedProject(
    fixture("auto-brim-rotated-instance/unrotated-auto.3mf"),
    info.outputPath("clamp-one.3mf"),
    {
      enable_support: "1",
      support_filament: "2",
      support_interface_filament: "2",
      wipe_tower_filament: "2",
      outer_wall_filament_id: "2",
      inner_wall_filament_id: "2",
      sparse_infill_filament_id: "2",
      internal_solid_filament_id: "2",
      top_surface_filament_id: "2",
      bottom_surface_filament_id: "2",
    },
  );
  await openProject(page, project);
  const gcode = await sliceDownload(page, info.outputPath("clamp-one.gcode"));
  for (const key of ["support_filament", "support_interface_filament", "wipe_tower_filament"]) {
    expect(configLine(gcode, key), key).toBe(`; ${key} = 1`);
  }
  for (const key of [
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
  ]) {
    expect(configLine(gcode, key), key).toBe(`; ${key} = 0`);
  }
  const saved = await saveProject(page, info.outputPath("clamp-saved.3mf"));
  for (const key of ["support_filament", "support_interface_filament", "wipe_tower_filament"]) {
    expect(String(saved[key]), key).toBe("1");
  }
  for (const key of [
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
  ]) {
    expect(String(saved[key]), key).toBe("0");
  }
});

async function expectSelections(
  page: Page,
  native: {
    printer: { selected: { name: string } };
    process: { selected: { name: string } };
    filament_presets: string[];
  },
) {
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText(
    native.printer.selected.name,
  );
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(
    native.process.selected.name,
  );
  for (const [index, name] of native.filament_presets.entries()) {
    await expect(page.getByRole("button", { name: `Filament ${index + 1} preset`, exact: true })).toHaveText(name);
  }
  await expect(page.getByRole("button", { name: `Filament ${native.filament_presets.length + 1} preset` })).toHaveCount(
    0,
  );
}

test("opened projects list compatible, incompatible and excluded filaments like OrcaSlicer", async ({ page }, info) => {
  const probe = presetSelectProbe();
  test.skip(probe === null, "OrcaSlicer preset selection probe unavailable");
  test.setTimeout(600_000);
  const source = fixture("opened-preset-selection/p2-no-list.3mf");
  const native = (name: string, file: string) =>
    nativeSelection(probe!, `/home/indexyz/ares-evidence/w1/todo754-native/${name}/`, file, ["BBL"]);
  const openWithBambu = async (path: string) => {
    await installBambuPrinters(page);
    await page.getByTestId("import-input").setInputFiles(path);
    await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  };

  // Own printer whose parent is a Bambu printer: its parent's system filaments stay offered.
  // tests/parity/opened-preset-selection/own-printer-my-x1c.3mf is the original 2.5.5 window's own save
  // (w1-754-own14): printer_settings_id "My X1C", filament_settings_id "P2 PLA", print_settings_id
  // "0.20mm Standard @BBL X1C", Metadata/machine_settings_1.config and filament_settings_1.config.
  const own = fixture("opened-preset-selection/own-printer-my-x1c.3mf");
  await openWithBambu(own);
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText("My X1C");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(
    "0.20mm Standard @BBL X1C",
  );
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText("P2 PLA");
  await expect(page.getByRole("button", { name: "Filament 2 preset", exact: true })).toHaveText(
    "Bambu PLA Basic @BBL X1C",
  );
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const ownList = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(
    ownList.getByRole("group", { name: "Project presets" }).getByRole("option", { selected: true }),
  ).toHaveText("P2 PLA");
  await expect(ownList.getByRole("option", { name: "Bambu PLA Basic @BBL X1C", exact: true }).first()).toBeVisible();
  await page.keyboard.press("Escape");

  // A project filament incompatible with the opened printer follows the native selection.
  const incompatible = patchedProject(source, info.outputPath("incompatible.3mf"), {
    filament_settings_id: ["Bambu PETG Basic @BBL A1", "Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"],
  });
  const incompatibleNative = native("incompatible", incompatible);
  await openWithBambu(incompatible);
  await expectSelections(page, incompatibleNative);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const incompatibleList = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(incompatibleList.getByRole("option", { name: "Bambu PETG Basic @BBL A1", exact: true })).toBeVisible();
  await expect(
    incompatibleList.getByRole("option", { name: "Bambu PLA Basic @BBL X1C", exact: true }).first(),
  ).toBeVisible();
  const incompatibleOther = await incompatibleList
    .getByRole("option")
    .evaluateAll((options) =>
      options.map((option) => option.textContent ?? "").filter((name) => name.endsWith("@BBL A1")),
    );
  expect(incompatibleOther).toEqual(["Bambu PETG Basic @BBL A1"]);
  await page.keyboard.press("Escape");

  // A library filament excluded for this printer is not offered; the vendor's preset and an unclaimed library filament are.
  const excluded = patchedProject(source, info.outputPath("excluded.3mf"), {
    filament_settings_id: ["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"],
  });
  const excludedNative = native("excluded", excluded);
  await openWithBambu(excluded);
  await expectSelections(page, excludedNative);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const excludedList = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  const excludedText = await excludedList.innerText();
  expect(excludedText).not.toContain("COEX ABS @System");
  await page.keyboard.press("Escape");
});
