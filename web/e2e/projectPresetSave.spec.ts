// Preset inside project: Save As from a project-owned filament, Save Project writes the project preset into
// the 3MF, and reopening the file in a fresh page offers/selects it and slices the same G-code as Native.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { expectNative } from "./presetDraftNative";
import { openProject, saveProject, slicePlate } from "./mixedFilamentProject";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/project-preset-save/`;
const CONFIG = "Metadata/project_settings.config";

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

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({
    position: { x: (box.width * 5) / 6, y: box.height / 2 },
  });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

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
  await expertMode(page);
  await openFilamentSettings(page, 1);
  const dialog = page.getByRole("dialog", {
    name: "Filament settings",
    exact: true,
  });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", {
    name: "filament_density",
    exact: true,
  });
  await density.fill("1.39");
  await density.blur();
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
  await expertMode(page);
  await openFilamentSettings(page, 1);
  const dialog = page.getByRole("dialog", {
    name: "Filament settings",
    exact: true,
  });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", {
    name: "filament_density",
    exact: true,
  });
  await density.fill("1.39");
  await density.blur();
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
