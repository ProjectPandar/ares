import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";
import { downloadProjectFile } from "./projectDownload";

const OTHER = "0.14mm Detail @LH Stinger";
const TRANSFER_TIP =
  "Transfer the selected options from left preset to the right.\nNote: New modified presets will be selected in settings tabs after close this dialog.";
const boxOf = (page: Page) => page.getByRole("dialog", { name: "Compare presets", exact: true });

test.use({ firstRunConfig: false });

async function setupLh(page: Page) {
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await page.goto("/");
  await wizard.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await wizard.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 120_000 });
  await expect(filaments).toHaveCount(0, { timeout: 120_000 });
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

async function openCompare(page: Page) {
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = boxOf(page);
  await expect(box).toBeVisible();
  return box;
}

async function pickIn(box: ReturnType<typeof boxOf>, combo: string, option: string) {
  await box.getByRole("button", { name: combo, exact: true }).click();
  await box
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

const rowFor = (box: ReturnType<typeof boxOf>, page: Page, label: string) =>
  box.locator(".compare-option").filter({ has: page.getByText(label, { exact: true }) });

test("Transfer shows controls after differences and copies only ticked values", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  await page
    .getByTestId("import-input")
    .setInputFiles(fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url)));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const clean = fileURLToPath(new URL("../../target/web-e2e/compare-transfer/pre.3mf", import.meta.url));
  mkdirSync(fileURLToPath(new URL("../../target/web-e2e/compare-transfer/", import.meta.url)), { recursive: true });
  await downloadProjectFile(page, clean);
  await expect(page.locator(".titlebar-title")).not.toContainText("*");
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  const use = box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true });
  await expect(use).toBeVisible();
  await expect(use).not.toBeChecked();
  await expect(use).toHaveAttribute(
    "title",
    "If enabled, this dialog can be used for transfer selected values from left to right preset.",
  );
  await expect(box.getByRole("button", { name: "Transfer", exact: true })).toHaveCount(0);
  await expect(box.getByRole("button", { name: "Cancel", exact: true })).toHaveCount(0);
  await expect(box.locator(".compare-option input[type=checkbox]")).toHaveCount(0);

  await use.check();
  const transfer = box.getByRole("button", { name: "Transfer", exact: true });
  const cancel = box.getByRole("button", { name: "Cancel", exact: true });
  await expect(transfer).toBeVisible();
  await expect(cancel).toBeVisible();
  await expect(transfer).toHaveAttribute("title", TRANSFER_TIP);
  await expect(transfer).toBeEnabled();
  await transfer.hover();
  await expect(box.locator(".compare-message")).toHaveText(TRANSFER_TIP);
  await box.getByText("Select presets to compare", { exact: true }).hover();
  const rows = box.locator(".compare-option");
  const target = rowFor(box, page, "Wall loops");
  await expect(target).toHaveCount(1);
  const oldValue = (await target.locator(".compare-old").textContent())!;
  const newValue = (await target.locator(".compare-new").textContent())!;
  expect(oldValue).not.toBe(newValue);
  const layerHeight = rowFor(box, page, "Layer height");
  const rightLayer = (await layerHeight.locator(".compare-new").textContent())!;
  for (let index = 0; index < (await rows.count()); index++) {
    const row = rows.nth(index);
    const label = (await row.locator("td").nth(1).textContent())?.trim();
    if (label !== "Wall loops") await row.getByRole("checkbox").uncheck();
  }
  await expect(target.getByRole("checkbox")).toBeChecked();
  await expect(transfer).toBeEnabled();
  await transfer.click();
  await expect(box).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(OTHER);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(page.locator(".titlebar-title")).toContainText("*");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await expect(
    page.getByText("The current project has unsaved changes. Would you like to save before continuing?"),
  ).toBeVisible();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(
    page.getByText("The current project has unsaved changes. Would you like to save before continuing?"),
  ).toHaveCount(0);
  const sidebar = page.getByTestId("sidebar");
  await sidebar.getByRole("tab", { name: "Strength", exact: true }).click();
  await expect(sidebar.getByRole("spinbutton", { name: "wall_loops", exact: true })).toHaveValue(oldValue);
  await sidebar.getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(sidebar.getByRole("textbox", { name: "layer_height", exact: true })).toHaveValue(rightLayer);
});

test("parent and child checkboxes follow each other and unticked rows are grey", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  await box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true }).check();
  const walls = box.getByRole("checkbox", { name: "Select Walls", exact: true });
  const wall = box.getByRole("checkbox", { name: "Select Wall loops", exact: true });
  await expect(walls).toBeChecked();
  await expect(wall).toBeChecked();
  await walls.uncheck();
  await expect(wall).not.toBeChecked();
  const row = rowFor(box, page, "Wall loops");
  await expect(row).toHaveClass(/unticked/);
  await expect(row.locator("td").nth(1)).toHaveCSS("color", "rgb(128, 128, 128)");
  await wall.check();
  await expect(walls).toBeChecked();
  await expect(row).not.toHaveClass(/unticked/);
});

test("dirty active preset disables Transfer until the right preset is the active one", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  const sidebar = page.getByTestId("sidebar");
  const height = sidebar.getByRole("textbox", { name: "layer_height", exact: true });
  await height.fill("0.3");
  await height.press("Enter");
  await expect(height).toHaveValue("0.3");
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  await expect(box).toHaveAttribute("aria-busy", "false");
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  await box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true }).check();
  const transfer = box.getByRole("button", { name: "Transfer", exact: true });
  await expect(transfer).toBeDisabled();
  await expect(box.locator(".compare-message")).toHaveText(
    "You can only transfer to current active profile because it has been modified.",
  );
  await pickIn(box, "Left process preset", OTHER);
  await expect(box.getByTestId("compare-tree")).toHaveCount(0);
  await pickIn(box, "Right process preset", PRESETS.process);
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  await expect(box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true })).toBeChecked();
  await expect(transfer).toBeEnabled();
  await expect(box.locator(".compare-message")).toHaveCount(0);
});

test("Transfer with no ticked rows is disabled and Cancel changes nothing", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  await box.getByRole("checkbox", { name: "Transfer values from left to right", exact: true }).check();
  const rows = box.locator(".compare-option");
  for (let index = 0; index < (await rows.count()); index++) await rows.nth(index).getByRole("checkbox").uncheck();
  await expect(box.getByRole("button", { name: "Transfer", exact: true })).toBeDisabled();
  await box.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(box).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(PRESETS.process);
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
});
