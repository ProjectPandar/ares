import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";
import { choosePrinterOption } from "./printerOptions";

const OTHER = "0.14mm Detail @LH Stinger";
const boxOf = (page: Page) => page.getByRole("dialog", { name: "Compare presets", exact: true });
const compareButton = (page: Page) =>
  page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true });

test.use({ firstRunConfig: false });

async function pick(page: Page, combo: string, option: string) {
  await page.getByRole("button", { name: combo, exact: true }).click();
  await page
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

async function pickIn(box: ReturnType<typeof boxOf>, combo: string, option: string) {
  await box.getByRole("button", { name: combo, exact: true }).click();
  await box
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("option", { name: option, exact: true })
    .click();
}

async function optionsIn(box: ReturnType<typeof boxOf>, combo: string): Promise<string[]> {
  await box.getByRole("button", { name: combo, exact: true }).click();
  const options = await box.getByRole("listbox", { name: combo, exact: true }).getByRole("option").allTextContents();
  await box.getByText("Select presets to compare", { exact: true }).click();
  return options;
}

async function openCompare(page: Page) {
  await compareButton(page).click();
  const box = boxOf(page);
  await expect(box).toBeVisible();
  return box;
}

async function finishFirstRun(page: Page, check: (wizard: import("@playwright/test").Locator) => Promise<void>) {
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await page.goto("/");
  await check(wizard);
  await wizard.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 120_000 });
  await expect(filaments).toHaveCount(0, { timeout: 120_000 });
}

async function setupLh(page: Page, bothPrinters = false) {
  await finishFirstRun(page, async (wizard) => {
    await wizard.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
    await wizard.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
    if (bothPrinters) await wizard.getByRole("checkbox", { name: "LH Stinger MMU", exact: true }).check();
  });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "LH Stinger 0.4 nozzle",
    { timeout: 60_000 },
  );
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

async function setupBblAndCreality(page: Page) {
  await finishFirstRun(page, async (wizard) => {
    await wizard.getByRole("button", { name: "BBL", exact: true }).click();
    await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
    await wizard.getByRole("button", { name: "Creality", exact: true }).click();
    await wizard.getByRole("checkbox", { name: "Creality Ender-3", exact: true }).check();
  });
  await pick(page, "Printer preset", "Bambu Lab X1 Carbon");
  await choosePrinterOption(page.getByRole("button", { name: "Nozzle diameter", exact: true }), "0.4 mm");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab X1 Carbon 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await pick(page, "Process preset", "0.20mm Standard @BBL X1C");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await pick(page, "Filament 1 preset", "Bambu PLA Basic @BBL X1C");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

test("printer boxes list both installed LH printers by preset name and compare them", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page, true);
  const box = await openCompare(page);
  await expect(box.getByRole("button", { name: "Left printer preset", exact: true })).toHaveText(
    "LH Stinger 0.4 nozzle",
  );
  await expect(box.getByRole("button", { name: "Right printer preset", exact: true })).toHaveText(
    "LH Stinger 0.4 nozzle",
  );
  const options = await optionsIn(box, "Right printer preset");
  expect(options).toContain("LH Stinger MMU 0.4 nozzle");
  await pickIn(box, "Right printer preset", "LH Stinger MMU 0.4 nozzle");
  await expect(box.getByTestId("compare-equal-machine")).toHaveAttribute("data-status", "not_equal");
  await expect(box.getByText('"LH Stinger 0.4 nozzle" vs "LH Stinger MMU 0.4 nozzle"', { exact: true })).toBeVisible();
  await expect(box.getByTestId("compare-tree")).toBeVisible();
});

