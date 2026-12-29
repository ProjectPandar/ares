import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { saveProject, sliceAndExport } from "./colourPaintingProject";
import { comparableGcode as comparable, normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";
import { withoutCliGroups } from "./platerExport";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-model-files/", import.meta.url));
const FIXTURE = "tests/parity/mm-flush-into-infill-labels/project.3mf";
const objectList = (page: Page) => page.getByTestId("object-list");
const viewport = (page: Page) => shownTab(page).locator(".viewport");
function prepareSaved(path: string) {
  const entries = unzipSync(readFileSync(path));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.print_compatible_printers = [];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return config;
}

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function deletePlateOneObjects(page: Page) {
  await objectList(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu" })
    .getByRole("menuitem", { name: "Delete All", exact: true })
    .click();
}

async function oracleCompare(page: Page, saved: string, config: Record<string, unknown>, label: string) {
  const gcodePath = `${artifacts}${label}.gcode`;
  await sliceAndExport(page, gcodePath);
  const browser = comparable(normalize(readFileSync(gcodePath, "utf8"), "Ares").replaceAll(`(${basename(saved)})`, ""));
  const legs = {
    official: orcaPlate(saved, 1, "official"),
    seeded: orcaPlate(saved, 1, "seeded"),
  };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null
        ? "skipped"
        : comparable(withoutCliGroups(native, { full_fff_config: JSON.stringify(config) })) === browser
          ? "PASS"
          : "FAIL",
    ]),
  );
  writeFileSync(`${artifacts}${label}-result.json`, `${JSON.stringify({ results }, null, 2)}\n`);
  for (const [leg, outcome] of Object.entries(results))
    expect(outcome, `${label} plate 1 vs ${leg} OrcaSlicer`).not.toBe("FAIL");
}

test("Add Models appends a model file and Load adds a part file, with save/reopen and slicing", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openProject(page);
  await deletePlateOneObjects(page);
  await expect(page.getByTestId("object-count")).toHaveText("0");

  // Default menu Add Models adds the file to the open project (empty plate -> bed centre).
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  const [picker] = await Promise.all([
    page.waitForEvent("filechooser"),
    page
      .getByRole("menu", { name: "Default menu", exact: true })
      .getByRole("menuitem", { name: "Add Models", exact: true })
      .click(),
  ]);
  await picker.setFiles(`${repositoryRoot}tests/parity/cube10.stl`);
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(objectList(page)).toContainText("cube10.stl");
  const addedProbe = JSON.parse((await viewport(page).getAttribute("data-instances"))!) as {
    probe: { objects: { name: string; instances: { matrix: number[] }[] }[] };
  };
  const added = addedProbe.probe.objects.filter(({ name }) => name === "cube10.stl").at(-1);
  expect(added?.instances[0].matrix[12]).toBeCloseTo(128, 6);
  expect(added?.instances[0].matrix[13]).toBeCloseTo(128, 6);
  expect(added?.instances[0].matrix[14]).toBeCloseTo(5, 6);

  // Plate menu Add Models appends another copy and selects the clicked plate.
  const [secondPicker] = await Promise.all([
    page.waitForEvent("filechooser"),
    objectList(page)
      .getByRole("treeitem", { name: /^Plate 1\b/ })
      .click({ button: "right" })
      .then(() =>
        page
          .getByRole("menu", { name: "Plate menu", exact: true })
          .getByRole("menuitem", { name: "Add Models", exact: true })
          .click(),
      ),
  ]);
  await secondPicker.setFiles(`${repositoryRoot}tests/parity/cube08.stl`);
  const unitDialog = page.getByRole("dialog", { name: "Object too small", exact: true });
  await expect(unitDialog).toBeVisible();
  await unitDialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("2");
  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("object-count")).toHaveText("1");

  const saved = `${artifacts}added-model.3mf`;
  await saveProject(page, saved);
  const config = prepareSaved(saved);
  await page.getByTestId("project-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await objectList(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .locator(".object-name")
    .click();
  await oracleCompare(page, saved, config, "add-model");

  // Object menu Add Negative Part > Load... adds the file as a negative volume.
  await openProject(page);
  const row = objectList(page).locator(".object-row[data-object-id]").first();
  await row.click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Add Negative Part", exact: true })
    .click();
  const submenu = page.getByRole("menu", { name: "Add Negative Part", exact: true });
  const [loadPicker] = await Promise.all([
    page.waitForEvent("filechooser"),
    submenu.getByRole("menuitem", { name: "Load...", exact: true }).click(),
  ]);
  await loadPicker.setFiles(`${repositoryRoot}tests/parity/cube08.stl`);
  const volumeType = async () => {
    const partProbe = JSON.parse((await viewport(page).getAttribute("data-instances"))!) as {
      probe: { objects: { volumes: { name: string; type: string }[] }[] };
    };
    return partProbe.probe.objects[0].volumes.find(({ name }) => name === "cube08.stl")?.type;
  };
  await expect.poll(volumeType).toBe("NegativeVolume");
  await row.getByRole("button", { name: "Toggle parts" }).click();
  await expect(objectList(page).locator(".object-part").filter({ hasText: "cube08.stl" })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect.poll(volumeType).toBeUndefined();
  await page.keyboard.press("Control+Shift+z");
  await expect.poll(volumeType).toBe("NegativeVolume");
  const savedParts = `${artifacts}loaded-part.3mf`;
  await saveProject(page, savedParts);
  const partsModel = strFromU8(unzipSync(readFileSync(savedParts))["Metadata/model_settings.config"]);
  expect(partsModel).toContain('<metadata key="source_file" value="cube08.stl"/>');
  expect(partsModel).toContain('<metadata key="source_object_id" value="0"/>');
  expect(partsModel).toContain('<metadata key="source_volume_id" value="1"/>');
  const partsConfig = prepareSaved(savedParts);
  await page.getByTestId("project-input").setInputFiles(savedParts);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await objectList(page)
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .locator(".object-name")
    .click();
  await oracleCompare(page, savedParts, partsConfig, "loaded-part");
});
