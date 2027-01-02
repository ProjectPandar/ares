import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";
import { choose, PRESETS } from "./lhPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const H2D = `${root}tests/parity/master-extruder-id/stock-right-only.3mf`;
const MIXED = `${root}tests/parity/mixed-filament-runtime/physical-control.3mf`;
const prompt = (page: Page) => page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });

async function expert(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function openFilament(page: Page, slot: number) {
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page
    .getByRole("button", { name: new RegExp(`^(Edit filament ${slot} settings|Filament ${slot} actions)$`) })
    .click();
  const edit = page.getByRole("menuitem", { name: "Edit", exact: true });
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(edit.or(dialog)).toBeVisible();
  if (await edit.isVisible()) await edit.click();
}

async function filamentTab(dialog: import("@playwright/test").Locator) {
  const tab = dialog.getByRole("tab", { name: "Filament", exact: true });
  if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click();
}

async function densityValue(page: Page, slot: number): Promise<string> {
  await openFilament(page, slot);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  await filamentTab(dialog);
  const value = await dialog.getByRole("textbox", { name: "filament_density", exact: true }).inputValue();
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
  return value;
}

async function editBoth(page: Page) {
  await layerHeight(page).fill("0.24");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.24");
  await openFilament(page, 1);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filamentTab(dialog);
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.41");
  await density.blur();
  await expect(density).toHaveValue("1.41");
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

async function pickPrinter(page: Page, model: string) {
  await printer(page).click();
  const listbox = page.getByRole("listbox", { name: "Printer preset", exact: true });
  await expect(listbox).toBeVisible();
  const option = listbox
    .getByRole("group", { name: "System presets" })
    .getByRole("option", { name: model, exact: true });
  await expect(option).toBeVisible();
  await option.scrollIntoViewIfNeeded();
  await option.click({ force: true });
}

test("printer change asks for process and filament; Cancel keeps both values", async ({ page }) => {
  await openProject(page, H2D);
  await pickPrinter(page, "Bambu Lab H2D");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expert(page);
  await editBoth(page);
  await pickPrinter(page, "Bambu Lab P1S");
  const first = prompt(page);
  await expect(first).toBeVisible();
  await first.locator("header button.close").click();
  await expect(first).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", "Bambu Lab H2D 0.4 nozzle");
  await expect(layerHeight(page)).toHaveValue("0.24");
  expect(await densityValue(page, 1)).toBe("1.41");
});

test("printer change Discard resets a changed process and filament on a never used printer", async ({ page }) => {
  await openProject(page, H2D);
  await pickPrinter(page, "Bambu Lab H2D");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expert(page);
  await editBoth(page);
  await pickPrinter(page, "Bambu Lab P1S");
  await prompt(page).getByRole("button", { name: "Discard", exact: true }).click();
  const second = prompt(page);
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(prompt(page)).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab P1S/, { timeout: 60_000 });
  await expect(layerHeight(page)).not.toHaveValue("0.24");
  expect(await densityValue(page, 1)).not.toBe("1.41");
});

async function setupStinger(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await printer(page).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const printers = page.getByRole("dialog", { name: "Printer Selection" });
  await printers.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await printers.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await printers.getByRole("button", { name: "Creality", exact: true }).click();
  await printers.getByRole("checkbox", { name: "Creality Ender-3", exact: true }).check();
  await printers.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(printers).toHaveCount(0, { timeout: 60_000 });
  await pickPrinter(page, PRESETS.printer);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

test("printer change Transfer writes both values onto a never used printer", async ({ page }) => {
  await setupStinger(page);
  await expert(page);
  await editBoth(page);
  await pickPrinter(page, "Creality Ender-3");
  await prompt(page).getByRole("button", { name: "Transfer", exact: true }).click();
  const second = prompt(page);
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(prompt(page)).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", /Creality Ender-3/, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(layerHeight(page)).toHaveValue("0.24");
  expect(await densityValue(page, 1)).toBe("1.41");
});

test("H2D to X1C transfers an indexed row with the Use Modified Value message", async ({ page }) => {
  await openProject(page, H2D);
  await pickPrinter(page, "Bambu Lab H2D");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expert(page);
  await page.getByRole("tab", { name: "Speed", exact: true }).click();
  const speed = page.getByRole("textbox", { name: "outer_wall_speed", exact: true }).first();
  await speed.fill("99");
  await speed.press("Enter");
  await expect(speed).toHaveValue("99");
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expect(prompt(page)).toBeVisible();
  await prompt(page).getByRole("button", { name: "Transfer", exact: true }).click();
  const notice = page.getByRole("dialog", { name: "Use Modified Value", exact: true });
  await expect(notice).toBeVisible();
  await expect(notice).toContainText("Switching to a printer with different extruder types or numbers");
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(prompt(page)).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  await page.getByRole("tab", { name: "Speed", exact: true }).click();
  await expect(page.getByRole("textbox", { name: "outer_wall_speed", exact: true }).first()).not.toHaveValue("99");
});

test("filament pick with several slots asks nothing; the editor asks", async ({ page }) => {
  const work = `${root}target/web-e2e/unsaved-printer-change/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(MIXED));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.filament_settings_id = ["Bambu PLA Basic @BBL X1C", "Bambu PLA Matte @BBL X1C", "Bambu PLA Basic @BBL X1C"];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(input, zipSync(entries));
  await page.addInitScript(() => {
    const raw = localStorage.getItem("ares.config");
    if (!raw) return;
    const seeded = JSON.parse(raw) as {
      installedPrinters?: Record<string, Record<string, string[]>>;
      printers?: Record<string, unknown>;
    };
    seeded.installedPrinters = {
      ...(seeded.installedPrinters ?? {}),
      BBL: { "Bambu Lab X1 Carbon": ["0.4"] },
    };
    seeded.printers = {
      ...(seeded.printers ?? {}),
      "Bambu Lab X1 Carbon 0.4 nozzle": {
        filaments: ["Bambu PLA Basic @BBL X1C", "Bambu PLA Matte @BBL X1C", "Bambu PLA Basic @BBL X1C"],
        process: "0.20mm Standard @BBL X1C",
        bedType: "Textured PEI Plate",
      },
    };
    localStorage.setItem("ares.config", JSON.stringify(seeded));
  });
  await openProject(page, input);
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Filament 2 preset", exact: true })).toBeVisible();
  await expert(page);
  expect(await densityValue(page, 1)).not.toBe("1.41");
  await openFilament(page, 1);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filamentTab(dialog);
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.41");
  await density.blur();
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Filament 2 preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Filament 2 preset", exact: true })
    .getByRole("option", { name: "Bambu PLA Matte @BBL X1C", exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(prompt(page)).toHaveCount(0);
  await openFilament(page, 2);
  await expect(prompt(page)).toBeVisible();
  await prompt(page).locator("header button.close").click();
  await expect(prompt(page)).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  await openFilament(page, 2);
  await prompt(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toBeVisible();
  await filamentTab(dialog);
  await expect(dialog.getByRole("textbox", { name: "filament_density", exact: true })).not.toHaveValue("1.41");
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
});

test("printer change keeps a compatible process without asking and completes the switch", async ({ page }) => {
  await openProject(page, H2D);
  await pickPrinter(page, "Bambu Lab P1S");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Process preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: "0.20mm Standard @BBL X1C", exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expert(page);
  await layerHeight(page).fill("0.24");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.24");
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  await expect(prompt(page)).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(layerHeight(page)).toHaveValue("0.24");
});

test("printer change keeps a compatible filament without asking", async ({ page }) => {
  await openProject(page, MIXED);
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Filament 1 preset", exact: true })
    .getByRole("option", { name: "Bambu PLA Pure @BBL X1C", exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await pickPrinter(page, "Bambu Lab P1S");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expert(page);
  await openFilament(page, 1);
  const settings = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filamentTab(settings);
  const density = settings.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.41");
  await density.blur();
  await expect(density).toHaveValue("1.41");
  await settings.locator("button.close").first().click();
  await expect(settings).toHaveCount(0);
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  await expect(prompt(page)).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await openFilament(page, 1);
  const moved = prompt(page);
  const kept = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(moved.or(kept)).toBeVisible();
  if (await moved.isVisible()) await moved.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(kept).toBeVisible();
  await filamentTab(kept);
  await expect(kept.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.41");
  await kept.locator("button.close").first().click();
  await expect(kept).toHaveCount(0);
});
