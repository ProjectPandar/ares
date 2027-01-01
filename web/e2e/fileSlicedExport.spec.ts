import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose } from "./lhPresets";
import { PROJECT_CONFIG } from "./presetSelectOracle";
import { downloadProjectFile } from "./projectDownload";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/file-sliced-export/", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/window-export/one-part.3mf`;

async function pickExport(page: Page, label: string): Promise<Download> {
  const file = page.getByRole("button", { name: "File", exact: true });
  const menu = page.getByRole("menu", { name: "File", exact: true });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await file.click();
      await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: label, exact: true })
        .click();
    })(),
  ]);
  return download;
}

async function downloadBytes(download: Download): Promise<Buffer> {
  return readFileSync((await download.path())!);
}

async function openFile(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function slicePlate(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
}

const projectConfig = async (download: Download) =>
  JSON.parse(strFromU8(unzipSync(await downloadBytes(download))[PROJECT_CONFIG]!)) as Record<string, string | string[]>;

test("window sliced-file export reuses the ready plate slice for current and all plates", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  const fileButton = page.getByRole("button", { name: "File", exact: true });
  const exportMenu = page.getByRole("menu", { name: "Export", exact: true });
  const row = (label: string) => exportMenu.getByRole("menuitem", { name: label, exact: true });
  const openExport = async () => {
    await fileButton.click();
    await page
      .getByRole("menu", { name: "File", exact: true })
      .getByRole("menuitem", { name: "Export", exact: true })
      .hover();
  };
  await openExport();
  await expect(row("Export plate sliced file...")).toHaveAttribute("aria-disabled", "true");
  await expect(row("Export all plate sliced file...")).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  const generic = await pickExport(page, "Export Generic 3MF...");
  const genericBytes = await downloadBytes(generic);

  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  const [gcode] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const gcodeBytes = await downloadBytes(gcode);
  const gcodeName = gcode.suggestedFilename();
  expect(gcodeName).toMatch(/^one-part_PETG_[\d.]+g_(?:<1s|\d+[dhms])+\.gcode$/);
  const slicedName = gcodeName.replace(/\.gcode$/, ".gcode.3mf");
  const exportNotice = page.getByTestId("export-finished-notice");
  await expect(exportNotice).toContainText(`Exported successfully\n${gcodeName}`);
  await expect(exportNotice).toHaveAttribute("data-level", "regular");
  await exportNotice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(exportNotice).toHaveCount(0);

  const current = await pickExport(page, "Export plate sliced file...");
  expect(current.suggestedFilename()).toBe(slicedName);
  const currentBytes = await downloadBytes(current);
  const members = unzipSync(currentBytes);
  const order = Object.keys(members);
  expect(order).toEqual([
    "[Content_Types].xml",
    "Metadata/plate_1.png",
    "Metadata/plate_1_small.png",
    "Metadata/plate_no_light_1.png",
    "Metadata/top_1.png",
    "Metadata/pick_1.png",
    "Metadata/plate_1.json",
    "3D/3dmodel.model",
    "Metadata/project_settings.config",
    "Metadata/plate_1.gcode.md5",
    "Metadata/plate_1.gcode",
    "Metadata/_rels/model_settings.config.rels",
    "Metadata/model_settings.config",
    "Metadata/slice_info.config",
    "Metadata/filament_sequence.json",
    "_rels/.rels",
  ]);
  expect(Buffer.from(members["Metadata/plate_1.gcode"]!).equals(gcodeBytes)).toBe(true);
  const genericConfig = unzipSync(genericBytes)["Metadata/project_settings.config"]!;
  expect(Buffer.from(members["Metadata/project_settings.config"]!).equals(Buffer.from(genericConfig))).toBe(true);
  const model = Buffer.from(members["3D/3dmodel.model"]!).toString("utf8");
  expect(model).toContain("<resources>\n </resources>");
  expect(model).toContain("<build/>");
  const modelSettings = Buffer.from(members["Metadata/model_settings.config"]!).toString("utf8");
  expect(modelSettings).toContain('<metadata key="gcode_file" value="Metadata/plate_1.gcode"/>');
  expect(modelSettings).not.toContain("<model_instance>");

  const all = await pickExport(page, "Export all plate sliced file...");
  expect(all.suggestedFilename()).toBe(slicedName);
  const allMembers = unzipSync(await downloadBytes(all));
  expect(Buffer.from(allMembers["Metadata/plate_1.gcode"]!).equals(gcodeBytes)).toBe(true);
  expect(
    Buffer.from(allMembers["Metadata/model_settings.config"]!).equals(
      Buffer.from(members["Metadata/model_settings.config"]!),
    ),
  ).toBe(true);

  writeFileSync(`${artifacts}members.json`, `${JSON.stringify({ order, bytes: currentBytes.length }, null, 2)}\n`);
});