test("filament list hides uninstalled presets until Show all; printer changes update dependents", async ({ page }) => {
  test.setTimeout(180_000);
  await setupBblAndCreality(page);
  const box = await openCompare(page);
  const rightFilament = box.getByRole("button", { name: "Right filament preset", exact: true });
  const rightProcess = box.getByRole("button", { name: "Right process preset", exact: true });
  const rightPrinter = box.getByRole("button", { name: "Right printer preset", exact: true });
  await expect(rightPrinter).toHaveText("Bambu Lab X1 Carbon 0.4 nozzle");
  const visible = await optionsIn(box, "Right filament preset");
  expect(visible).toContain("Bambu PLA Basic @BBL X1C");
  expect(visible).not.toContain("Bambu PLA Galaxy @BBL X1C");
  const showAll = box.getByRole("checkbox", { name: "Show all presets (including incompatible)", exact: true });
  await showAll.check();
  const all = await optionsIn(box, "Right filament preset");
  expect(all).toContain("Bambu PLA Galaxy @BBL X1C");
  await showAll.uncheck();

  const leftProcess = (await box.getByRole("button", { name: "Left process preset", exact: true }).textContent())!;
  const leftFilament = (await box.getByRole("button", { name: "Left filament preset", exact: true }).textContent())!;
  await pickIn(box, "Right printer preset", "Creality Ender-3 0.4 nozzle");
  await expect(rightProcess).not.toHaveText(leftProcess, { timeout: 30_000 });
  await expect(rightFilament).not.toHaveText(leftFilament, { timeout: 30_000 });
  await expect(rightPrinter).toHaveText("Creality Ender-3 0.4 nozzle");
  const crealityProcess = (await rightProcess.textContent())!;
  await box.getByTestId("compare-equal-machine").click();
  await expect(rightPrinter).toHaveText("Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 30_000 });
  await expect(rightProcess).not.toHaveText(crealityProcess, { timeout: 30_000 });
  await expect(rightProcess).toHaveText(leftProcess, { timeout: 30_000 });
});

test("unsaved wall_loops edits appear in compare rows and tree icons follow the original", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  const sidebar = page.getByTestId("sidebar");
  await sidebar.getByRole("tab", { name: "Strength", exact: true }).click();
  const walls = sidebar.getByRole("spinbutton", { name: "wall_loops", exact: true });
  await walls.fill("9");
  await walls.blur();
  await expect(walls).toHaveValue("9");
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  const row = box.locator(".compare-option").filter({ has: page.getByText("Wall loops", { exact: true }) });
  await expect(row).toHaveCount(1);
  await expect(row.locator("td").nth(1)).toHaveText("9");
  const rootIcon = box.locator(".compare-root .orca-icon").first();
  await expect(rootIcon).toHaveAttribute("src", /cog/);
  const groupIcon = box.locator(".compare-group .orca-icon").first();
  await expect(groupIcon).toHaveAttribute("src", /node_dot/);
});

test("long compare values shorten and open FullCompare with Left and Right headers", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  const sidebar = page.getByTestId("sidebar");
  const switcher = sidebar.getByRole("slider", { name: "Settings mode" });
  const slider = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (slider.width * 5) / 6, y: slider.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await sidebar.getByRole("tab", { name: "Others", exact: true }).click();
  const long = "alpha beta gamma delta epsilon zeta";
  const post = sidebar.getByRole("textbox", { name: "post_process", exact: true });
  await post.fill(long);
  await post.blur();
  await expect(post).toHaveValue(long);
  const box = await openCompare(page);
  await pickIn(box, "Right process preset", OTHER);
  const row = box
    .locator(".compare-option")
    .filter({ has: page.getByText("Post-processing Scripts", { exact: true }) });
  await expect(row).toHaveCount(1);
  const left = row.locator("td").nth(1);
  await expect(left).toHaveText(/\.\.\.$/);
  expect((await left.textContent())!.length).toBeLessThanOrEqual(33);
  await row.dblclick();
  const compare = page.locator("dialog.unsaved-compare-dialog");
  await expect(compare).toBeVisible();
  await expect(compare.locator(".unsaved-compare-column h3")).toHaveText(["Left Preset Value", "Right Preset Value"]);
  await expect(compare.locator(".unsaved-compare-text").first()).toContainText(long);
  await compare.getByRole("button", { name: "OK", exact: true }).click();
  await expect(compare).toHaveCount(0);
  await row.click({ button: "right" });
  await expect(compare).toBeVisible();
  await compare.getByRole("button", { name: "OK", exact: true }).click();
});

test("an unchanged user process copy is not_equal with a childless root", async ({ page }) => {
  test.setTimeout(150_000);
  await setupLh(page);
  await page.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Preset name", exact: true }).fill("Daily Copy");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("Daily Copy", {
    timeout: 60_000,
  });
  const box = await openCompare(page);
  await pickIn(box, "Left process preset", PRESETS.process);
  await expect(box.getByTestId("compare-equal-process")).toHaveAttribute("data-status", "not_equal");
  await expect(box.getByText(`"${PRESETS.process}" vs "Daily Copy"`, { exact: true })).toBeVisible();
  await expect(box.getByTestId("compare-tree")).toBeVisible();
  await expect(box.locator(".compare-option")).toHaveCount(0);
});
