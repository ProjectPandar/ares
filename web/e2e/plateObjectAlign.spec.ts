import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  normalizedProbe,
  openApp,
  openOracle,
  oracleScene,
  probeFromScene,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));
const COPIES = fileURLToPath(new URL("../../tests/parity/plater-scale/two-instances.3mf", import.meta.url));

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

const objectList = (page: Page) => page.getByTestId("object-list");
const objectRow = (page: Page) => objectList(page).locator(".object-row.object-nested").first();
const volumeRows = (page: Page) => objectList(page).locator(".object-row.object-part");
const field = (page: Page, group: string, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });
const coordinates = (page: Page) => page.getByRole("combobox", { name: "Coordinate system" });
const alignReference = (page: Page) => page.getByLabel("Align reference", { exact: true });

async function waitProbe(page: Page, expected: unknown) {
  await expect.poll(async () => normalizedProbe(await uiProbe(page)), { timeout: 30_000 }).toEqual(expected);
}

let server: Awaited<ReturnType<typeof startOracleServer>>["server"];
let oracleUrl = "";

test.beforeAll(async () => {
  const started = await startOracleServer(`${test.info().project.outputDir}/plate-object-align-page`);
  server = started.server;
  oracleUrl = started.url;
});

test.afterAll(async () => {
  await server?.close();
});

test("Parts align and distribute in Object axes from the Move panel incl. Z to parent", async ({ page, browser }) => {
  test.setTimeout(300_000);
  const bytes = partsFixture();
  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, oracleUrl);
    await loadOracle(oracle, "parts.3mf", bytes);
    await callOracle(oracle, "splitToParts", 0, 0);
    await callOracle(oracle, "rotate", 0, 0, [0, 0, Math.PI / 6]);
    const turned = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [0, 1], "volume", "centerX", "selection", "object");
    const aligned = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [1, 2], "volume", "bottom", "plate", "object");
    const parentZ = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "distributeParts", 0, 0, [0, 1, 2], "volume", "x", "object");
    const distributed = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await openApp(page);
    await importAppFixture(page, "parts.3mf", bytes);
    const row = objectRow(page);
    await row.click();
    await field(page, "Rotate (relative)", "Z").fill("30");
    await field(page, "Rotate (relative)", "Z").press("Enter");
    await page
      .getByRole("toolbar", { name: "Main toolbar" })
      .getByRole("button", { name: "Split to parts", exact: true })
      .click();
    await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
    await row.getByRole("button", { name: "Toggle parts" }).click();
    await expect(volumeRows(page)).toHaveCount(3);
    await waitProbe(page, turned);

    await volumeRows(page).nth(0).click();
    await expect(coordinates(page)).toBeEnabled();
    await volumeRows(page)
      .nth(1)
      .click({ modifiers: ["Control"] });
    await coordinates(page).selectOption("object");
    await expect(coordinates(page)).toHaveValue("object");
    await expect(alignReference(page)).toHaveValue("selection");
    await page.getByRole("button", { name: "Align left-right center", exact: true }).click();
    await waitProbe(page, aligned);
    await page.screenshot({ path: `${test.info().outputPath("parts-align-object.png")}` });

    // Select parts 1 and 2 exactly, then parent Object bottom align.
    await volumeRows(page).nth(1).click();
    await volumeRows(page)
      .nth(2)
      .click({ modifiers: ["Control"] });
    await coordinates(page).selectOption("object");
    await alignReference(page).selectOption("plate");
    const bottom = page.getByRole("button", { name: "Align bottom", exact: true });
    await expect(bottom).toBeEnabled();
    await bottom.click();
    await waitProbe(page, parentZ);

    // Distribute row: all three parts selected aligns the middle part in object X.
    await volumeRows(page)
      .nth(0)
      .click({ modifiers: ["Control"] });
    await alignReference(page).selectOption("selection");
    const distribute = page.getByRole("button", { name: "Distribute left-right", exact: true });
    await expect(distribute).toBeEnabled();
    await distribute.click();
    await waitProbe(page, distributed);
    await page.screenshot({ path: `${test.info().outputPath("parts-distribute-object.png")}` });
  } finally {
    await oracle.close();
  }
});

test("Two copies align in Object axes from the Move panel", async ({ page, browser }) => {
  test.setTimeout(300_000);
  const bytes = readFileSync(COPIES);
  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, oracleUrl);
    await loadOracle(oracle, "two.3mf", bytes);
    await callOracle(oracle, "rotate", 0, 0, [0, 0, Math.PI / 6]);
    await callOracle(oracle, "rotate", 0, 1, [0, 0, Math.PI / 6]);
    const turned = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(
      oracle,
      "alignInstances",
      [
        [0, 0],
        [0, 1],
      ],
      "left",
      "selection",
      "object",
    );
    const aligned = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await openApp(page);
    await importAppFixture(page, "two.3mf", bytes);
    const row = objectRow(page);
    await row.getByRole("button", { name: "Toggle parts" }).click();
    const instanceRows = objectList(page)
      .locator(".object-row.object-part")
      .filter({ hasText: /^Instance / });
    await expect(instanceRows).toHaveCount(2);
    for (let instance = 0; instance < 2; instance++) {
      await instanceRows.nth(instance).click();
      await field(page, "Rotate (relative)", "Z").fill("30");
      await field(page, "Rotate (relative)", "Z").press("Enter");
    }
    await waitProbe(page, turned);
    await instanceRows.nth(0).click();
    await instanceRows.nth(1).click({ modifiers: ["Control"] });
    await coordinates(page).selectOption("object");
    await expect(alignReference(page)).toHaveValue("selection");
    const left = page.getByRole("button", { name: "Align left", exact: true });
    await expect(left).toBeEnabled();
    await left.click();
    await waitProbe(page, aligned);
    await page.screenshot({ path: `${test.info().outputPath("copies-align-object.png")}` });
  } finally {
    await oracle.close();
  }
});