// GCodeViewer.cpp:1704 tests each plate's paths against the bed of that plate.
test("all plates of a project go into one sliced file", async ({ page }) => {
  test.setTimeout(300_000);
  await openFile(page, `${repositoryRoot}tests/parity/custom-gcode-overview/two-plates.3mf`);
  const plates = page.getByRole("navigation", { name: "Plates" });
  const gcodes: Buffer[] = [];
  let currentName = "";
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  for (const plate of [1, 2]) {
    await plates.getByRole("button", { name: `Plate ${plate}`, exact: true }).click();
    await slicePlate(page);
    await expect(page.getByText("A G-code path goes beyond plate boundaries.")).toHaveCount(0);
    const [gcode] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
    ]);
    gcodes.push(await downloadBytes(gcode));
    currentName = gcode.suggestedFilename();
  }
  const all = await pickExport(page, "Export all plate sliced file...");
  // Plater::export_gcode_3mf names the file after the current plate (Plater.cpp:19684-19696).
  expect(all.suggestedFilename()).toBe(currentName.replace(/\.gcode$/, ".gcode.3mf"));
  const members = unzipSync(await downloadBytes(all));
  for (const [index, gcode] of gcodes.entries())
    expect(Buffer.from(members[`Metadata/plate_${index + 1}.gcode`]!).equals(gcode)).toBe(true);
});

// Plater::export_3mf writes the edited presets' full_config_secure into every archive (Plater.cpp:20547), so the
// exports hold what Save Project holds.
test("a sliced file holds the presets chosen after the import and their edits", async ({ page }, info) => {
  test.setTimeout(300_000);
  await openFile(page, `${repositoryRoot}tests/parity/cube10.stl`);
  await choose(page, "mouse", "Process preset", "System presets", "0.12mm Fine @MyKlipper");
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.1");
  await layerHeight.press("Enter");
  await slicePlate(page);
  const sliced = await projectConfig(await pickExport(page, "Export plate sliced file..."));
  expect(sliced.print_settings_id).toBe("0.12mm Fine @MyKlipper");
  expect(sliced.layer_height).toBe("0.1");
  expect(sliced).toEqual(await projectConfig(await downloadProjectFile(page, info.outputPath("saved.3mf"))));
});

test("the exports of an opened project hold the printer chosen over it", async ({ page }, info) => {
  test.setTimeout(300_000);
  await openFile(page, fixture);
  await choose(page, "mouse", "Printer preset", "System presets", "Generic Klipper Printer");
  const generic = await projectConfig(await pickExport(page, "Export Generic 3MF..."));
  await slicePlate(page);
  const sliced = await projectConfig(await pickExport(page, "Export plate sliced file..."));
  const saved = await projectConfig(await downloadProjectFile(page, info.outputPath("saved.3mf")));
  expect(saved.printer_settings_id).toBe("MyKlipper 0.4 nozzle");
  expect(generic).toEqual(saved);
  expect(sliced).toEqual(saved);
});
