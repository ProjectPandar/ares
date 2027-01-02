// TODO 715: settings search (Search.cpp/SettingsIndex.cpp/fts_fuzzy_match.h) opened by
// Ctrl+F on Prepare, with marked results, keyboard/click jump to process/filament/printer
// page+line (including rows hidden by the current mode), Escape focus return, empty/no-hit
// states, multi-extruder entries and the Preview guard of Plater::search.
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const DUAL_FIXTURE = `${repositoryRoot}tests/parity/master-extruder-id/stock-right-only.3mf`;

async function openFixture(page: Page, fixture = FIXTURE) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openSearch(page: Page) {
  await page.getByTestId("settings-search-trigger").click();
  const dialog = page.getByTestId("settings-search-dialog");
  await expect(dialog).toBeVisible();
  const input = page.getByTestId("settings-search-input");
  await expect(input).toBeFocused();
  return { dialog, input };
}

const results = (page: Page) => page.getByTestId("settings-search-result");

const expectFieldFocused = (page: Page, key: string) =>
  expect
    .poll(() =>
      page
        .locator(`[data-option="${key}"]`)
        .evaluate(
          (field) => field === document.activeElement || field.closest(".option-row") === document.activeElement,
        ),
    )
    .toBe(true);

test("Ctrl+F settings search: marked results, arrows, Enter/click jump, Escape, empty/no-hit and Preview guard", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openFixture(page);

  // Escape closes only the search and returns focus to its trigger button.
  const trigger = page.getByTestId("settings-search-trigger");
  await trigger.focus();
  const { dialog, input } = await openSearch(page);
  await input.fill("Activate");
  await expect(results(page)).toHaveCount(9);
  await expect(results(page).first()).toContainText("Exhaust fan : Activate air filtration");
  await expect(results(page).first().locator("mark")).toHaveText("Activate");
  await expect(results(page).nth(1)).toContainText("Print chamber temperature : Activate temperature control");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();

  // Empty text is the label-sorted full list; whitespace-only and no-hit stay open with an empty state.
  await openSearch(page);
  await expect(results(page)).toHaveCount(652);
  await expect(results(page).first().locator("mark")).toHaveCount(0);
  await input.fill("   ");
  await expect(results(page)).toHaveCount(0);
  await expect(page.getByTestId("settings-search-empty")).toBeVisible();
  await input.fill("zzzzzz");
  await expect(results(page)).toHaveCount(0);
  await expect(page.getByTestId("settings-search-empty")).toBeVisible();
  await page.keyboard.press("Escape");

  // Process: arrows select the second result and Enter jumps to its page and line.
  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("layer height");
  await expect(results(page)).toHaveCount(7);
  for (let i = 0; i < 3; i++) await page.keyboard.press("ArrowDown");
  await expect(results(page).nth(3)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowUp");
  await expect(results(page).nth(2)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowDown");
  await expect(results(page).nth(3)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("settings-search-dialog")).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "Quality", exact: true })).toHaveAttribute("aria-selected", "true");
  await expectFieldFocused(page, "layer_height");

  // Filament: click jumps into the filament settings dialog, page Cooling and field.
  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("Activate");
  await results(page).first().click();
  await expect(page.getByTestId("settings-search-dialog")).toHaveCount(0);
  const filamentDialog = page.getByRole("dialog", { name: "Filament settings" });
  await expect(filamentDialog).toBeVisible();
  await expect(filamentDialog.getByRole("tab", { name: "Cooling", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expectFieldFocused(page, "activate_air_filtration");
  await filamentDialog.getByRole("button", { name: "Close", exact: true }).click();

  // Printer: click jumps into the printer settings dialog, page Extruder and field.
  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("Nozzle diameter");
  await page.locator('[data-testid="settings-search-result"][data-key="nozzle_diameter"]').first().click();
  const printerDialog = page.getByRole("dialog", { name: "Printer settings" });
  await expect(printerDialog).toBeVisible();
  await expect(printerDialog.getByRole("tab", { name: "Extruder", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expectFieldFocused(page, "nozzle_diameter");
  await printerDialog.getByRole("button", { name: "Close", exact: true }).click();

  // The bed texture option is indexed and jumps to the Printable area row.
  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("Bed custom texture");
  await expect(results(page)).toHaveCount(1);
  await page.locator('[data-testid="settings-search-result"][data-key="bed_custom_texture"]').click();
  const textureDialog = page.getByRole("dialog", { name: "Printer settings" });
  await expect(textureDialog).toBeVisible();
  await expect(textureDialog.getByRole("tab", { name: "Basic information", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expectFieldFocused(page, "printable_area");
  await textureDialog.getByRole("button", { name: "Close", exact: true }).click();

  // Hidden-by-mode row: in Simple mode the advanced nozzle_diameter row is still searchable and revealed.
  const modes = page.getByRole("slider", { name: "Settings mode" });
  const { width, height } = (await modes.boundingBox())!;
  await modes.click({ position: { x: width / 6, y: height / 2 } });
  await expect(modes).toHaveAttribute("aria-valuetext", "Simple settings");
  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("Nozzle diameter");
  await page.locator('[data-testid="settings-search-result"][data-key="nozzle_diameter"]').first().click();
  await expect(printerDialog).toBeVisible();
  await expect(printerDialog.getByRole("tab", { name: "Extruder", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expectFieldFocused(page, "nozzle_diameter");
  await printerDialog.getByRole("button", { name: "Close", exact: true }).click();

  // Plater::search(is_preview_shown) guard: Preview ignores Ctrl+F.
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview/);
  await page.getByTestId("settings-search-trigger").click();
  await expect(page.getByTestId("settings-search-dialog")).toHaveCount(0);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
});

test("dual-nozzle printer lists Extruder 1/2 entries and jumps to the selected extruder page", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(DUAL_FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("group", { name: "Left Nozzle", exact: true })).toBeVisible({ timeout: 60_000 });

  await openSearch(page);
  await page.getByTestId("settings-search-input").fill("Nozzle diameter");
  const matches = page.locator('[data-testid="settings-search-result"][data-key="nozzle_diameter"]');
  await expect(matches).toHaveCount(2);
  await expect(matches.nth(0)).toContainText("Extruder 1");
  await expect(matches.nth(1)).toContainText("Extruder 2");
  await matches.nth(1).click();
  const printerDialog = page.getByRole("dialog", { name: "Printer settings" });
  await expect(printerDialog).toBeVisible();
  await expect(printerDialog.getByRole("tab", { name: "Extruder 2", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expectFieldFocused(page, "nozzle_diameter");
});
