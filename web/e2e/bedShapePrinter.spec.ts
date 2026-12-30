// Printer settings "Set..." bed shape row (`Tab.cpp:8755-8796`): draft, project save, revert, files.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project, saveProject } from "./mixedFilamentProject";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/bed-shape-printer/`;
const source = `${root}tests/parity/mixed-filament-runtime/physical-control.3mf`;
const INSTALLED_PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4"] },
};

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      mode: "advanced",
      installedPrinters: INSTALLED_PRINTERS,
      developerMode: true,
    },
  );
}

async function openFixture(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openPrinterSettings(page: Page) {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function openBedShape(dialog: Locator) {
  await dialog.getByRole("button", { name: "Set...", exact: true }).click();
  const bed = dialog.page().getByRole("dialog", { name: "Bed Shape", exact: true });
  await expect(bed).toBeVisible();
  return bed;
}

const bedPolygon = async (page: Page) => {
  const raw = await page.getByTestId("viewport").first().getAttribute("data-bed");
  return raw ? (JSON.parse(raw) as { polygon: [number, number][] }).polygon : null;
};

const areaPoints = (value: unknown): [number, number][] => {
  const raw = Array.isArray(value) ? value : typeof value === "string" ? value.split(",") : [];
  return raw.map((point) => {
    if (Array.isArray(point)) return [Number(point[0]), Number(point[1])];
    const [x, y] = String(point).split("x").map(Number);
    return [x, y];
  });
};

function projectMoved(path: string, x: number, y: number) {
  const entries = unzipSync(readFileSync(source));
  const model = strFromU8(entries["3D/3dmodel.model"]!).replace(
    'transform="1 0 0 0 1 0 0 0 1 128 134 5"',
    `transform="1 0 0 0 1 0 0 0 1 ${x} ${y} 5"`,
  );
  entries["3D/3dmodel.model"] = strToU8(model);
  writeFileSync(path, zipSync(entries));
  return path;
}

const clearBedFiles = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        const request = indexedDB.deleteDatabase("ares-bed-files");
        request.onsuccess = () => resolve();
        request.onerror = () => resolve();
        request.onblocked = () => resolve();
      }),
  );

test("printer Set... writes printable_area to the draft, view and saved project, and reverts it", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}bed.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ]);

  let settings = await openPrinterSettings(page);
  const bed = await openBedShape(settings);
  await expect(bed.getByLabel("Size X")).toHaveValue("256");
  await expect(bed.getByLabel("Size Y")).toHaveValue("256");
  await bed.getByLabel("Size X").fill("200");
  await bed.getByLabel("Size Y").fill("150");
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect(settings.getByTestId("printer-edited")).toContainText("1 modified option");

  await settings.locator("header button.close").first().click();
  await expect(settings).toHaveCount(0);
  const saved = await saveProject(page, `${artifacts}bed-saved.3mf`);
  expect(areaPoints(saved.printable_area)).toEqual([
    [0, 0],
    [200, 0],
    [200, 150],
    [0, 150],
  ]);
  expect(JSON.stringify(saved.different_settings_to_system)).toContain("printable_area");

  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [200, 0],
      [200, 150],
      [0, 150],
    ]);

  settings = await openPrinterSettings(page);
  await expect(settings.getByTestId("printer-edited")).toContainText("1 modified option");
  await settings.getByRole("button", { name: "Revert printable_area", exact: true }).click();
  await expect(settings.getByTestId("printer-edited")).toContainText("0 modified options");
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ]);
});

test("printer Set... Cancel leaves the draft, view and project unchanged", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}cancel.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ]);

  const settings = await openPrinterSettings(page);
  const bed = await openBedShape(settings);
  await bed.getByLabel("Size X").fill("200");
  await bed.getByLabel("Size Y").fill("150");
  await bed.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect(settings.getByTestId("printer-edited")).toContainText("0 modified options");
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ]);
  const bedAgain = await openBedShape(settings);
  await expect(bedAgain.getByLabel("Size X")).toHaveValue("256");
  await expect(bedAgain.getByLabel("Size Y")).toHaveValue("256");
  await bedAgain.getByRole("button", { name: "Cancel", exact: true }).click();
  await settings.locator("header button.close").first().click();
  const saved = await saveProject(page, `${artifacts}cancel-saved.3mf`);
  expect(areaPoints(saved.printable_area)).toEqual([
    [0, 0],
    [256, 0],
    [256, 256],
    [0, 256],
  ]);
  expect(JSON.stringify(saved.different_settings_to_system ?? "")).not.toContain("printable_area");
});

test("printer bed texture survives Save As and reload, and is red after clearing the browser files", async ({
  page,
}) => {
  mkdirSync(artifacts, { recursive: true });
  writeFileSync(`${artifacts}logo.png`, new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}texture.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });

  let settings = await openPrinterSettings(page);
  let bed = await openBedShape(settings);
  await bed.getByLabel("Load texture").setInputFiles(`${artifacts}logo.png`);
  const name = bed.getByTestId("bed-texture-name");
  await expect(name).toHaveText("logo.png");
  const storedValue = await name.getAttribute("title");
  expect(storedValue).toMatch(/^[0-9a-f]{16}\/logo\.png$/);
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect(settings.getByTestId("printer-edited")).toContainText("1 modified option");
  await settings.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  const nameField = save.getByRole("textbox");
  await expect.poll(() => nameField.inputValue()).not.toBe("");
  await nameField.fill("Bed Texture Printer");
  await expect(nameField).toHaveValue("Bed Texture Printer");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await settings.locator("header button.close").first().click();
  await expect(settings).toHaveCount(0);
  await expect(printer).toHaveAttribute("title", "Bed Texture Printer", { timeout: 60_000 });

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${artifacts}texture.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Bed Texture Printer", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", "Bed Texture Printer", { timeout: 60_000 });
  settings = await openPrinterSettings(page);
  bed = await openBedShape(settings);
  await expect(bed.getByTestId("bed-texture-name")).toHaveText("logo.png");
  await expect(bed.getByTestId("bed-texture-name")).not.toHaveCSS("color", "rgb(225, 71, 71)");
  await expect(bed.getByTestId("bed-texture-name")).toHaveAttribute("title", storedValue!);
  await bed.getByRole("button", { name: "Cancel", exact: true }).click();

  await clearBedFiles(page);
  bed = await openBedShape(settings);
  await expect(bed.getByTestId("bed-texture-name")).toHaveText("logo.png");
  await expect(bed.getByTestId("bed-texture-name")).toHaveCSS("color", "rgb(225, 71, 71)");
  await expect(bed.getByTestId("bed-texture-name")).toHaveAttribute("title", `Not found: ${storedValue}`);
});

test("printer Set... marks an object outside the new plate and puts it back on revert", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(page, projectMoved(`${artifacts}outside.3mf`, 180, 160));
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const objects = page.getByTestId("object-list");
  await expect(objects.getByText("Outside", { exact: true })).toHaveCount(0);

  const settings = await openPrinterSettings(page);
  const bed = await openBedShape(settings);
  await bed.getByLabel("Size X").fill("200");
  await bed.getByLabel("Size Y").fill("150");
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [200, 0],
      [200, 150],
      [0, 150],
    ]);
  await expect(objects.getByText("Outside", { exact: true })).toBeVisible();
  await settings.getByRole("button", { name: "Revert printable_area", exact: true }).click();
  await expect
    .poll(() => bedPolygon(page))
    .toEqual([
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ]);
  await expect(objects.getByText("Outside", { exact: true })).toHaveCount(0);
});
