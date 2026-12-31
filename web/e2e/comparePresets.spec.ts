import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const OTHER = "0.14mm Detail @LH Stinger";
const dialog = (page: Page) => page.getByRole("dialog", { name: "Compare presets", exact: true });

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
}

test("Compare presets shows per-type boxes, equal buttons and both value columns", async ({ page }) => {
  await setup(page);
  const sidebar = page.getByTestId("sidebar");
  const compare = sidebar.getByRole("button", { name: "Compare presets", exact: true });
  await expect(compare).toBeVisible();
  await expect(compare).toContainText("");
  await compare.click();

  const printer = (await sidebar.getByRole("button", { name: "Printer preset", exact: true }).getAttribute("title"))!;
  const box = dialog(page);
  await expect(box).toBeVisible();
  await expect(box.getByText("Select presets to compare", { exact: true })).toBeVisible();
  await expect(box.getByRole("button", { name: "Left printer preset", exact: true })).toHaveText(printer);
  await expect(box.getByRole("button", { name: "Right printer preset", exact: true })).toHaveText(printer);
  await expect(box.getByRole("button", { name: "Left filament preset", exact: true })).toHaveText(PRESETS.filament);
  await expect(box.getByRole("button", { name: "Right filament preset", exact: true })).toHaveText(PRESETS.filament);
  await expect(box.getByRole("button", { name: "Left process preset", exact: true })).toHaveText(PRESETS.process);
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(PRESETS.process);
  const showAll = box.getByRole("checkbox", { name: "Show all presets (including incompatible)", exact: true });
  await expect(showAll).not.toBeChecked();
  for (const kind of ["machine", "filament", "process"])
    await expect(box.getByTestId(`compare-equal-${kind}`)).toHaveAttribute("data-status", "equal");
  await expect(box.getByRole("table", { name: "Preset comparison" })).toHaveCount(0);

  await box.getByRole("button", { name: "Right process preset", exact: true }).click();
  await box
    .getByRole("listbox", { name: "Right process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(OTHER);
  await expect(box.getByTestId("compare-equal-process")).toHaveAttribute("data-status", "not_equal");
  await expect(box.getByTestId("compare-equal-filament")).toHaveAttribute("data-status", "equal");
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  await expect(box.getByText(`"${PRESETS.process}" vs "${OTHER}"`, { exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Left Preset Value", exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Right Preset Value", exact: true })).toBeVisible();
  await expect(box.getByRole("columnheader", { name: "Preset value", exact: true })).toBeVisible();
  const row = box.locator('[data-option="layer_height"]');
  await expect(row).toContainText("Layer height");
  await expect(row).toContainText("0.2");
  await expect(row).toContainText("0.14");
  await expect(box.getByText("Strength", { exact: true })).toBeVisible();
  await expect(box.getByText("Walls", { exact: true })).toBeVisible();

  await box.getByTestId("compare-equal-process").click();
  await expect(box.getByRole("button", { name: "Right process preset", exact: true })).toHaveText(PRESETS.process);
  await expect(box.getByTestId("compare-equal-process")).toHaveAttribute("data-status", "equal");
  await expect(box.getByTestId("compare-tree")).toHaveCount(0);

  await box.locator("header button.close").click();
  await expect(box).toHaveCount(0);
  await expect(compare).toBeVisible();
});
