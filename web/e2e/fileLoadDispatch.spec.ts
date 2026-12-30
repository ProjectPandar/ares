import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${root}tests/parity/three-mf-geometry-import/bambu-modern-nonempty.3mf`;
const PRISMS = `${root}tests/parity/arachne/default-prisms.3mf`;
const STL = `${root}tests/parity/cube10.stl`;
const STEP_A = `${root}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;
const STEP_B = `${root}crates/ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step`;

function hugeStl(size: number) {
  const vertices = [
    [0, 0, 0],
    [size, 0, 0],
    [size, size, 0],
    [0, size, 0],
    [0, 0, size],
    [size, 0, size],
    [size, size, size],
    [0, size, size],
  ];
  const triangles = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
  ];
  const bytes = Buffer.alloc(84 + triangles.length * 50);
  triangles.forEach((triangle, index) => {
    let offset = 84 + index * 50 + 12;
    for (const vertex of triangle) {
      for (const value of vertices[vertex]) {
        bytes.writeFloatLE(value, offset);
        offset += 4;
      }
    }
  });
  bytes.writeUInt32LE(triangles.length, 80);
  return bytes;
}

function scaledStl(name: string, factor: number) {
  const bytes = Buffer.from(readFileSync(STL));
  for (let facet = 84; facet < bytes.length; facet += 50) {
    for (let vertex = facet + 12; vertex < facet + 48; vertex += 12) {
      for (let axis = 0; axis < 3; axis++) {
        const at = vertex + axis * 4;
        bytes.writeFloatLE(bytes.readFloatLE(at) * factor, at);
      }
    }
  }
  return { name, bytes };
}

const fileOf = (path: string, name: string) => ({ name, buffer: readFileSync(path), mimeType: "model/stl" });

const dropFiles = async (page: Page, files: { name: string; bytes: Buffer }[]) => {
  const payload = files.map(({ name, bytes }) => ({ name, data: bytes.toString("base64") }));
  const transfer = await page.evaluateHandle((entries) => {
    const data = new DataTransfer();
    for (const { name, data: base64 } of entries) {
      data.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], name));
    }
    return data;
  }, payload);
  await page.getByTestId("workspace").dispatchEvent("drop", { dataTransfer: transfer });
};

const dialog = (page: Page) => page.getByRole("dialog", { name: "Drop project file" });
const instances = async (page: Page) =>
  JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { name: string; instances: { matrix: number[] }[] }[];
  };

test("Drop project file defaults to geometry and adds to the open project", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  const drop = dialog(page);
  await expect(drop).toBeVisible();
  await expect(drop.getByRole("radio", { name: "Import geometry only", exact: true })).toBeChecked();
  await expect(drop.getByRole("radio", { name: "Open as project", exact: true })).not.toBeChecked();
  await drop.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");
});

test("Drop project file Open as project replaces a changed project after the close question", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  const drop = dialog(page);
  await drop.getByRole("radio", { name: "Open as project", exact: true }).check();
  await drop.getByRole("button", { name: "OK", exact: true }).click();
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
});

test("File Import named models and several dropped models add to the open project", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");

  const cube = readFileSync(STL);
  await dropFiles(page, [
    { name: "a.stl", bytes: cube },
    { name: "b.stl", bytes: cube },
  ]);
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");
});

test("Object too large asks before a geometry add and scales only on Yes", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const huge = hugeStl(3000);
  await page.getByTestId("import-input").setInputFiles({ name: "huge.stl", mimeType: "model/stl", buffer: huge });
  const large = page.getByRole("dialog", { name: "Object too large" });
  await expect(large).toBeVisible();
  await large.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const kept = await instances(page);
  const keptHuge = kept.objects.find(({ name }) => name.includes("huge.stl"))!;
  expect(keptHuge.instances[0].matrix[0]).toBeCloseTo(1, 3);

  await page.getByTestId("import-input").setInputFiles({ name: "huge.stl", mimeType: "model/stl", buffer: huge });
  await expect(large).toBeVisible();
  await large.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const scaled = await instances(page);
  const scaledHuge = scaled.objects.filter(({ name }) => name.includes("huge.stl")).at(-1)!;
  expect(scaledHuge.instances[0].matrix[0]).toBeLessThan(0.5);
});

test("Cancel in Drop project file still adds the other files and mixed other models load once", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  const openPrisms = async (target: Page) => {
    await target.goto("/");
    await expect(target.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
    await target.getByTestId("import-input").setInputFiles(PRISMS);
    await expect(target.getByTestId("status")).toHaveText("Ready to slice");
    await expect(target.getByTestId("object-count")).toHaveText("3");
  };
  const cube = readFileSync(STL);
  await openPrisms(page);
  await dropFiles(page, [
    { name: "p.3mf", bytes: readFileSync(PROJECT) },
    { name: "base.stl", bytes: cube },
    { name: "upper.stl", bytes: cube },
  ]);
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByRole("dialog", { name: "An object with multiple parts was detected" })).toHaveCount(0);
  const dropped = (await instances(page)).objects.filter(({ name }) => name === "base.stl" || name === "upper.stl");
  expect(dropped.map(({ name }) => name).sort()).toEqual(["base.stl", "upper.stl"]);

  const second = await context.newPage();
  await openPrisms(second);
  await second.getByTestId("import-input").setInputFiles([
    { name: "base.stl", buffer: cube, mimeType: "model/stl" },
    { name: "upper.stl", buffer: cube, mimeType: "model/stl" },
  ]);
  const question = second.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(second.getByTestId("status")).toHaveText("Ready to slice");
  await expect(second.getByTestId("object-count")).toHaveText("5");
  const imported = (await instances(second)).objects.filter(({ name }) => name === "base.stl" || name === "upper.stl");
  expect(imported).toEqual(dropped);
});

