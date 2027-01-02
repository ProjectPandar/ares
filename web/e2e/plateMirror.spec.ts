import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { clickCanvas, project as projectPoint } from "./cameraProjection";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, unzipSync } from "fflate";
import { normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";
import { FIXTURE, prismProject } from "./prismProject";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-mirror/", import.meta.url));

const field = (page: Page, group: string, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });

test("the object menu mirrors an instance about its centre and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  // The prism's (0, 0, 0) corner at (100, 100, 0); it loads with its box centre (110, 108, 5) as offset.
  const project = `${artifacts}prism.3mf`;
  writeFileSync(project, prismProject("1 0 0 0 1 0 0 0 1 100 100 0"));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  // ObjectList's right click selects the object and shows its menu (GUI_Factories.cpp:1353-1363).
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Transform", exact: true }).click();
  const transform = page.getByRole("menu", { name: "Transform", exact: true });
  await expect(transform.getByRole("menuitem", { name: /^Along . Axis$/ })).toHaveText([
    "Along X Axis",
    "Along Y Axis",
    "Along Z Axis",
  ]);
  await page.screenshot({ path: `${artifacts}menu.png` });
  await transform.getByRole("menuitem", { name: "Along X Axis" }).click();
  await expect(menu).toHaveCount(0);
  // Mirrored about its box centre, the offset stays.
  for (const [axis, value] of [
    ["X", "110.00"],
    ["Y", "108.00"],
    ["Z", "5.00"],
  ] as const)
    await expect(field(page, "Position", axis)).toHaveValue(value);
  await page.screenshot({ path: `${artifacts}mirrored.png` });

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${artifacts}browser.gcode`);
  const gcode = readFileSync(`${artifacts}browser.gcode`, "utf8");

  // Native slices the prism's own mesh frame: (110, 108, 5) - diag(-1, 1, 1) (10, 8, 5) = (120, 100, 0).
  const oracle = `${artifacts}mirrored.3mf`;
  writeFileSync(oracle, prismProject("-1 0 0 0 1 0 0 0 1 120 100 0"));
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
        fixture: `${FIXTURE} with the asymmetric prism`,
        edits: ["object menu: Mirror Along X Axis"],
        oracle: "OrcaSlicer --slice 1 of the mirrored project (official and seed-replay legs)",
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

test("Mirror in the canvas menu of the second copy mirrors every copy of the object", async ({ page }) => {
  test.setTimeout(120_000);
  mkdirSync(artifacts, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(fileURLToPath(new URL("../../tests/parity/plater-scale/two-instances.3mf", import.meta.url)));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  // 10 mm cubes at (90, 110) and (130, 110): the middle of the second one's top.
  await clickCanvas(page, await projectPoint(page, [130, 110, 10]), "right");
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Transform", exact: true }).click();
  await page
    .getByRole("menu", { name: "Transform", exact: true })
    .getByRole("menuitem", { name: "Along X Axis" })
    .click();
  await expect(menu).toHaveCount(0);
  const saved = `${artifacts}copies.3mf`;
  await downloadProjectFile(page, saved);
  const model = strFromU8(unzipSync(readFileSync(saved))["3D/3dmodel.model"]);
  const items = [...model.matchAll(/<item [^>]*transform="([^"]*)"/g)].map(([, matrix]) =>
    matrix.split(" ").map((value) => Number(value) + 0),
  );
  // The copies of an object keep the same scale and mirror (Selection.cpp:1701-1706, 3090-3091).
  expect(items).toEqual([
    [-1, 0, 0, 0, 1, 0, 0, 0, 1, 90, 110, 5],
    [-1, 0, 0, 0, 1, 0, 0, 0, 1, 130, 110, 5],
  ]);
});
