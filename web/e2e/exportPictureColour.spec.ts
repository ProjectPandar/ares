import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { pngPixels } from "./platePictureArchive";
import {
  heldRecalculations,
  holdRecalculationReplies,
  holdRecalculations,
  releaseRecalculations,
} from "./recalculationHold";

const fixture = fileURLToPath(new URL("../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf", import.meta.url));

async function installBambuPrinters(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function openProject(page: Page) {
  await page.addInitScript(holdRecalculationReplies);
  await installBambuPrinters(page);
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function heldColour(page: Page, hex: string) {
  await page.getByTestId("filament-swatch-1").click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await expect(picker).toBeVisible();
  const field = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await holdRecalculations(page);
  await field.fill(hex);
  await field.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect
    .poll(() => heldRecalculations(page), { message: "the colour pick's recalculation reply held", timeout: 60_000 })
    .toBeGreaterThan(0);
}

async function archiveOf(download: Download) {
  const archive = unzipSync(readFileSync((await download.path())!));
  const config = JSON.parse(strFromU8(archive["Metadata/project_settings.config"]!)) as {
    filament_colour: string[];
  };
  return { archive, config };
}

function coloursOf(png: Uint8Array) {
  const { pixels } = pngPixels(png);
  const colours = new Set<string>();
  for (let at = 0; at < pixels.length; at += 4) {
    if (pixels[at + 3] !== 0) colours.add(`${pixels[at]},${pixels[at + 1]},${pixels[at + 2]}`);
  }
  return colours;
}

function rgb(hex: string) {
  return `${Number.parseInt(hex.slice(1, 3), 16)},${Number.parseInt(hex.slice(3, 5), 16)},${Number.parseInt(hex.slice(5, 7), 16)}`;
}

function expectPictureColour(archive: Record<string, Uint8Array>, colour: string, oldColour: string) {
  const noLight = coloursOf(archive["Metadata/plate_no_light_1.png"]!);
  expect(noLight.has(rgb(colour)), `plate_no_light_1.png has ${colour}`).toBe(true);
  expect(noLight.has(rgb(oldColour)), `plate_no_light_1.png loses ${oldColour}`).toBe(false);
  const { pixels } = pngPixels(archive["Metadata/plate_1.png"]!);
  let newLit = false;
  let oldLit = false;
  for (let at = 0; at < pixels.length; at += 4) {
    if (pixels[at + 3] === 0) continue;
    const [r, g, b] = [pixels[at]!, pixels[at + 1]!, pixels[at + 2]!];
    if (colour === "#00C1AE" && g > b + 5 && g > r + 50) newLit = true;
    if (colour === "#FF00FF" && r > 100 && b > 100 && g < r / 2) newLit = true;
    if (oldColour === "#CF3020" && r > g + 30 && r > b + 30) oldLit = true;
    if (oldColour === "#00C1AE" && g > b + 5 && g > r + 50) oldLit = true;
  }
  expect(newLit, `plate_1.png shows the lit ${colour}`).toBe(true);
  expect(oldLit, `plate_1.png no longer shows ${oldColour}`).toBe(false);
}

const fileMenu = (page: Page) => page.getByRole("button", { name: "File", exact: true });

test("a held filament colour pick reaches the Save Project and Generic 3MF pictures", async ({ page }) => {
  test.setTimeout(300_000);
  await openProject(page);

  await heldColour(page, "00c1ae");
  await fileMenu(page).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await expect(dialog).toBeVisible();
  const savedDownload = page.waitForEvent("download", { timeout: 180_000 });
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await releaseRecalculations(page);
  const saved = await archiveOf(await savedDownload);
  expect(saved.config.filament_colour[0]).toBe("#00C1AE");
  expectPictureColour(saved.archive, "#00C1AE", "#CF3020");

  await heldColour(page, "ff00ff");
  const genericDownload = page.waitForEvent("download");
  await fileMenu(page).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export Generic 3MF...", exact: true })
    .click();
  await releaseRecalculations(page);
  const generic = await archiveOf(await genericDownload);
  expect(generic.config.filament_colour[0]).toBe("#FF00FF");
  expectPictureColour(generic.archive, "#FF00FF", "#00C1AE");
});

test("a held filament colour pick reaches a finished plate's sliced export", async ({ page }) => {
  test.setTimeout(300_000);
  await openProject(page);
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await heldColour(page, "00c1ae");
  const download = page.waitForEvent("download");
  await fileMenu(page).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export plate sliced file...", exact: true })
    .click();
  const early = await Promise.race([
    download.then(() => true),
    new Promise<boolean>((resolve) => setTimeout(() => resolve(false), 1000)),
  ]);
  await releaseRecalculations(page);
  const sliced = await archiveOf(await download);
  expect(early, "the sliced export waits for the colour pick").toBe(false);
  expect(sliced.config.filament_colour[0]).toBe("#00C1AE");
  expectPictureColour(sliced.archive, "#00C1AE", "#CF3020");
});
