import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const EMPTY = fileURLToPath(new URL("../../tests/parity/export-stl-saved-project/saved-empty.3mf", import.meta.url));
const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });
const projectDialog = (page: Page, name: string) => page.getByRole("dialog", { name, exact: true });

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
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function filamentDensity(page: Page): Promise<string> {
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  const tab = dialog.getByRole("tab", { name: "Filament", exact: true });
  if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click();
  const value = await dialog.getByRole("textbox", { name: "filament_density", exact: true }).inputValue();
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
  return value;
}

async function setFilamentDensity(page: Page, value: string) {
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  const tab = dialog.getByRole("tab", { name: "Filament", exact: true });
  if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill(value);
  await density.blur();
  await expect(density).toHaveValue(value);
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

async function editBoth(page: Page) {
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await setFilamentDensity(page, "1.41");
}

async function newProject(page: Page) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
}

async function openEmptyProject(page: Page) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("menuitem", { name: "Open Project…", exact: true }).click();
  await (await chooser).setFiles(EMPTY);
}

test("new project Transfer keeps a ticked value and reverts an unticked value", async ({ page }) => {
  await setup(page);
  const baselineLayer = await layerHeight(page).inputValue();
  const baselineDensity = await filamentDensity(page);
  await editBoth(page);
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText(
    "You have previously modified your settings.\nYou can discard the preset values you have modified, or choose to transfer the modified values to the new project",
  );
  await expect(dialog.getByRole("button", { name: "Transfer", exact: true })).toBeVisible();
  const densityRow = dialog.locator('[data-option^="filament_density"]');
  await densityRow.getByRole("checkbox").uncheck();
  await dialog.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue("0.3");
  expect(await filamentDensity(page)).toBe(baselineDensity);
  expect(baselineLayer).not.toBe("0.3");
});

test("new project Discard resets changed preset values and owns a remembered Discard", async ({ page }) => {
  await setup(page);
  const baselineLayer = await layerHeight(page).inputValue();
  const baselineDensity = await filamentDensity(page);
  await editBoth(page);
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("checkbox", { name: "Remember my choice." }).check();
  await dialog.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue(baselineLayer);
  expect(await filamentDensity(page)).toBe(baselineDensity);
  await editBoth(page);
  await newProject(page);
  await expect(projectDialog(page, "Creating a new project")).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue(baselineLayer);
  expect(await filamentDensity(page)).toBe(baselineDensity);
  await editBoth(page);
  await openEmptyProject(page);
  await expect(projectDialog(page, "Load project")).toHaveCount(0);
  await expect(page.getByText(/saved-empty\.3mf/).first()).toBeVisible({ timeout: 60_000 });
  await expect(layerHeight(page)).toHaveValue("0.2");
});

test("new project Save asks two names and stores both values on the saved presets", async ({ page }) => {
  await setup(page);
  await editBoth(page);
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  const processName = save.getByRole("textbox", { name: "Process preset name", exact: true });
  const filamentName = save.getByRole("textbox", { name: "Filament preset name", exact: true });
  await processName.fill("My 0.3 Process");
  await filamentName.fill("My 1.41 Filament");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("My 0.3 Process", {
    timeout: 60_000,
  });
  await expect(layerHeight(page)).toHaveValue("0.3");
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText("My 1.41 Filament", {
    timeout: 60_000,
  });
  expect(await filamentDensity(page)).toBe("1.41");
});

test("open project with changed presets and an empty plate cancels or discards", async ({ page }) => {
  await setup(page);
  await editBoth(page);
  await openEmptyProject(page);
  const dialog = projectDialog(page, "Load project");
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText(
    "You have previously modified your settings.\nYou can save or discard the preset values you have modified.",
  );
  await expect(dialog.getByRole("button", { name: "Transfer", exact: true })).toHaveCount(0);
  await dialog.locator("header button.close").click();
  await expect(dialog).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue("0.3");
  expect(await filamentDensity(page)).toBe("1.41");
  await openEmptyProject(page);
  await projectDialog(page, "Load project").getByRole("button", { name: "Discard", exact: true }).click();
  await expect(projectDialog(page, "Load project")).toHaveCount(0);
  await expect(page.getByText(/saved-empty\.3mf/).first()).toBeVisible({ timeout: 60_000 });
  await expect(layerHeight(page)).toHaveValue("0.2");
});

