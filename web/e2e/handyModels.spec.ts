import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/handy-models/", import.meta.url));
const NEGATIVE = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const SINGLE = "tests/parity/print-object-centering/single.3mf";
const TWO_PLATES = "tests/parity/custom-gcode-overview/two-plates.3mf";
const labels = [
  "Orca Cube",
  "OrcaSliced Combo",
  "Orca Badge",
  "Orca Tolerance Test",
  "3DBenchy",
  "Cali Cat",
  "Autodesk FDM Test",
  "Voron Cube",
  "Stanford Bunny",
  "Orca String Hell",
];

const list = (page: Page) => page.getByTestId("object-list");
const menuNames = (menu: ReturnType<Page["getByRole"]>) =>
  menu
    .getByRole("menuitem")
    .evaluateAll((items) =>
      items.map((item) => (item.querySelector(".menu-label")?.textContent ?? item.textContent ?? "").trim()),
    );

async function openDefaultMenu(page: Page) {
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  return page.getByRole("menu", { name: "Default menu", exact: true });
}

async function openHandySubmenu(page: Page, menu: ReturnType<Page["getByRole"]>) {
  await menu.getByRole("menuitem", { name: "Add Handy models" }).click();
  return page.getByRole("menu", { name: "Add Handy models", exact: true });
}

async function deleteAll(page: Page) {
  await list(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Delete All", exact: true })
    .click();
  await expect(page.getByTestId("object-count")).toHaveText("0");
}

function boundsOf(project: string, name: string) {
  const entries = unzipSync(readFileSync(project));
  const model = Object.entries(entries).find(([file]) => file.endsWith(".model") && file.includes(name));
  if (!model) throw new Error(`no model for ${name}`);
  const vertices = [...strFromU8(model[1]).matchAll(/<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"/g)].map((match) => [
    Number(match[1]),
    Number(match[2]),
    Number(match[3]),
  ]);
  return [0, 1, 2].map((axis) => {
    const values = vertices.map((vertex) => vertex[axis]!);
    return Math.max(...values) - Math.min(...values);
  });
}

function stringHellProject(path: string) {
  const entries = unzipSync(readFileSync(`${repositoryRoot}${TWO_PLATES}`));
  const key = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[key]!)) as Record<string, string>;
  config.only_one_wall_top = "1";
  config.min_width_top_surface = "300%";
  entries[key] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(path, zipSync(entries));
  return path;
}

function savedProcess(path: string) {
  const entries = unzipSync(readFileSync(path));
  return JSON.parse(strFromU8(entries["Metadata/project_settings.config"]!)) as Record<string, string>;
}

test("Add Handy models lists all ten entries in both menus and fetches only the chosen model on click", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const requested: string[] = [];
  page.on("request", (request) => {
    const marker = "/handy_models/";
    if (request.url().includes(marker)) requested.push(decodeURIComponent(request.url().split(marker)[1]!));
  });
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  await deleteAll(page);
  expect(requested).toEqual([]);
  const menu = await openDefaultMenu(page);
  expect(await menuNames(menu)).toEqual(["Add Primitive", "Add Handy models", "Add Models", "Text"]);
  const submenu = await openHandySubmenu(page, menu);
  await expect(submenu.getByRole("menuitem")).toHaveText(labels);
  expect(requested).toEqual([]);
  await submenu.getByRole("menuitem", { name: "Cali Cat", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  expect(requested).toEqual(["calicat.drc"]);
  await expect(list(page)).toContainText("calicat.drc");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByTestId("object-count")).toHaveText("0");

  await list(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  const plate = page.getByRole("menu", { name: "Plate menu", exact: true });
  expect((await menuNames(plate)).slice(-5)).toEqual([
    "Add Primitive",
    "Add Handy models",
    "Add Models",
    "Reload All",
    "Replace all with 3D files...",
  ]);
  const plateSubmenu = await openHandySubmenu(page, plate);
  await expect(plateSubmenu.getByRole("menuitem")).toHaveText(labels);
});

test("Add Handy models failed fetch shows the tool error and changes nothing", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const before = await uiProbe(page);
  await page.route("**/handy_models/calicat.drc", (route) => route.fulfill({ status: 404, body: "" }));
  const menu = await openDefaultMenu(page);
  const submenu = await openHandySubmenu(page, menu);
  await submenu.getByRole("menuitem", { name: "Cali Cat", exact: true }).click();
  await expect(page.getByTestId("tool-error-notice")).toContainText(
    "Loading of a handy model on path calicat.drc has failed.",
  );
  expect(await uiProbe(page)).toEqual(before);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
});

