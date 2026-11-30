import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/three-mf-import/`;

async function openBlankSession(page: Page) {
  // Keep installed presets without restoring the default fixture's selected printer.
  await page.addInitScript(
    (config) => localStorage.setItem("ares.config", config),
    JSON.stringify({ ...FIRST_RUN_CONFIG, printer: null }),
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
}

test("blank session opens a normal 3MF project and uses its embedded presets", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await openBlankSession(page);
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  const output = `${artifacts}blank-project.gcode`;
  await download.saveAs(output);
  const gcode = readFileSync(output);
  expect(gcode.toString()).toMatch(/^G1 .*E[\d.]+/m);
  await page.screenshot({ path: `${artifacts}blank-project.png` });
  writeFileSync(
    `${artifacts}blank-project.json`,
    `${JSON.stringify(
      {
        fixture: "tests/parity/arachne/default-prisms.3mf",
        currentPresetsBeforeImport: null,
        printer: "Snapmaker A250 (0.4 nozzle)",
        process: "0.16 Optimal @Snapmaker (0.4 nozzle)",
        bytes: gcode.length,
        sha256: createHash("sha256").update(gcode).digest("hex"),
      },
      null,
      2,
    )}\n`,
  );
});

test("blank session asks for sidebar presets before geometry-only import", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await openBlankSession(page);
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/three-mf-geometry-import/other-absent.3mf`);
  const message = "Import failed: Select a printer, process and filament in the sidebar, then import again.";
  await expect(page.getByTestId("status")).toHaveText(message);
  await expect(page.getByTestId("object-list").getByRole("treeitem")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  // The rejected file is not staged: a normal project can still be imported into this blank session.
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.screenshot({
    path: `${artifacts}blank-geometry-after-project.png`,
  });
  writeFileSync(
    `${artifacts}blank-geometry.json`,
    `${JSON.stringify(
      {
        fixture: "tests/parity/three-mf-geometry-import/other-absent.3mf",
        currentPresetsBeforeImport: null,
        message,
        subsequentProject: "tests/parity/arachne/default-prisms.3mf",
        subsequentObjects: 3,
      },
      null,
      2,
    )}\n`,
  );
});

