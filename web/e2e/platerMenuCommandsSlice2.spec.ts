import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { action, saveProject, sliceAndExport } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-menu-commands-slice2/", import.meta.url));
const TWO_PLATES = "tests/parity/custom-gcode-overview/two-plates.3mf";
const COMPOUND = "tests/parity/placeholder-max-print-z/compound.3mf";
const TWO_OBJECTS = "tests/parity/planar-cut/align-front-two-objects.3mf";
const TWO_INSTANCES = "tests/parity/planar-cut/clone-two-instance.3mf";
const SAVED_CUT = "tests/parity/export-stl-saved-project/saved-cut.3mf";
const tiltedPrism = "1 0 0 0 0.8660254 -0.5 0 0.5 0.8660254 100 100 0";

const objectList = (page: Page) => page.getByTestId("object-list");
const objectRows = (page: Page) => objectList(page).locator(".object-row[data-object-id]");

async function open(page: Page, fixture: string, path?: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(
      path ? { name: fixture, mimeType: "model/3mf", buffer: Buffer.from(path) } : `${repositoryRoot}${fixture}`,
    );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openPath(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function renameWithDialog(page: Page, name: string) {
  const dialog = page.getByRole("dialog", { name: "Renaming", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox").fill(name);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

async function probe(page: Page) {
  return JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: {
      objects: { id: number; name: string; isCut: boolean; instances: { matrix: number[] }[] }[];
      plates: { name: string; instances: number[][] }[];
    };
  };
}

test("Rename object from the menu, F2 and the list, with undo and illegal-name warning", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, TWO_PLATES);
  const first = objectRows(page).first();
  const original = await first.locator(".object-name").textContent();
  await first.locator(".object-name").click();
  await page.keyboard.press("F2");
  await renameWithDialog(page, "Renamed Object");
  await expect(objectRows(page).first().locator(".object-name")).toHaveText("Renamed Object");
  await page.keyboard.press("Control+z");
  await expect(objectRows(page).first().locator(".object-name")).toHaveText(original!);

  await objectRows(page).first().click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await menu.getByRole("menuitem", { name: "Rename", exact: true }).click();
  await renameWithDialog(page, "bad/name");
  const alert = page.getByRole("alertdialog", { name: "Error", exact: true });
  await expect(alert).toContainText("Invalid name, the following characters are not allowed:");
  await alert.getByRole("button", { name: "OK", exact: true }).click();
  await expect(objectRows(page).first().locator(".object-name")).toHaveText(original!);

  await objectRows(page).first().click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu", exact: true })
    .getByRole("menuitem", { name: "Rename", exact: true })
    .click();
  await expect(page.getByRole("dialog", { name: "Renaming", exact: true })).toBeVisible();
  await page
    .getByRole("dialog", { name: "Renaming", exact: true })
    .getByRole("button", { name: "Cancel", exact: true })
    .click();
});

test("Rename a part from the part menu with the Rename Part undo name", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, COMPOUND);
  const object = objectRows(page).first();
  await object.getByRole("button", { name: "Toggle parts" }).click();
  const part = objectList(page).locator(".object-part").filter({ hasText: "Part 1" });
  await expect(part).toBeVisible();
  await part.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu", exact: true })
    .getByRole("menuitem", { name: "Rename", exact: true })
    .click();
  await renameWithDialog(page, "Custom Part");
  await expect(objectList(page).locator(".object-part").filter({ hasText: "Custom Part" })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(objectList(page).locator(".object-part").filter({ hasText: "Part 1" })).toBeVisible();
});

test("Edit Plate Name in the plate menu and Plate Settings saves plater_name", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await open(page, TWO_PLATES);
  const plate1 = objectList(page).getByRole("treeitem", { name: /^Plate 1\b/ });
  await plate1.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Edit Plate Name", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Edit Plate Name", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox").fill("My Plate");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(objectList(page).getByRole("treeitem", { name: /^Plate 1 \(My Plate\)/ })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(objectList(page).getByRole("treeitem", { name: /^Plate 1\b/ })).not.toContainText("My Plate");

  await plate1.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Edit Plate Name", exact: true })
    .click();
  await page.getByRole("dialog", { name: "Edit Plate Name", exact: true }).getByRole("textbox").fill("Saved Plate");
  await page
    .getByRole("dialog", { name: "Edit Plate Name", exact: true })
    .getByRole("button", { name: "OK", exact: true })
    .click();
  await expect(objectList(page).getByRole("treeitem", { name: /^Plate 1 \(Saved Plate\)/ })).toBeVisible();
  const saved = `${artifacts}plate-name.3mf`;
  await saveProject(page, saved);
  const settings = strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
  expect(settings).toContain('<metadata key="plater_name" value="Saved Plate"/>');

  await objectList(page).getByRole("button", { name: "Customize plate 1" }).click();
  const plateSettings = page.getByRole("dialog", { name: "Plate Settings", exact: true });
  await expect(plateSettings.getByRole("textbox", { name: "Plate name", exact: true })).toHaveValue("Saved Plate");
  await plateSettings.getByRole("textbox", { name: "Plate name", exact: true }).fill("Settings Plate");
  await plateSettings.getByRole("button", { name: "OK", exact: true }).click();
  await expect(objectList(page).getByRole("treeitem", { name: /^Plate 1 \(Settings Plate\)/ })).toBeVisible();
});

