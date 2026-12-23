import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { guiExport, matrix, orcaPlate, probedTowers } from "./platerOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-copies/", import.meta.url));
/** An Ender-3 with one 10 mm cube object (id 2) and its copies at (90, 110, 5) and (130, 110, 5). */
const FIXTURE = "tests/parity/plater-scale/two-instances.3mf";

const LONG_X = [
  [2, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
];
/** A quarter turn about Y: X points down, Z along X. */
const QUARTER_Y = [
  [0, 0, 1],
  [0, 1, 0],
  [-1, 0, 0],
];

async function setField(page: Page, name: string, value: string) {
  const field = page.getByRole("textbox", { name, exact: true });
  await field.fill(value);
  await field.press("Enter");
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

test("tilting one copy tilts the object's other copy, in one undo step, and slices like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();

  // Boxes 20 mm long on X, so that a tilt about Y stands them up.
  await page.getByRole("checkbox", { name: "Uniform scale" }).uncheck();
  await setField(page, "Size X", "20");
  const lying = [matrix([LONG_X], [90, 110, 5]), matrix([LONG_X], [130, 110, 5])];
  await expectCopies(page, lying);

  // Selection::rotate about Y synchronizes the other copy; do_rotate drops both, 20 mm high now, onto the bed.
  await setField(page, "Rotate (relative) Y", "90");
  const standing = [matrix([LONG_X, QUARTER_Y], [90, 110, 10]), matrix([LONG_X, QUARTER_Y], [130, 110, 10])];
  await expectCopies(page, standing);
  await page.screenshot({ path: `${artifacts}tilted.png` });

  // Leaves the text field, which has an undo of its own.
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.keyboard.press("Control+z");
  await expectCopies(page, lying);
  await page.keyboard.press("Control+y");
  await expectCopies(page, standing);

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${artifacts}browser.gcode`);
  const gcode = readFileSync(`${artifacts}browser.gcode`, "utf8");

  const oracle = `${artifacts}tilted.3mf`;
  const items = standing.map((copy, instanceId) => ({
    objectId: 2,
    instanceId,
    identifyId: 14 + instanceId,
    matrix: copy,
  }));
  writeFileSync(oracle, guiExport(FIXTURE, [{ source: 0, items }], await probedTowers(page)));
  const opened = `${repositoryRoot}${FIXTURE}`;
  const legs = {
    official: orcaPlate(oracle, 1, "official", opened),
    seeded: orcaPlate(oracle, 1, "seeded", opened),
  };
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
        fixture: FIXTURE,
        edits: ["Uniform scale off", "Size X 20", "Rotate (relative) Y 90", "undo", "redo"],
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
