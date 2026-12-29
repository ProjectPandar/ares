import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const PROCESS = PRESETS.process;
const OTHER = "0.14mm Detail @LH Stinger";
const combo = (page: Page) => page.getByRole("button", { name: "Process preset", exact: true });
const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });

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
  await choose(page, "mouse", "Process preset", "System presets", PROCESS);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

async function editProcess(page: Page) {
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
}

test("switching a changed process asks with old and new values; Cancel and Discard", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await expect(prompt).toBeVisible();
  await expect(prompt).toContainText(`You have changed some settings of preset "${PROCESS}".`);
  await expect(prompt.getByRole("columnheader", { name: "Old Value", exact: true })).toBeVisible();
  await expect(prompt.getByRole("columnheader", { name: "New Value", exact: true })).toBeVisible();
  await expect(prompt.getByRole("row", { name: /Layer height/ })).toContainText("0.2");
  await expect(prompt.getByRole("row", { name: /Layer height/ })).toContainText("0.3");
  await expect(prompt.getByRole("button", { name: "Transfer", exact: true })).toBeVisible();
  await prompt.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(combo(page)).toHaveText(PROCESS);
  await expect(layerHeight(page)).toHaveValue("0.3");

  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await expect(layerHeight(page)).toHaveValue("0.14");
});

test("Transfer moves only ticked rows and keeps them as the target's edits", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await prompt.getByRole("checkbox", { name: "Layer height", exact: true }).uncheck();
  await prompt.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await expect(layerHeight(page)).toHaveValue("0.14");
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
});

test("Save on a system preset opens the save dialog; Cancel returns to the change dialog", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await prompt.getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  await save.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(save).toHaveCount(0);
  await expect(prompt).toBeVisible();
  await prompt.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(combo(page)).toHaveText(OTHER);
});
