import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-add-parts/", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

const objectList = (page: Page) => page.getByTestId("object-list");
const menu = (page: Page) => page.getByRole("menu", { name: "Object menu" });

async function openSubmenu(page: Page, name: string) {
  await menu(page).getByRole("menuitem", { name, exact: true }).click();
  return page.getByRole("menu", { name, exact: true });
}

async function addVolume(
  page: Page,
  typeLabel: string,
  shape: string,
  size: [string, string, string] | [string, string],
) {
  await openSubmenu(page, typeLabel);
  await page
    .getByRole("menu", { name: typeLabel, exact: true })
    .getByRole("menuitem", { name: shape, exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: shape, exact: true });
  await expect(dialog).toBeVisible();
  const names = shape === "Cube" ? ["X", "Y", "Z"] : shape === "Sphere" ? ["Diameter"] : ["Diameter", "Height"];
  for (const [index, value] of size.entries())
    await dialog.getByRole("textbox", { name: names[index], exact: true }).fill(value);
  await dialog.getByRole("checkbox", { name: "Don't show again", exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

function prepareSaved(path: string) {
  const entries = unzipSync(readFileSync(path));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.print_compatible_printers = [];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return config;
}

test("parts add, Change Type, refusal, undo/redo and saved slicing match OrcaSlicer", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const objectRow = objectList(page).locator(".object-row[data-object-id]").first();
  await objectRow.locator(".object-name").click();
  await objectRow.click({ button: "right" });
  await expect(menu(page)).toBeVisible();
  for (const label of [
    "Add Part",
    "Add Negative Part",
    "Add Modifier",
    "Add Support Blocker",
    "Add Support Enforcer",
    "Add Precise Seam",
  ])
    await expect(menu(page).getByRole("menuitem", { name: label, exact: true })).toBeVisible();

  await addVolume(page, "Add Part", "Cube", ["8", "9", "10"]);
  await objectRow.getByRole("button", { name: "Toggle parts" }).click();
  const partRows = objectList(page).locator(".object-part");
  await expect(partRows).toHaveCount(2);
  await expect(partRows.filter({ hasText: "Generic-Cube" })).toBeVisible();
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: { objects: { name: string; volumes: { name: string; type: string }[] }[] };
  };
  const added = probe.probe.objects[0].volumes.find((volume) => volume.name === "Generic-Cube");
  expect(added?.type).toBe("ModelPart");

  // Add Negative Part, Modifier and Support Blocker (dialog is off after the first OK).
  for (const [type, shape] of [
    ["Add Negative Part", "Sphere"],
    ["Add Modifier", "Cylinder"],
    ["Add Support Blocker", "Cone"],
  ] as const) {
    await objectRow.click({ button: "right" });
    await openSubmenu(page, type);
    await page
      .getByRole("menu", { name: type, exact: true })
      .getByRole("menuitem", { name: shape, exact: true })
      .click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  }
  await expect(partRows).toHaveCount(5);
  const types = () =>
    shownTab(page)
      .locator(".viewport")
      .getAttribute("data-instances")
      .then((raw) => {
        const state = JSON.parse(raw!) as { probe: { objects: { volumes: { name: string; type: string }[] }[] } };
        return state.probe.objects[0].volumes.map((volume) => volume.type);
      });
  expect(await types()).toEqual(["ModelPart", "ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker"]);

  // Change Type: check marks, type change, undo and redo.
  const addedRow = partRows.filter({ hasText: "Generic-Cube" });
  await addedRow.click({ button: "right" });
  const change = await openSubmenu(page, "Change Type");
  await expect(change.getByRole("menuitemcheckbox", { name: "Part", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await change.getByRole("menuitemcheckbox", { name: "Support Enforcer", exact: true }).click();
  await expect(change).toHaveCount(0);
  await expect
    .poll(types)
    .toEqual(["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer"]);
  await page.keyboard.press("Control+z");
  await expect.poll(types).toEqual(["ModelPart", "ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker"]);
  await page.keyboard.press("Control+Shift+z");
  await expect
    .poll(types)
    .toEqual(["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer"]);

  // A no-op and a refusal keep the redo entry: undo first, then ask the core before snapshotting.
  await page.keyboard.press("Control+z");
  await expect.poll(types).toEqual(["ModelPart", "ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker"]);
  await addedRow.click({ button: "right" });
  const noopChange = await openSubmenu(page, "Change Type");
  await noopChange.getByRole("menuitemcheckbox", { name: "Part", exact: true }).click();
  await expect(noopChange).toHaveCount(0);
  await page.keyboard.press("Control+Shift+z");
  await expect
    .poll(types)
    .toEqual(["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer"]);

  // Change Type of the base part to Negative Part: last solid part refusal.
  const baseRow = partRows.filter({ hasText: "cube10.stl" }).first();
  await baseRow.click({ button: "right" });
  const refused = await openSubmenu(page, "Change Type");
  await refused.getByRole("menuitemcheckbox", { name: "Negative Part", exact: true }).click();
  const alert = page.getByRole("alertdialog", { name: "Change part type", exact: true });
  await expect(alert).toContainText("The type of the last solid object part cannot be changed.");
  await alert.getByRole("button", { name: "OK", exact: true }).click();
  await expect(alert).toHaveCount(0);
  await expect
    .poll(types)
    .toEqual(["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer"]);

  // A refused change keeps the redo entry: undo, select both model parts, refuse, then redo.
  await page.keyboard.press("Control+z");
  await expect.poll(types).toEqual(["ModelPart", "ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker"]);
  const addedRowForRefusal = partRows.filter({ hasText: "Generic-Cube" });
  await baseRow.click();
  await addedRowForRefusal.click({ modifiers: ["Control"] });
  await addedRowForRefusal.click({ button: "right" });
  const refusedAll = await openSubmenu(page, "Change Type");
  await refusedAll.getByRole("menuitemcheckbox", { name: "Negative Part", exact: true }).click();
  await expect(alert).toContainText("The type of the last solid object part cannot be changed.");
  await alert.getByRole("button", { name: "OK", exact: true }).click();
  await expect(alert).toHaveCount(0);
  await page.keyboard.press("Control+Shift+z");
  await expect
    .poll(types)
    .toEqual(["ModelPart", "NegativeVolume", "ParameterModifier", "SupportBlocker", "SupportEnforcer"]);

  // No-op Change Type to the current type makes no undo step.
  await baseRow.click({ button: "right" });
  const same = await openSubmenu(page, "Change Type");
  await same.getByRole("menuitemcheckbox", { name: "Part", exact: true }).click();
  await expect(same).toHaveCount(0);

  const saved = `${artifacts}parts.3mf`;
  await saveProject(page, saved);
  const savedConfig = prepareSaved(saved);
  await page.getByTestId("project-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await objectList(page)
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
          "add Part/Negative/Modifier/Support Blocker",
          "Change Type Support Enforcer + undo/redo",
          "last solid part refusal",
          "no-op Part",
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