test("Add Handy models 3DBenchy arrives with its name and size", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  await deleteAll(page);
  const submenu = await openHandySubmenu(page, await openDefaultMenu(page));
  await submenu.getByRole("menuitem", { name: "3DBenchy", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(list(page)).toContainText("3DBenchy.drc");
  const saved = `${artifacts}benchy.3mf`;
  await downloadProjectFile(page, saved);
  expect(boundsOf(saved, "3DBenchy.drc").map((value) => Number(value.toFixed(2)))).toEqual([60, 31, 48]);
});

test("Add Handy models Orca Cube loads its two objects and arranges them like the window", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openApp(page);
  await importAppFixture(page, "single.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${SINGLE}`)));
  const submenu = await openHandySubmenu(page, await openDefaultMenu(page));
  await submenu.getByRole("menuitem", { name: "Orca Cube", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects.map(({ name }) => name).sort(), { timeout: 60_000 })
    .toEqual(["OrcaCube_v2.drc", "OrcaPlug_v2.drc", "cube10.stl"]);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const probe = await uiProbe(page);
  const saved = `${artifacts}cube.3mf`;
  await downloadProjectFile(page, saved);
  expect(boundsOf(saved, "OrcaCube_v2.drc").map((value) => Number(value.toFixed(3)))).toEqual([30, 30, 30]);
  expect(boundsOf(saved, "OrcaPlug_v2.drc").map((value) => Number(value.toFixed(3)))).toEqual([21.999, 21.999, 9.798]);
  // Values from the 2.5.5 window opened with tests/parity/print-object-centering/single.3mf.
  const cube = probe.objects.find(({ name }) => name === "OrcaCube_v2.drc")!;
  const plug = probe.objects.find(({ name }) => name === "OrcaPlug_v2.drc")!;
  for (const [actual, expected] of [
    [cube.instances[0].matrix.slice(12, 15), [121.99932, 113.019849, 15]],
    [plug.instances[0].matrix.slice(12, 15), [94.000068, 114.068575, 4.89882565]],
  ] as const)
    actual.forEach((value, index) => expect(value).toBeCloseTo(expected[index]!, 4));
  // Load Files and Arrange are two undo steps: the first restores the loaded, unarranged models.
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  const loaded = await uiProbe(page);
  const loadedCube = loaded.objects.find(({ name }) => name === "OrcaCube_v2.drc")!;
  const loadedPlug = loaded.objects.find(({ name }) => name === "OrcaPlug_v2.drc")!;
  expect(loadedCube.instances[0].matrix.slice(12, 15)).not.toEqual(cube.instances[0].matrix.slice(12, 15));
  expect(loadedPlug.instances[0].matrix.slice(12, 15)).not.toEqual(plug.instances[0].matrix.slice(12, 15));
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.map(({ name }) => name)).toEqual(["cube10.stl"]);
});

test("Add Handy models adds a second model onto an existing plate", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "single.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${SINGLE}`)));
  const submenu = await openHandySubmenu(page, await openDefaultMenu(page));
  await submenu.getByRole("menuitem", { name: "Cali Cat", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects.map(({ name }) => name).sort(), { timeout: 60_000 })
    .toEqual(["calicat.drc", "cube10.stl"]);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect
    .poll(async () => (await uiProbe(page)).objects.map(({ name }) => name).sort())
    .toEqual(["calicat.drc", "cube10.stl"]);
  expect((await uiProbe(page)).plates[0].instances).toHaveLength(2);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.map(({ name }) => name)).toEqual(["cube10.stl"]);
});

test("Orca String Hell asks about min_width_top_surface with Yes and No answers", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const text =
    "This model features text embossment on the top surface. For optimal results, it is advisable to set the 'One Wall Threshold (min_width_top_surface)' to 0 for the 'Only One Wall on Top Surfaces' to work best.\nYes - Change these settings automatically\nNo  - Do not change these settings for me";
  for (const [answer, expected] of [
    ["No", "300%"],
    ["Yes", "0"],
  ] as const) {
    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
    const project = stringHellProject(`${artifacts}${answer}.3mf`);
    await page.getByTestId("project-input").setInputFiles(project);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    const submenu = await openHandySubmenu(page, await openDefaultMenu(page));
    await submenu.getByRole("menuitem", { name: "Orca String Hell", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Suggestion", exact: true });
    await expect(dialog).toContainText(text);
    await dialog.getByRole("button", { name: answer, exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const saved = `${artifacts}${answer}-saved.3mf`;
    await downloadProjectFile(page, saved);
    expect(savedProcess(saved).min_width_top_surface).toBe(expected);
  }
});
