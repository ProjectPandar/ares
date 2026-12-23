import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { aboutZ, guiExport, matrix, orcaPlate, probedTowers } from "./platerOracle";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-coordinates/", import.meta.url));
// Ender-3 (220 mm bed): cube10 object 2 at the bed centre (110, 110), its centre at z 5.
const CUBE = "tests/parity/orca_cli_ender3.3mf";
// One 10 mm cube object (id 2) with copies at (90, 110, 5) and (130, 110, 5).
const COPIES = "tests/parity/plater-scale/two-instances.3mf";
const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));

type Axis = "X" | "Y" | "Z";
const field = (page: Page, group: string, axis: Axis) =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });
const coordinates = (page: Page) => page.getByRole("combobox", { name: "Coordinate system" });

async function setField(page: Page, group: string, axis: Axis, value: string) {
  await field(page, group, axis).fill(value);
  await field(page, group, axis).press("Enter");
}

async function expectFields(page: Page, group: string, values: readonly [string, string, string]) {
  for (const [index, axis] of (["X", "Y", "Z"] as const).entries())
    await expect(field(page, group, axis)).toHaveValue(values[index]);
}

/** Expects the drawn copies' matrices, column by column. */
async function expectCopies(page: Page, expected: readonly number[][]) {
  const distance = async () => {
    const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
      objects: { instances: { matrix: number[] }[] }[];
    };
    const copies = probe.objects[0].instances.map((instance) => instance.matrix);
    expect(copies).toHaveLength(expected.length);
    return Math.max(...copies.flatMap((copy, i) => copy.map((value, j) => Math.abs(value - expected[i][j]))));
  };
  await expect.poll(distance).toBeLessThan(1e-9);
}

/** `split-disconnected.3mf` split into three parts, as `platerPartsAlignUi.spec.ts` builds it. */
function partsFixture(): Buffer {
  const entries = unzipSync(readFileSync(`${PLANAR}split-disconnected.3mf`));
  const name = "3D/Objects/cut-prism.stl_1.model";
  const offsets: [number, number, number][] = [
    [0, 0, 0],
    [-5, 20, 8],
    [10, 40, 4],
  ];
  let vertex = 0;
  const lines = strFromU8(entries[name])
    .split("\n")
    .map((line) => {
      if (!line.trimStart().startsWith("<vertex ")) return line;
      const offset = offsets[Math.floor(vertex / 8)];
      if (!offset) throw new Error("split-disconnected fixture has more than 24 vertices");
      vertex += 1;
      return line.replace(/ (x|y|z)="([^"]+)"/g, (_, axis: string, value: string) => {
        const index = axis === "x" ? 0 : axis === "y" ? 1 : 2;
        return ` ${axis}="${Number(value) + offset[index]}"`;
      });
    });
  if (vertex !== 24) throw new Error(`expected 24 vertices, found ${vertex}`);
  entries[name] = strToU8(lines.join("\n"));
  return Buffer.from(zipSync(entries));
}