test("Order By sorts the current plate by name and flips to descending", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, TWO_OBJECTS);
  for (const [index, name] of [
    [0, "b"],
    [1, "a"],
  ] as const) {
    await objectRows(page).nth(index).locator(".object-name").click();
    await page.keyboard.press("F2");
    await renameWithDialog(page, name);
  }
  const orderBy = async () => {
    await objectList(page)
      .getByRole("treeitem", { name: /^Plate 1\b/ })
      .click({ button: "right" });
    const plate = page.getByRole("menu", { name: "Plate menu", exact: true });
    await plate.getByRole("menuitem", { name: "Order By", exact: true }).click();
    const submenu = page.getByRole("menu", { name: "Order By", exact: true });
    await expect(submenu).toBeVisible();
    await submenu.getByRole("menuitem", { name: "Name", exact: true }).click();
  };
  await orderBy();
  await expect.poll(async () => (await probe(page)).probe.objects.map(({ name }) => name)).toEqual(["a", "b"]);
  await orderBy();
  await expect.poll(async () => (await probe(page)).probe.objects.map(({ name }) => name)).toEqual(["b", "a"]);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await probe(page)).probe.objects.map(({ name }) => name)).toEqual(["a", "b"]);
});

test("Auto Rotate in the plate menu rotates the current plate and undoes as Orient", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const project = `${artifacts}tilted-prism.3mf`;
  writeFileSync(project, prismProject(tiltedPrism));
  await openPath(page, project);
  const before = await probe(page);
  await objectList(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Auto Rotate", exact: true })
    .click();
  await expect
    .poll(async () => (await probe(page)).probe.objects[0].instances[0].matrix)
    .not.toEqual(before.probe.objects[0].instances[0].matrix);
  await page.keyboard.press("Control+z");
  await expect
    .poll(async () => (await probe(page)).probe.objects[0].instances[0].matrix)
    .toEqual(before.probe.objects[0].instances[0].matrix);
});

test("Instance row menu separates the selected copy as an individual object", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, TWO_INSTANCES);
  const object = objectRows(page).first();
  await object.getByRole("button", { name: "Toggle parts" }).click();
  const instance = objectList(page).locator(".object-part").filter({ hasText: "Instance 2" });
  await expect(instance).toBeVisible();
  await instance.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Instance menu", exact: true });
  await expect(menu.getByRole("menuitem")).toHaveText(["Set as An Individual Object"]);
  await menu.getByRole("menuitem", { name: "Set as An Individual Object", exact: true }).click();
  await expect.poll(async () => (await probe(page)).probe.objects.length).toBe(2);
  expect((await probe(page)).probe.objects[0].instances).toHaveLength(1);
  expect((await probe(page)).probe.objects[1].instances).toHaveLength(1);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await probe(page)).probe.objects.length).toBe(1);
  expect((await probe(page)).probe.objects[0].instances).toHaveLength(2);
});

