import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { saveProject, sliceAndExport } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { orcaSavedPlate } from "./platerOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-menu-commands/", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

const objectList = (page: Page) => page.getByTestId("object-list");
const plateRow = (page: Page, id: number) =>
  objectList(page).getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
const objectRows = (page: Page) => objectList(page).locator(".object-row[data-object-id]");

async function open(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function editMenu(page: Page, name: string) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Edit", exact: true });
  await expect(menu).toBeVisible();
  return menu.getByRole("menuitem", { name, exact: true });
}

// The list is a wxDataViewCtrl with wxDV_MULTIPLE (GUI_ObjectList.cpp:116).
test("A plain click on a selected object row selects that object alone; Ctrl+click toggles it", async ({ page }) => {
  await open(page);
  const first = objectRows(page).nth(0);
  const second = objectRows(page).nth(1);
  await first.click();
  await second.click({ modifiers: ["Control"] });
  await expect(first).toHaveAttribute("aria-selected", "true");
  await expect(second).toHaveAttribute("aria-selected", "true");

  await first.click();
  await expect(first).toHaveAttribute("aria-selected", "true");
  await expect(second).toHaveAttribute("aria-selected", "false");
  await first.click();
  await expect(first).toHaveAttribute("aria-selected", "true");

  await first.click({ modifiers: ["Control"] });
  await expect(first).toHaveAttribute("aria-selected", "false");
});

test("Select All, Select All Plates and Deselect All follow the Edit menu, plate menu and keys", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  await expect(objectRows(page)).toHaveCount(2);
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const edit = page.getByRole("menu", { name: "Edit", exact: true });
  await expect(edit).toBeVisible();
  await expect(edit.getByRole("menuitem", { name: "Select All", exact: true })).toBeEnabled();
  await expect(edit.getByRole("menuitem", { name: "Deselect All", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");

  await plateRow(page, 1).click({ button: "right" });
  const plate = page.getByRole("menu", { name: "Plate menu", exact: true });
  await expect(plate).toBeVisible();
  await expect(plate.getByRole("menuitem", { name: "Select All", exact: true })).toBeEnabled();
  await expect(plate.getByRole("menuitem", { name: "Select All Plates", exact: true })).toBeEnabled();
  await plate.getByRole("menuitem", { name: "Select All", exact: true }).click();
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "false");

  await (await editMenu(page, "Deselect All")).click();
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "false");

  await page.keyboard.press("Control+a");
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "false");
  await page.keyboard.press("Control+Shift+a");
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "false");

  await plateRow(page, 2).click();
  await expect(plateRow(page, 2)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Control+a");
  await expect(objectRows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await expect(objectRows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await (await editMenu(page, "Deselect All")).click();
});

test("Duplicate Current Plate copies the plate, shifts it and saves a matching project", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await open(page);
  const before = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: {
      objects: { id: number; name: string; instances: { matrix: number[] }[] }[];
      plates: { origin: number[]; instances: number[][] }[];
    };
  };
  const duplicate = await editMenu(page, "Duplicate Current Plate");
  await expect(duplicate).toBeEnabled();
  await duplicate.click();
  await expect(plateRow(page, 3)).toBeVisible();
  await expect(plateRow(page, 1)).toHaveAttribute("aria-selected", "true");
  const after = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: {
      objects: { id: number; name: string; instances: { matrix: number[] }[] }[];
      plates: { origin: number[]; instances: number[][] }[];
    };
  };
  expect(after.probe.plates).toHaveLength(3);
  expect(after.probe.plates[2].instances).toHaveLength(1);
  const originalIds = new Set(before.probe.objects.map(({ id }) => id));
  const [cloneId] = after.probe.plates[2].instances[0];
  expect(originalIds.has(cloneId)).toBe(false);
  const clone = after.probe.objects.find(({ id }) => id === cloneId)!;
  const source = before.probe.objects[0];
  expect(clone.name).toBe(source.name);
  const offset = [0, 1].map((axis) => after.probe.plates[2].origin[axis] - before.probe.plates[0].origin[axis]);
  expect(clone.instances[0].matrix[12]).toBeCloseTo(source.instances[0].matrix[12] + offset[0], 4);
  expect(clone.instances[0].matrix[13]).toBeCloseTo(source.instances[0].matrix[13] + offset[1], 4);

  const saved = `${artifacts}duplicate.3mf`;
  await saveProject(page, saved);
  const entries = unzipSync(readFileSync(saved));
  const model = strFromU8(entries["3D/3dmodel.model"]);
  expect(model.match(/<item /g)).toHaveLength(3);
  expect(strFromU8(entries["Metadata/model_settings.config"]).match(/<plate>/g)).toHaveLength(3);
  await page.getByTestId("project-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await plateRow(page, 3).click();
  const gcodePath = `${artifacts}browser.gcode`;
  await sliceAndExport(page, gcodePath);
  const browser = normalize(readFileSync(gcodePath, "utf8"), "Ares").replaceAll(`(${basename(saved)})`, "");
  const legs = { official: orcaSavedPlate(saved, 3, "official"), seeded: orcaSavedPlate(saved, 3, "seeded") };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null ? "skipped" : native === browser ? "PASS" : "FAIL",
    ]),
  );
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture: FIXTURE, edit: "Duplicate Current Plate", results }, null, 2)}\n`,
  );
  for (const [leg, outcome] of Object.entries(results))
    expect(outcome, `browser plate 3 vs ${leg} OrcaSlicer`).not.toBe("FAIL");
});
