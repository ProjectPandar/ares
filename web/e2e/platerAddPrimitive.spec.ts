import { readFileSync, rmSync, mkdirSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { saveProject, sliceAndExport } from "./colourPaintingProject";
import { comparableGcode, normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";
import { withoutCliGroups } from "./platerExport";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-add-primitive/", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

const primitiveMenu = (page: Page) => page.getByRole("menu", { name: "Add Primitive", exact: true });
const objectList = (page: Page) => page.getByTestId("object-list");

async function openDefaultMenu(page: Page) {
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  return page.getByRole("menu", { name: "Default menu", exact: true });
}

async function openPrimitiveSubmenu(page: Page, name: string) {
  const defaultMenu = await openDefaultMenu(page);
  await defaultMenu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await primitiveMenu(page).getByRole("menuitem", { name, exact: true }).click();
}

async function deletePlateOneObjects(page: Page) {
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem", { name: /^Plate 1\b/ }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu" })
    .getByRole("menuitem", { name: "Delete All", exact: true })
    .click();
}

function prepareSaved(path: string) {
  const entries = unzipSync(readFileSync(path));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.print_compatible_printers = [];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return config;
}

test("Add Primitive adds the six shapes, persists dialog defaults and matches OrcaSlicer slicing", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await deletePlateOneObjects(page);
  await expect(page.getByTestId("object-count")).toHaveText("1");

  // An empty-space right click opens the default menu with Add Primitive; Cancel leaves no change.
  const viewport = shownTab(page).getByTestId("viewport");
  const box = (await viewport.locator("canvas").boundingBox())!;
  const clearSelection = () => page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25);
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  const defaultMenu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(defaultMenu).toBeVisible();
  await defaultMenu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await primitiveMenu(page).getByRole("menuitem", { name: "Cone", exact: true }).click();
  const coneDialog = page.getByRole("dialog", { name: "Cone", exact: true });
  await expect(coneDialog).toBeVisible();
  await coneDialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(coneDialog).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("1");

  // Default menu Add Primitive > Disc: double_to_string defaults keep 0.2.
  await openPrimitiveSubmenu(page, "Disc");
  const discDialog = page.getByRole("dialog", { name: "Disc", exact: true });
  await expect(discDialog).toBeVisible();
  await expect(field(discDialog, "Diameter")).toHaveValue("22");
  await expect(field(discDialog, "Height")).toHaveValue("0.2");
  await discDialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(discDialog).toHaveCount(0);

  // Default menu Add Primitive > Cube: dialog fields, limits, uniform scale and saved default.
  await openPrimitiveSubmenu(page, "Cube");
  const cubeDialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(cubeDialog).toBeVisible();
  const field = (dialog: ReturnType<Page["getByRole"]>, name: string) =>
    dialog.getByRole("textbox", { name, exact: true });
  await expect(field(cubeDialog, "X")).toHaveValue("22");
  await expect(field(cubeDialog, "Y")).toHaveValue("22");
  await expect(field(cubeDialog, "Z")).toHaveValue("22");
  await field(cubeDialog, "X").fill("0");
  await cubeDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(cubeDialog.getByRole("alert")).toHaveText("The size must be greater than zero");
  await field(cubeDialog, "X").fill("nope");
  await cubeDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(cubeDialog.getByRole("alert")).toHaveText("Invalid numeric input.");
  await cubeDialog.getByRole("checkbox", { name: "Uniform scale", exact: true }).check();
  await field(cubeDialog, "X").fill("11");
  await expect(field(cubeDialog, "Y")).toHaveValue("11");
  await expect(field(cubeDialog, "Z")).toHaveValue("11");
  await cubeDialog.getByRole("checkbox", { name: "Uniform scale", exact: true }).uncheck();
  await field(cubeDialog, "Y").fill("12");
  await field(cubeDialog, "Z").fill("13");
  await cubeDialog.getByRole("checkbox", { name: "Save these settings as default", exact: true }).check();
  await cubeDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(cubeDialog).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("Cube");

  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe?: {
      objects: {
        name: string;
        volumes: { name: string; type: string; matrix: number[] }[];
        instances: { matrix: number[] }[];
      }[];
    };
  };
  const cube = probe.probe?.objects.find((object) => object.name === "Cube");
  expect(cube?.volumes[0].name).toBe("Cube");
  expect(cube?.volumes[0].type).toBe("ModelPart");
  expect(cube?.volumes[0].matrix).toEqual([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  expect(cube?.instances[0].matrix.slice(12, 15)).toEqual([110, 110, 6.5]);

  // Cylinder dialog keeps its defaults and adds a smaller shape next to the cube.
  await clearSelection();
  await openPrimitiveSubmenu(page, "Cylinder");
  const cylinderDialog = page.getByRole("dialog", { name: "Cylinder", exact: true });
  await expect(cylinderDialog).toBeVisible();
  await expect(field(cylinderDialog, "Diameter")).toHaveValue("22");
  await expect(field(cylinderDialog, "Height")).toHaveValue("22");
  await field(cylinderDialog, "Diameter").fill("4");
  await field(cylinderDialog, "Height").fill("4");
  await cylinderDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(cylinderDialog).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("3");

  // Sphere dialog: "Save these settings as default" and "Don't show again" persist.
  await clearSelection();
  await openPrimitiveSubmenu(page, "Sphere");
  const sphereDialog = page.getByRole("dialog", { name: "Sphere", exact: true });
  await expect(sphereDialog).toBeVisible();
  await expect(field(sphereDialog, "Diameter")).toHaveValue("22");
  await field(sphereDialog, "Diameter").fill("6");
  await sphereDialog.getByRole("checkbox", { name: "Save these settings as default", exact: true }).check();
  await sphereDialog.getByRole("checkbox", { name: "Don't show again", exact: true }).check();
  await sphereDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(sphereDialog).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("4");
  const config = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!));
  expect(config.enablePrimitiveSizeDialog).toBe(false);
  expect(config.primitiveSize.Cube).toBe("11 12 13");
  expect(config.primitiveSize.Sphere).toBe("6");

  // The hidden dialog adds another sphere at its saved default size.
  await clearSelection();
  await openPrimitiveSubmenu(page, "Sphere");
  await expect(page.getByRole("dialog", { name: "Sphere", exact: true })).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByTestId("object-list")).toContainText("Sphere");
  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await page.keyboard.press("Control+Shift+z");
  await expect(page.getByTestId("object-count")).toHaveText("5");

  // The overlapping shapes share the bed centre; keep one object on plate 1 for a clean slice.
  for (const name of ["Cylinder", "Sphere", "Sphere"]) {
    await objectList(page)
      .locator(".object-row[data-object-id]")
      .filter({ hasText: name })
      .first()
      .click({ button: "right" });
    await page
      .getByRole("menu", { name: "Object menu" })
      .getByRole("menuitem", { name: "Delete", exact: true })
      .click();
  }
  await expect(page.getByTestId("object-count")).toHaveText("2");

  // Save, reopen in the browser and slice plate 1 like OrcaSlicer.
  const saved = `${artifacts}primitives.3mf`;
  await saveProject(page, saved);
  const savedConfig = prepareSaved(saved);
  await page.getByTestId("project-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-list")).toContainText("Cube");
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .locator(".object-name")
    .click();
  const gcodePath = `${artifacts}browser.gcode`;
  await sliceAndExport(page, gcodePath);
  const gcode = readFileSync(gcodePath, "utf8");
  const browser = comparableGcode(normalize(gcode, "Ares").replaceAll(`(${basename(saved)})`, ""));
  const legs = {
    official: orcaPlate(saved, 1, "official"),
    seeded: orcaPlate(saved, 1, "seeded"),
  };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null
        ? "skipped"
        : comparableGcode(withoutCliGroups(native, { full_fff_config: JSON.stringify(savedConfig) })) === browser
          ? "PASS"
          : "FAIL",
    ]),
  );
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify(
      {
        fixture: FIXTURE,
        edits: [
          "default menu Add Primitive Cone cancel",
          "default menu Add Primitive Cube 11 12 13 saved default",
          "Cylinder small size",
          "Sphere saved default and Don't show again",
          "hidden Sphere dialog reuses saved default",
          "undo/redo",
        ],
        oracle: "OrcaSlicer --slice 1 of the reopened saved project (official and seed-replay legs)",
        evidence: "ordered_bytes_generator_only",
        results,
      },
      null,
      2,
    )}\n`,
  );
  for (const [leg, outcome] of Object.entries(results))
    expect(outcome, `browser plate 1 vs ${leg} OrcaSlicer`).not.toBe("FAIL");
});