test("no changed preset opens a new project without the question", async ({ page }) => {
  await setup(page);
  const baselineLayer = await layerHeight(page).inputValue();
  await newProject(page);
  await expect(projectDialog(page, "Creating a new project")).toHaveCount(0);
  await expect(projectDialog(page, "Transfer or discard changes")).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue(baselineLayer);
});

test("deleting the selected process asks only about a changed filament and keeps its value", async ({ page }) => {
  await setup(page);
  const baselineLayer = await layerHeight(page).inputValue();
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await page.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Preset name", exact: true }).fill("My Delete Process");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("My Delete Process", {
    timeout: 60_000,
  });
  await layerHeight(page).fill("0.25");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.25");
  await setFilamentDensity(page, "1.41");
  await page.getByTestId("process-settings").getByRole("button", { name: "Delete", exact: true }).click();
  const confirm = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await confirm.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(projectDialog(page, "Transfer or discard changes")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(PRESETS.process, {
    timeout: 60_000,
  });
  await expect(layerHeight(page)).toHaveValue(baselineLayer);
  expect(await filamentDensity(page)).toBe("1.41");
});

test("New Project Save on an own process preset needs no name dialog and keeps its value", async ({ page }) => {
  await setup(page);
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await page.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Preset name", exact: true }).fill("My Own Project Process");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("My Own Project Process", {
    timeout: 60_000,
  });
  await layerHeight(page).fill("0.25");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.25");
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Save preset", exact: true })).toHaveCount(0);
  await expect(dialog).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("My Own Project Process", {
    timeout: 60_000,
  });
  await expect(layerHeight(page)).toHaveValue("0.25");
});

test("Remember my choice with Save saves the presets on the next project", async ({ page }) => {
  await setup(page);
  await editBoth(page);
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await dialog.getByRole("checkbox", { name: "Remember my choice." }).check();
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Process preset name", exact: true }).fill("My Remembered Process");
  await save.getByRole("textbox", { name: "Filament preset name", exact: true }).fill("My Remembered Filament");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("My Remembered Process", {
    timeout: 60_000,
  });
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText(
    "My Remembered Filament",
    { timeout: 60_000 },
  );
  await layerHeight(page).fill("0.25");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.25");
  await setFilamentDensity(page, "1.42");
  await newProject(page);
  await expect(projectDialog(page, "Creating a new project")).toHaveCount(0);
  await expect(layerHeight(page)).toHaveValue("0.25");
  expect(await filamentDensity(page)).toBe("1.42");
});

test("Preferences clears the remembered preset choice", async ({ page }) => {
  await setup(page);
  await editBoth(page);
  await newProject(page);
  const dialog = projectDialog(page, "Creating a new project");
  await dialog.getByRole("checkbox", { name: "Remember my choice." }).check();
  await dialog.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await editBoth(page);
  await newProject(page);
  await expect(projectDialog(page, "Creating a new project")).toHaveCount(0);
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(preferences).toBeVisible();
  await preferences.getByRole("tab", { name: "Control", exact: true }).click();
  await preferences.getByRole("button", { name: "Clear my choice on the unsaved projects." }).click();
  await preferences.getByRole("button", { name: "Clear my choice on the unsaved presets." }).click();
  await preferences.locator("button.close").first().click();
  await expect(preferences).toHaveCount(0);
  await editBoth(page);
  await newProject(page);
  await expect(projectDialog(page, "Creating a new project")).toBeVisible();
});