test("one object row in Instance mode aligns and distributes its parts in Object axes and plate moves the whole object", async ({
  page,
  browser,
}) => {
  test.setTimeout(300_000);
  const bytes = partsFixture();
  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, oracleUrl);
    await loadOracle(oracle, "parts.3mf", bytes);
    await callOracle(oracle, "splitToParts", 0, 0);
    await callOracle(oracle, "rotate", 0, 0, [0, 0, Math.PI / 6]);
    const turned = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [0, 1, 2], "instance", "centerX", "selection", "object");
    const aligned = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "distributeParts", 0, 0, [0, 1, 2], "instance", "x", "object");
    const distributed = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignInstances", [[0, 0]], "left", "plate", "object");
    const plate = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await openApp(page);
    await importAppFixture(page, "parts.3mf", bytes);
    const row = objectRow(page);
    await row.click();
    await field(page, "Rotate (relative)", "Z").fill("30");
    await field(page, "Rotate (relative)", "Z").press("Enter");
    await page
      .getByRole("toolbar", { name: "Main toolbar" })
      .getByRole("button", { name: "Split to parts", exact: true })
      .click();
    await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
    await waitProbe(page, turned);
    await row.click();
    await coordinates(page).selectOption("object");
    expect(await alignReference(page).locator("option").allTextContents()).toEqual(["Selection", "Plate"]);
    await alignReference(page).selectOption("selection");
    await page.getByRole("button", { name: "Align left-right center", exact: true }).click();
    await waitProbe(page, aligned);

    await page.getByRole("button", { name: "Distribute left-right", exact: true }).click();
    await waitProbe(page, distributed);

    await expect(row).toHaveAttribute("aria-selected", "true");
    await alignReference(page).selectOption("plate");
    await expect(alignReference(page)).toHaveValue("plate");
    await page.getByRole("button", { name: "Align left", exact: true }).click();
    await waitProbe(page, plate);
  } finally {
    await oracle.close();
  }
});

test("parts of two objects disable the align and distribute buttons", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "parts.3mf", partsFixture());
  const row = objectRow(page);
  await row.click();
  await page
    .getByRole("toolbar", { name: "Main toolbar" })
    .getByRole("button", { name: "Split to parts", exact: true })
    .click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Clone", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("checkbox").uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  const rows = objectList(page).locator(".object-row.object-nested");
  await expect(rows).toHaveCount(2);
  await rows.nth(0).getByRole("button", { name: "Toggle parts" }).click();
  await rows.nth(1).getByRole("button", { name: "Toggle parts" }).click();
  await expect(volumeRows(page)).toHaveCount(6);
  await volumeRows(page).nth(0).click();
  await volumeRows(page)
    .nth(3)
    .click({ modifiers: ["Control"] });
  const conflict = page.getByRole("alertdialog", { name: "Ares - Info" });
  await expect(conflict).toContainText("Selection conflicts");
  await conflict.getByRole("button", { name: "OK", exact: true }).click();
  await expect(volumeRows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(volumeRows(page).nth(3)).toHaveAttribute("aria-selected", "false");
  const align = page.getByRole("group", { name: "Align", exact: true });
  for (const name of [
    "Align left",
    "Align left-right center",
    "Align right",
    "Align front",
    "Align front-back center",
    "Align back",
    "Align bottom",
    "Align top-bottom center",
    "Align top",
  ])
    await expect(align.getByRole("button", { name, exact: true })).toBeEnabled();
  for (const name of ["Distribute left-right", "Distribute front-back", "Distribute top-bottom"])
    await expect(align.getByRole("button", { name, exact: true })).toBeDisabled();
});

test("plate buttons disable when selected copies span plates and the reference resets with can-align-within", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(
    page,
    "two-plates.3mf",
    readFileSync(
      fileURLToPath(new URL("../../tests/parity/planar-cut/align-cross-plate-second-plate.3mf", import.meta.url)),
    ),
  );
  const objects = objectList(page).locator(".object-row.object-nested");
  await expect(objects).toHaveCount(2);
  await objects.nth(0).click();
  await objects.nth(1).click({ modifiers: ["Control"] });
  await alignReference(page).selectOption("plate");
  await expect(page.getByRole("button", { name: "Align left", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Align front", exact: true })).toBeDisabled();

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await importAppFixture(page, "two.3mf", readFileSync(COPIES));
  const row = objectRow(page);
  await row.getByRole("button", { name: "Toggle parts" }).click();
  const instances = objectList(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /^Instance / });
  await expect(instances).toHaveCount(2);
  await instances.nth(0).click();
  await instances.nth(1).click({ modifiers: ["Control"] });
  await expect(alignReference(page)).toHaveValue("selection");
  await alignReference(page).selectOption("plate");
  await instances.nth(0).click();
  await expect(alignReference(page)).toHaveValue("plate");
  await instances.nth(1).click({ modifiers: ["Control"] });
  await expect(alignReference(page)).toHaveValue("selection");
});
