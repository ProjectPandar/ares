import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { closeSpace, dialog, input, openSpace, ready, rows } from "./speedDialSupport";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

async function runCommand(page: Page, query: string) {
  await openSpace(page);
  await input(page).fill(query);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
}

test("plates and recent projects are dynamic rows and run their actions", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  await runCommand(page, "Add Plate");
  await expect(page.locator(".object-row.plate-row")).toHaveCount(2);
  await runCommand(page, "Rename Plate");
  const renameDialog = page.getByRole("dialog", { name: "Edit Plate Name" });
  await expect(renameDialog).toBeVisible();
  await renameDialog.getByRole("textbox", { name: "Plate name" }).fill("Side & <B>");
  await renameDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.locator(".object-row.plate-row").nth(1)).toContainText("Plate 2 (Side & <B>)");
  await runCommand(page, "Add Plate");
  await expect(page.locator(".object-row.plate-row")).toHaveCount(3);

  await openSpace(page);
  await input(page).fill("Go to Plate");
  const plateRows = page.locator('[data-testid="speed-dial-row"][data-id^="orca_plate_goto:"]');
  await expect(plateRows).toHaveCount(3);
  await expect(plateRows.nth(0)).toContainText("Plate");
  await expect(plateRows.nth(0)).toContainText("Go to Plate 1");
  await expect(plateRows.nth(1)).toContainText("Go to Plate 2 (Side & <B>)");
  await expect(plateRows.nth(2)).toContainText("Go to Plate 3");
  await plateRows.nth(1).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator(".object-row.plate-row").nth(1)).toHaveAttribute("aria-selected", "true");

  await openSpace(page);
  await input(page).fill("Side & <B>");
  await expect(page.locator('[data-testid="speed-dial-row"][data-id="orca_plate_goto:1:orca"]')).toContainText(
    "Go to Plate 2 (Side & <B>)",
  );
  await closeSpace(page);

  // Save a second project so the recents list has two newest-first entries.
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Renamed Recent");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Renamed Recent.3mf");
  await expect(page.locator(".titlebar-title")).toContainText("Renamed Recent");

  await openSpace(page);
  await input(page).fill("Recent Projects");
  const recentRows = page.locator('[data-testid="speed-dial-row"][data-id^="orca_recent_project:"]');
  await expect(recentRows).toHaveCount(2);
  await expect(recentRows.nth(0)).toContainText("Renamed Recent.3mf");
  await expect(recentRows.nth(1)).toContainText("clone-single.3mf");
  await expect(recentRows.nth(0)).toContainText("Recent Projects");
  await input(page).fill("Renamed Recent.3mf");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toHaveAttribute("data-id", "orca_recent_project:Renamed Recent.3mf:orca");

  // The same open function as the File menu asks about unsaved changes.
  await closeSpace(page);
  await runCommand(page, "Add Plate");
  await expect(page.locator(".object-row.plate-row")).toHaveCount(4);
  await openSpace(page);
  await input(page).fill("clone-single.3mf");
  await rows(page).first().click();
  const unsaved = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(unsaved).toBeVisible();
  await unsaved.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toContainText("Renamed Recent");

  await openSpace(page);
  await input(page).fill("clone-single.3mf");
  await rows(page).first().click();
  await expect(unsaved).toBeVisible();
  await unsaved.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toContainText("clone-single.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("settings rows jump to the option and an expert option prompts a mode switch", async ({ page }) => {
  test.setTimeout(120_000);
  await ready(page);
  await openSpace(page);
  await expect(dialog(page)).toHaveAttribute("data-settings-ready", "true");
  await input(page).fill("Layer height");
  const layerHeight = page.locator('[data-testid="speed-dial-row"][data-id="orca_setting:layer_height:1"]');
  await expect(layerHeight).toBeVisible();
  await expect(layerHeight).toContainText("Layer height");
  await expect(layerHeight).toContainText("Process : Quality : Layer height");
  await layerHeight.click();
  await expect(dialog(page)).toHaveCount(0);
  await expect
    .poll(() => page.locator('[data-option="layer_height"]').evaluate((field) => field === document.activeElement))
    .toBe(true);

  await openSpace(page);
  await input(page).fill("Prune angle");
  const prune = page.locator('[data-testid="speed-dial-row"][data-id="orca_setting:lightning_prune_angle:1"]');
  await expect(prune).toBeVisible();
  await expect(prune).toContainText("Prune angle");
  await expect(prune).toContainText("Expert");
  await prune.click();
  const prompt = page.getByRole("alertdialog", { name: "Switch settings mode" });
  await expect(prompt).toBeVisible();
  await expect(prompt).toContainText(
    '"Prune angle" is a Expert setting. Switch from Simple mode to Expert mode to edit it?',
  );
  await prompt.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByRole("slider", { name: "Settings mode" })).toHaveAttribute(
    "aria-valuetext",
    "Simple settings",
  );

  await openSpace(page);
  await input(page).fill("Prune angle");
  await prune.click();
  await expect(prompt).toBeVisible();
  await prompt.getByRole("button", { name: "OK", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByRole("slider", { name: "Settings mode" })).toHaveAttribute(
    "aria-valuetext",
    "Expert settings",
  );
  await expect
    .poll(() =>
      page.locator('[data-option="lightning_prune_angle"]').evaluate((field) => field === document.activeElement),
    )
    .toBe(true);
});