test("Invalidate cut info clears cut identity and removes saved cut information", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await open(page, SAVED_CUT);
  const cutRow = objectRows(page).first();
  await cutRow.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  const item = menu.getByRole("menuitem", { name: "Invalidate cut info", exact: true });
  await expect(item).toBeVisible();
  await item.click();
  await expect.poll(async () => (await probe(page)).probe.objects[0].isCut).toBe(false);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await probe(page)).probe.objects[0].isCut).toBe(true);
  await cutRow.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu", exact: true })
    .getByRole("menuitem", { name: "Invalidate cut info", exact: true })
    .click();
  await expect.poll(async () => (await probe(page)).probe.objects[0].isCut).toBe(false);
  const saved = `${artifacts}invalidated.3mf`;
  await saveProject(page, saved);
  expect(Object.keys(unzipSync(readFileSync(saved)))).not.toContain("Metadata/cut_information.xml");
});

function templateProject(name: string, edit: (config: Record<string, unknown>) => void) {
  const entries = unzipSync(readFileSync(`${repositoryRoot}${TWO_PLATES}`));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.print_compatible_printers = [];
  edit(config);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function renamePlateWithMenu(page: Page, name: string) {
  await objectList(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Edit Plate Name", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Edit Plate Name", exact: true });
  await dialog.getByRole("textbox").fill(name);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(objectList(page).getByRole("treeitem", { name: new RegExp(`^Plate 1 \\(${name}\\)`) })).toBeVisible();
}

test("Plate rename invalidates only templates that use plate_name", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const startTemplate = templateProject("start-template", (config) => {
    config.machine_start_gcode = `${String(config.machine_start_gcode ?? "")}\n; PLATE={plate_name}\n`;
  });
  await openPath(page, startTemplate);
  await sliceAndExport(page, `${artifacts}before.gcode`);
  expect(readFileSync(`${artifacts}before.gcode`, "utf8")).toContain("; PLATE=");
  await renamePlateWithMenu(page, "Renamed Plate");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    action(page, "Export G-code file").click({ timeout: 240_000 }),
  ]);
  await download.saveAs(`${artifacts}after.gcode`);
  expect(readFileSync(`${artifacts}after.gcode`, "utf8")).toContain("; PLATE=Renamed Plate");

  const filenameTemplate = templateProject("filename-template", (config) => {
    config.filename_format = "{plate_name}.gcode";
  });
  await openPath(page, filenameTemplate);
  await sliceAndExport(page, `${artifacts}filename-before.gcode`);
  const baseline = readFileSync(`${artifacts}filename-before.gcode`);
  await renamePlateWithMenu(page, "Filename Plate");
  await expect(page.getByTestId("status")).toContainText("Slice complete");
  const [kept] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await kept.saveAs(`${artifacts}filename-after.gcode`);
  expect(readFileSync(`${artifacts}filename-after.gcode`).equals(baseline)).toBe(true);
});
test("Clone on an instance row clones only that instance", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, TWO_INSTANCES);
  const object = objectRows(page).first();
  await object.getByRole("button", { name: "Toggle parts" }).click();
  const instance = objectList(page).locator(".object-part").filter({ hasText: "Instance 2" });
  await expect(instance).toBeVisible();
  await instance.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(menu.getByRole("menuitem", { name: "Clone", exact: true })).toBeVisible();
  await menu.getByRole("menuitem", { name: "Clone", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Clone", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("checkbox", { name: "Auto arrange plate after cloning:", exact: true }).uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect.poll(async () => (await probe(page)).probe.objects.length).toBe(2);
  expect((await probe(page)).probe.objects[1].instances).toHaveLength(1);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await probe(page)).probe.objects.length).toBe(1);
});