test("the World/Object selector moves and scales a turned copy in its own axes, reset scale is one undo step, and slices like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const project = `${artifacts}cube.3mf`;
  copyFileSync(`${repositoryRoot}${CUBE}`, project);

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await expect(coordinates(page)).toHaveValue("world");
  expect(await coordinates(page).locator("option").allTextContents()).toEqual(["World", "Object"]);
  await expect(page.getByTestId("rotate-coordinates")).toHaveText("World");

  // Turn the cube 45 degrees about Z; Position is world.
  await setField(page, "Rotate (relative)", "Z", "45");
  await expectFields(page, "Position", ["110.00", "110.00", "5.00"]);

  // Object coordinates show Relative zeros, and the object's own Size is 10 x 10 x 10.
  await coordinates(page).selectOption("object");
  await expect(coordinates(page)).toHaveValue("object");
  await expectFields(page, "Relative", ["0.00", "0.00", "0.00"]);
  await expect(page.getByRole("textbox", { name: "Position X", exact: true })).toHaveCount(0);
  await expectFields(page, "Size", ["10.00", "10.00", "10.00"]);
  await expectFields(page, "Scale", ["100.00", "100.00", "100.00"]);

  // N1: Object Position X 10 moves along Rz45 * (10, 0, 0) = (7.0710678, 7.0710678, 0).
  const moved: [number, number, number] = [110 + 10 * Math.SQRT1_2, 110 + 10 * Math.SQRT1_2, 5];
  await setField(page, "Relative", "X", "10");
  await expectFields(page, "Relative", ["0.00", "0.00", "0.00"]);
  await expectCopies(page, [matrix([aboutZ(45)], moved)]);
  await coordinates(page).selectOption("world");
  await expectFields(page, "Position", ["117.07", "117.07", "5.00"]);

  // N3: Object Size X 12 mm (uniform off) scales the turned cube along its own X axis.
  await coordinates(page).selectOption("object");
  await expectFields(page, "Size", ["10.00", "10.00", "10.00"]);
  await page.getByRole("checkbox", { name: "Uniform scale" }).uncheck();
  await setField(page, "Size", "X", "12");
  await expectFields(page, "Size", ["12.00", "10.00", "10.00"]);
  await expectFields(page, "Scale", ["120.00", "100.00", "100.00"]);
  const diag = (sx: number, sy: number, sz: number) => [
    [sx, 0, 0],
    [0, sy, 0],
    [0, 0, sz],
  ];
  await expectCopies(page, [matrix([diag(1.2, 1, 1), aboutZ(45)], moved)]);

  // A scaled and turned object scales further on its own axes: Size Y 12 gives 1.2 x 1.2 x 1.
  await setField(page, "Size", "Y", "12");
  await expectFields(page, "Scale", ["120.00", "120.00", "100.00"]);
  await expectCopies(page, [matrix([diag(1.2, 1.2, 1), aboutZ(45)], moved)]);

  // reset_scale_value is one snapshot: one undo restores both axes, one redo removes them again.
  await page.getByRole("button", { name: "Reset scale" }).click();
  await expectFields(page, "Size", ["10.00", "10.00", "10.00"]);
  await expectFields(page, "Scale", ["100.00", "100.00", "100.00"]);
  await page.getByText("Object operations", { exact: true }).click();
  await page.keyboard.press("Control+z");
  await expectFields(page, "Size", ["12.00", "12.00", "10.00"]);
  await page.keyboard.press("Control+y");
  await expectFields(page, "Size", ["10.00", "10.00", "10.00"]);
  await expectCopies(page, [matrix([aboutZ(45)], moved)]);
  await page.screenshot({ path: `${artifacts}object-coordinates.png` });

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${artifacts}browser.gcode`);
  const gcode = readFileSync(`${artifacts}browser.gcode`, "utf8");

  const oracle = `${artifacts}object-coordinates.3mf`;
  writeFileSync(
    oracle,
    guiExport(
      CUBE,
      [{ source: 0, items: [{ objectId: 2, instanceId: 0, identifyId: 14, matrix: matrix([aboutZ(45)], moved) }] }],
      await probedTowers(page),
    ),
  );
  const legs = { official: orcaPlate(oracle, 1, "official", project), seeded: orcaPlate(oracle, 1, "seeded", project) };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null ? "skipped" : native === normalize(gcode, "Ares") ? "PASS" : "FAIL",
    ]),
  );
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify(
      {
        fixture: CUBE,
        edits: [
          "Rotate (relative) Z 45",
          "Object Relative X 10",
          "Uniform scale off, Object Size X 12",
          "Object Size Y 12",
          "Reset scale",
          "undo",
          "redo",
        ],
        oracle: "OrcaSlicer --slice 1 of the GUI-exported project (official and seed-replay legs)",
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

test("a no-op field edit adds no undo step, and the panel edits the second copy selected in the list", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${COPIES}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const objectRow = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await objectRow.click();
  await expectFields(page, "Position", ["90.00", "110.00", "5.00"]);
  await page.getByRole("button", { name: "Toggle parts" }).click();
  await page.getByText("Instance 2", { exact: true }).click();
  await expectFields(page, "Position", ["130.00", "110.00", "5.00"]);
  expect(await coordinates(page).locator("option").allTextContents()).toEqual(["World", "Object"]);

  // A real Position edit on the second copy changes only that copy's X.
  await setField(page, "Position", "X", "135");
  await expectCopies(page, [matrix([], [90, 110, 5]), matrix([], [135, 110, 5])]);

  // "135" equals the shown 135.00: change_position_value does nothing, so one undo returns to 130.
  await setField(page, "Position", "X", "135");
  await page.getByText("Object operations", { exact: true }).click();
  await page.keyboard.press("Control+z");
  await expectFields(page, "Position", ["130.00", "110.00", "5.00"]);
  await page.keyboard.press("Control+y");
  await expectFields(page, "Position", ["135.00", "110.00", "5.00"]);

  // Object choice is kept when moving straight from one whole copy to another.
  await coordinates(page).selectOption("object");
  await expectFields(page, "Relative", ["0.00", "0.00", "0.00"]);
  await page.getByText("Instance 1", { exact: true }).click();
  await expect(coordinates(page)).toHaveValue("object");
  await expectFields(page, "Relative", ["0.00", "0.00", "0.00"]);
  await objectRow.click();
  await expect(coordinates(page)).toHaveValue("object");
});

test("selecting a part disables the object fields and resets the choice to World", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "parts.3mf", partsFixture());
  const objectRow = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await objectRow.click();
  await coordinates(page).selectOption("object");
  await expect(coordinates(page)).toHaveValue("object");

  await page
    .getByRole("toolbar", { name: "Main toolbar" })
    .getByRole("button", { name: "Split to parts", exact: true })
    .click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
  await objectRow.getByRole("button", { name: "Toggle parts" }).click();
  const volumeRows = page.getByTestId("object-list").locator(".object-row.object-part");
  await expect(volumeRows).toHaveCount(3);
  await volumeRows.first().click();
  await expect(coordinates(page)).toBeDisabled();
  await expect(coordinates(page)).toHaveValue("world");
  for (const name of ["Position X", "Rotate (relative) X", "Rotate (absolute) X", "Scale X", "Size X"])
    await expect(page.getByRole("textbox", { name, exact: true })).toBeDisabled();
  await expect(page.getByRole("checkbox", { name: "Uniform scale" })).toBeDisabled();

  await objectRow.click();
  await expect(coordinates(page)).toBeEnabled();
  await expect(coordinates(page)).toHaveValue("world");
  await expect(page.getByRole("textbox", { name: "Position X", exact: true })).toBeEnabled();
});