test("the questions follow file order and closing the multi-file question still adds the objects", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const small = scaledStl("small.stl", 0.1);
  await page.getByTestId("import-input").setInputFiles([
    { name: small.name, buffer: small.bytes, mimeType: "model/stl" },
    { name: "upper.stl", buffer: readFileSync(STL), mimeType: "model/stl" },
  ]);
  const unit = page.getByRole("dialog", { name: "Object too small", exact: true });
  await expect(unit).toBeVisible();
  await unit.getByRole("button", { name: "No", exact: true }).click();
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(multiple).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByTestId("object-list")).toContainText("small.stl");
  await expect(page.getByTestId("object-list")).toContainText("upper.stl");
});

test("a file that cannot be read reports its error and the rest of the batch still loads", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByTestId("import-input").setInputFiles([
    { name: "broken.stl", buffer: Buffer.from("not an STL"), mimeType: "model/stl" },
    { name: "good.stl", buffer: readFileSync(STL), mimeType: "model/stl" },
  ]);
  await expect(page.getByTestId("status")).toContainText("Import failed");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await expect(page.getByTestId("object-list")).toContainText("good.stl");
});

test("STEP files in a batch ask their own dialog, await it, and Cancel leaves only that file out", async ({ page }) => {
  test.setTimeout(180_000);
  const openPrisms = async () => {
    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
    await page.getByTestId("import-input").setInputFiles(PRISMS);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice");
    await expect(page.getByTestId("object-count")).toHaveText("3");
  };
  const stepDialog = page.getByRole("dialog", { name: "STEP file import parameters", exact: true });
  const okStep = async (next?: string) => {
    await expect(stepDialog).toBeVisible();
    await expect(stepDialog.getByRole("button", { name: "OK", exact: true })).toBeEnabled({ timeout: 30_000 });
    await stepDialog.getByRole("button", { name: "OK", exact: true }).click();
    if (next) await expect(stepDialog).toHaveAttribute("data-step-file", next);
    else await expect(stepDialog).toHaveCount(0);
  };
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });

  await openPrisms();
  await page
    .getByTestId("import-input")
    .setInputFiles([{ name: "a.stl", buffer: readFileSync(STL), mimeType: "model/stl" }, fileOf(STEP_A, "box.step")]);
  await okStep();
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByTestId("object-list")).toContainText("box.step");

  await openPrisms();
  await page
    .getByTestId("import-input")
    .setInputFiles([{ name: "a.stl", buffer: readFileSync(STL), mimeType: "model/stl" }, fileOf(STEP_A, "box.step")]);
  await expect(stepDialog).toBeVisible();
  await stepDialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(stepDialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await expect(page.getByTestId("object-list")).toContainText("a.stl");

  await openPrisms();
  await page
    .getByTestId("import-input")
    .setInputFiles([
      { name: "p.3mf", buffer: readFileSync(PROJECT), mimeType: "model/3mf" },
      fileOf(STEP_A, "box.step"),
      fileOf(STEP_B, "cone.step"),
    ]);
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await okStep("cone.step");
  await okStep();
  await expect(multiple).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByTestId("object-list")).toContainText("box.step");
  await expect(page.getByTestId("object-list")).toContainText("cone.step");

  await page.evaluate(() => localStorage.clear());
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles([{ name: "a.stl", buffer: readFileSync(STL), mimeType: "model/stl" }, fileOf(STEP_A, "box.step")]);
  await okStep();
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("2");
  await expect(page.getByTestId("object-list")).toContainText("box.step");
});

test("dropped files use plain byte order and only Import of non-3MF files names an unnamed project", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const cube = readFileSync(STL);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await dropFiles(page, [
    { name: "a.stl", bytes: cube },
    { name: "B.stl", bytes: cube },
  ]);
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const names = (await page.getByTestId("object-list").getByRole("treeitem").allTextContents()).slice(1);
  expect(names).toEqual(["B.stl", "a.stl"]);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await expect(saveAs.getByRole("textbox", { name: "Project name" })).toHaveValue("Untitled");
  await saveAs.getByRole("button", { name: "Cancel", exact: true }).click();

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.locator(".titlebar-title")).toHaveText("*cube10 - Ares");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  await expect(saveAs.getByRole("textbox", { name: "Project name" })).toHaveValue("cube10");
  await saveAs.getByRole("button", { name: "Cancel", exact: true }).click();
});

test("Import of a mixed batch names no project even when the project file is cancelled", async ({ page }) => {
  test.setTimeout(120_000);
  const cube = readFileSync(STL);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await dropFiles(page, [{ name: "existing.stl", bytes: cube }]);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles([
    { name: "p.3mf", buffer: readFileSync(PROJECT), mimeType: "model/3mf" },
    { name: "a.stl", buffer: cube, mimeType: "model/stl" },
  ]);
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("2");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await expect(saveAs.getByRole("textbox", { name: "Project name" })).toHaveValue("Untitled");
  await saveAs.getByRole("button", { name: "Cancel", exact: true }).click();
});

test("a model picked while the stored presets are still being selected waits for them", async ({ page }) => {
  const printer = "Bambu Lab H2C 0.4 nozzle";
  // The stored filament is no longer among the profiles, so the start replaces it (PresetBundle.cpp:8650-8673).
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab H2C": ["0.4"] } },
    installedFilaments: [],
    printer,
    printers: {
      [printer]: { filaments: ["Bambu PLA Basic @BBL H2C 0.4 nozzle"], process: "0.20mm Standard @BBL H2C" },
    },
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute("title", printer, {
    timeout: 60_000,
  });
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu PLA Basic @BBL H2C",
  );
});