test("3MF drop cancellation preserves the project and geometry keeps its current presets", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const fixture = "tests/parity/three-mf-geometry-import/bambu-modern-nonempty.3mf";
  const drop = async () => {
    const dataTransfer = await page.evaluateHandle(
      (bytes) => {
        const transfer = new DataTransfer();
        transfer.items.add(
          new File([new Uint8Array(bytes)], "bambu-modern-nonempty.3mf", {
            type: "model/3mf",
          }),
        );
        return transfer;
      },
      Array.from(readFileSync(`${root}${fixture}`)),
    );
    await page.getByTestId("workspace").dispatchEvent("drop", { dataTransfer });
    await dataTransfer.dispose();
  };
  await drop();
  const dialog = page.getByRole("dialog", { name: "Load 3MF" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await drop();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Import geometry only", exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  const output = `${artifacts}project-current-geometry.gcode`;
  await download.saveAs(output);
  const gcode = readFileSync(output);
  expect(gcode.toString()).toMatch(/^; layer_height = 0\.16$/m);
  expect(gcode.toString()).toMatch(/^G1 .*E[\d.]+/m);
  // A later archive failure must not replace the held geometry, its presets or slice.
  await page
    .getByTestId("import-input")
    .setInputFiles(`${root}tests/parity/three-mf-geometry-import/malformed-model.3mf`);
  await dialog.getByRole("button", { name: "Open as project", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Import failed: Loading of a model file failed.");
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
  await expect(page.getByRole("button", { name: /Export G-code/ })).toBeEnabled();
  await page.screenshot({ path: `${artifacts}project-current-geometry.png` });
  writeFileSync(
    `${artifacts}project-current-geometry.json`,
    `${JSON.stringify({ fixture, cancelledProjectObjects: 3, importedObjects: 1, layerHeight: 0.16, bytes: gcode.length, sha256: createHash("sha256").update(gcode).digest("hex"), rejectedArchive: "malformed-model.3mf" }, null, 2)}\n`,
  );
});

test("explicit presets remain editable on held geometry without reopening the archive", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const profiles = [
    {
      type: "machine",
      name: "current-machine",
      from: "user",
      instantiation: "true",
      printer_model: "SyntheticCube",
      printer_variant: "0.4",
      nozzle_diameter: [0.4],
      layer_change_gcode: "G92 E0",
      printable_area: ["0x0", "256x0", "256x256", "0x256"],
    },
    {
      type: "process",
      name: "current-process",
      from: "user",
      instantiation: "true",
      layer_height: "0.27",
    },
    {
      type: "process",
      name: "alternate-process",
      from: "user",
      instantiation: "true",
      layer_height: "0.31",
    },
    {
      type: "filament",
      name: "current-filament",
      from: "user",
      instantiation: "true",
      filament_type: ["PLA"],
      filament_diameter: [1.75],
    },
  ].map((profile) => ({ ...profile, version: "2.5.0.0" }));
  await page.getByTestId("preset-import-input").setInputFiles(
    profiles.map((profile) => ({
      name: `${profile.name}.json`,
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify(profile)),
    })),
  );
  const choose = async (combo: string, name: string) => {
    await page.getByRole("button", { name: combo, exact: true }).click();
    await page.getByRole("listbox", { name: combo, exact: true }).getByRole("option", { name, exact: true }).click();
    await expect(page.getByRole("button", { name: combo, exact: true })).toHaveText(name);
  };
  await choose("Printer preset", "current-machine");
  await choose("Process preset", "current-process");
  await choose("Filament 1 preset", "current-filament");
  await expect(page.getByTestId("preset-slice-blocker")).toHaveCount(0);
  const fixture = "tests/parity/three-mf-geometry-import/other-absent.3mf";
  await page.getByTestId("import-input").setInputFiles(`${root}${fixture}`);
  await page
    .getByRole("dialog", { name: "Load 3MF" })
    .getByRole("button", { name: "Import geometry only", exact: true })
    .click();
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText("current-machine");
  const field = page.getByRole("textbox", {
    name: "layer_height",
    exact: true,
  });
  await expect(field).toHaveValue("0.27");
  await choose("Process preset", "alternate-process");
  await expect(field).toHaveValue("0.31");
  await choose("Process preset", "current-process");
  await expect(field).toHaveValue("0.27");
  await field.fill("0.19");
  await field.press("Enter");
  await expect(field).toHaveValue("0.19");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  const output = `${artifacts}explicit-current-geometry.gcode`;
  await download.saveAs(output);
  const gcode = readFileSync(output);
  expect(gcode.toString()).toMatch(/^; layer_height = 0\.19$/m);
  expect(gcode.toString()).toMatch(/^G1 .*E[\d.]+/m);
  await page.screenshot({ path: `${artifacts}explicit-current-geometry.png` });
  writeFileSync(
    `${artifacts}explicit-current-geometry.json`,
    `${JSON.stringify({ fixture, profiles, importedObjects: 1, displayedLayers: [0.27, 0.31, 0.27], editedLayer: 0.19, bytes: gcode.length, sha256: createHash("sha256").update(gcode).digest("hex") }, null, 2)}\n`,
  );
});

async function chooseImportFile(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Import", exact: true }).hover();
  const [chooser] = await Promise.all([
    page.waitForEvent("filechooser"),
    page
      .getByRole("menu", { name: "Import", exact: true })
      .getByRole("menuitem", { name: "Import 3MF/STL…", exact: true })
      .click(),
  ]);
  await chooser.setFiles(`${root}${path}`);
}

test("File Import opens a project directly on an empty plate", async ({ page }) => {
  await openBlankSession(page);
  await chooseImportFile(page, "tests/parity/arachne/default-prisms.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByRole("dialog", { name: "Load 3MF" })).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
});

test("File Import offers project and geometry on an occupied plate and Cancel preserves selection", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/cube10.stl`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const object = page.getByRole("treeitem").filter({ hasText: "cube10" });
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");

  await chooseImportFile(page, "tests/parity/arachne/default-prisms.3mf");
  const dialog = page.getByRole("dialog", { name: "Load 3MF" });
  await expect(dialog.getByRole("button", { name: "Open as project", exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Import geometry only", exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(object).toHaveAttribute("aria-selected", "true");
});

test("normal import opens a generated configless 3MF with selected presets", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  const profiles = [
    {
      type: "machine",
      name: "current-machine",
      from: "user",
      instantiation: "true",
      printer_model: "SyntheticCube",
      printer_variant: "0.4",
      nozzle_diameter: [0.4],
      layer_change_gcode: "G92 E0",
      printable_area: ["0x0", "256x0", "256x256", "0x256"],
    },
    {
      type: "process",
      name: "current-process",
      from: "user",
      instantiation: "true",
      layer_height: "0.27",
    },
    {
      type: "filament",
      name: "current-filament",
      from: "user",
      instantiation: "true",
      filament_type: ["PLA"],
      filament_diameter: [1.75],
    },
  ].map((profile) => ({ ...profile, version: "2.5.0.0" }));
  await page.getByTestId("preset-import-input").setInputFiles(
    profiles.map((profile) => ({
      name: `${profile.name}.json`,
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify(profile)),
    })),
  );
  const choose = async (combo: string, name: string) => {
    await page.getByRole("button", { name: combo, exact: true }).click();
    await page.getByRole("listbox", { name: combo, exact: true }).getByRole("option", { name, exact: true }).click();
  };
  await choose("Printer preset", "current-machine");
  await choose("Process preset", "current-process");
  await choose("Filament 1 preset", "current-filament");
  const source = unzipSync(readFileSync(`${root}tests/parity/three-mf-geometry-import/other-absent.3mf`));
  const contentTypes = Buffer.from(source["[Content_Types].xml"]).toString("utf8");
  const configless = Buffer.from(
    zipSync({
      "[Content_Types].xml": Buffer.from(
        contentTypes.replace("</Types>", '<Default Extension="png" ContentType="image/png"/></Types>'),
      ),
      "_rels/.rels": source["_rels/.rels"],
      "3D/3dmodel.model": source["3D/3dmodel.model"],
    }),
  );
  await page.getByTestId("import-input").setInputFiles({
    name: "runtime-configless.3mf",
    mimeType: "model/3mf",
    buffer: configless,
  });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText("current-machine");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("current-process");
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText("current-filament");
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
});
