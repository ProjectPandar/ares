// Preset inside project: Save As from a project-owned filament, Save Project writes the project preset into
// the 3MF, and reopening the file in a fresh page offers/selects it and slices the same G-code as Native.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { expectNative } from "./presetDraftNative";
import { openProject, saveProject, slicePlate } from "./mixedFilamentProject";
import { openProject as openWithoutPrinters } from "./saveProjectSupport";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/project-preset-save/`;
const CONFIG = "Metadata/project_settings.config";

async function choosePrinter(page: Page) {
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printer).toContainText("Bambu Lab X1 Carbon");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function openFilamentSettings(page: Page, slot: number) {
  const direct = page.getByRole("button", {
    name: `Edit filament ${slot} settings`,
    exact: true,
  });
  if ((await direct.count()) > 0) {
    await direct.click();
    return;
  }
  await page.getByRole("button", { name: `Filament ${slot} actions`, exact: true }).click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
}

async function editDensity(page: Page, value: string) {
  await openFilamentSettings(page, 1);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill(value);
  await density.blur();
  return dialog;
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({
    position: { x: (box.width * 5) / 6, y: box.height / 2 },
  });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

/** Keeps the page's questions for a preset's data back while `presetInfoHold.on` is set. */
function holdPresetInfo() {
  const hold = { on: false, held: [] as (() => void)[] };
  Object.defineProperty(globalThis, "presetInfoHold", { value: hold });
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (
    this: Worker,
    message: { kind: string },
    transfer?: Transferable[] | StructuredSerializeOptions,
  ) {
    const send = () => post.call(this, message, transfer as StructuredSerializeOptions);
    if (hold.on && message.kind === "catalogPresetInfo") hold.held.push(send);
    else send();
  };
}

test("Save As takes a name and a place only once the preset's own are known", async ({ page }) => {
  test.setTimeout(300_000);
  type Hold = { presetInfoHold: { on: boolean; held: (() => void)[] } };
  await page.addInitScript(holdPresetInfo);
  await openProject(page, `${root}tests/parity/bbl-eager-enforce/all-surfaces.3mf`);
  await choosePrinter(page);
  await expertMode(page);
  const dialog = await editDensity(page, "1.39");
  await page.evaluate(() => {
    (globalThis as unknown as Hold).presetInfoHold.on = true;
  });
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  const name = save.getByRole("textbox");
  const inside = save.getByRole("radio", { name: "Preset Inside Project", exact: true });
  await expect(name).not.toBeEditable();
  await expect(inside).toBeDisabled();
  await page.evaluate(() => {
    const { presetInfoHold } = globalThis as unknown as Hold;
    presetInfoHold.on = false;
    for (const send of presetInfoHold.held) send();
  });
  await expect(name).toHaveValue(/ - Copy$/);
  await name.fill("Project Filament");
  await inside.check();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("button.close").first().click();
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toContainText("Project Filament");
});

test("a filament preset saved inside the project survives Save Project and reopen", async ({ page }) => {
  test.setTimeout(900_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}one/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(`${root}tests/parity/bbl-eager-enforce/all-surfaces.3mf`));
  const config = JSON.parse(strFromU8(entries[CONFIG])) as Record<string, unknown>;
  config.filament_settings_id = ["Bambu PLA Basic @BBL X1C"];
  entries[CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(input, zipSync(entries));
  await openProject(page, input);
  await choosePrinter(page);
  await expertMode(page);
  const dialog = await editDensity(page, "1.39");
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Project Filament");
  await save.getByText("Preset Inside Project").click();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("button.close").first().click();

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const savedEntries = unzipSync(readFileSync(saved));
  const members = Object.keys(savedEntries).filter((name) => /^metadata\/filament_settings_\d+\.config$/i.test(name));
  expect(members.length).toBeGreaterThan(0);
  const presets = members.map(
    (name) =>
      JSON.parse(strFromU8(savedEntries[name])) as {
        name?: string;
        from?: string;
      },
  );
  expect(presets.some((preset) => preset.name === "Project Filament" && preset.from === "project")).toBe(true);

  await page.goto("/");
  await openProject(page, saved);
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toContainText("Project Filament");
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(gcode.match(/^; filament_density = (.+)$/m)?.[1]?.trim()).toBe("1.39");
  await expectNative(capture, saved, work);
});

test("a project-stored filament preset can be deleted, saved and stays gone on reopen", async ({ page }) => {
  test.setTimeout(900_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}delete/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(`${root}tests/parity/bbl-eager-enforce/all-surfaces.3mf`));
  const config = JSON.parse(strFromU8(entries[CONFIG])) as Record<string, unknown>;
  config.filament_settings_id = ["Bambu PLA Basic @BBL X1C"];
  entries[CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(input, zipSync(entries));
  await openProject(page, input);
  await choosePrinter(page);
  await expertMode(page);
  const dialog = await editDensity(page, "1.39");
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Project Delete Filament");
  await save.getByText("Preset Inside Project").click();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("button.close").first().click();
  await openFilamentSettings(page, 1);
  const deleting = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(deleting.getByRole("button", { name: "Delete", exact: true })).toBeVisible();
  await deleting.getByRole("button", { name: "Delete", exact: true }).click();
  const confirmDelete = page.getByRole("dialog", {
    name: "Delete Preset",
    exact: true,
  });
  await expect(confirmDelete).toBeVisible();
  await confirmDelete.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(deleting.getByRole("button", { name: "Delete", exact: true })).toHaveCount(0);
  await deleting.locator("button.close").first().click();

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const savedEntries = unzipSync(readFileSync(saved));
  const names = Object.keys(savedEntries)
    .filter((name) => /^metadata\/filament_settings_\d+\.config$/i.test(name))
    .map((name) => (JSON.parse(strFromU8(savedEntries[name])) as { name?: string }).name);
  expect(names).not.toContain("Project Delete Filament");

  await page.goto("/");
  await openProject(page, saved);
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).not.toContainText(
    "Project Delete Filament",
  );
});

test("an opened project keeps its filament edits and asks before they are lost", async ({ page }) => {
  test.setTimeout(120_000);
  mkdirSync(`${artifacts}opened/`, { recursive: true });
  // Without an installed printer only the project holds its filament preset.
  await openWithoutPrinters(page, `${root}tests/parity/bbl-eager-enforce/all-surfaces.3mf`);
  const title = page.locator(".titlebar-title");
  await expect(title).toHaveText("all-surfaces.3mf - Ares");
  await expertMode(page);
  const dialog = await editDensity(page, "1.39");
  await expect(dialog.getByTestId("filament-edited")).toContainText("1 modified option");
  await expect(dialog.getByRole("button", { name: "Save As", exact: true })).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "Delete", exact: true })).toHaveCount(0);
  await dialog.locator("button.close").first().click();
  await expect(title).toHaveText("*all-surfaces.3mf - Ares");

  const newProject = async () => {
    await page.getByRole("button", { name: "File", exact: true }).click();
    await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  };
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await newProject();
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  const saved = `${artifacts}opened/saved.3mf`;
  await saveProject(page, saved);
  const config = JSON.parse(strFromU8(unzipSync(readFileSync(saved))[CONFIG])) as Record<string, string[]>;
  expect(config.filament_density).toEqual(["1.39"]);
  await editDensity(page, "1.41");
  await dialog.locator("button.close").first().click();
  await newProject();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  await expect(title).toHaveText("Ares");
});
