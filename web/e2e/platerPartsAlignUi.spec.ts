import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { PreviewServer } from "vite";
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
let server: PreviewServer;
let url: string;

test.beforeAll(async () => {
  ({ server, url } = await startOracleServer(`${test.info().project.outputDir}/plater-parts-align-ui-page`));
});

test.afterAll(async () => {
  await server?.close();
});

/** `split-disconnected.3mf` with the three prism offsets of `plater_align_parts.rs`. */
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
const mainToolbar = (page: Page) => page.getByRole("toolbar", { name: "Main toolbar" });

async function waitProbe(page: Page, expected: ReturnType<typeof normalizedProbe>) {
  await expect.poll(async () => normalizedProbe(await uiProbe(page)), { timeout: 30_000 }).toEqual(expected);
}

async function splitToParts(page: Page, bytes: Uint8Array) {
  await openApp(page);
  await importAppFixture(page, "parts.3mf", bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
  await row.getByRole("button", { name: "Toggle parts" }).click();
  await expect(volumeRows(page)).toHaveCount(3);
}

async function oracleSplitToParts(oracle: Page, bytes: Uint8Array) {
  await openOracle(oracle, url);
  await loadOracle(oracle, "parts.3mf", bytes);
  await callOracle(oracle, "splitToParts", 0, 0);
}

test("Parts align from the object menu matches core and is gated by selection count", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = partsFixture();
  await splitToParts(page, bytes);

  await volumeRows(page).nth(0).click();
  await volumeRows(page).nth(0).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  const sub = page.getByRole("menu", { name: "Align/Distribute", exact: true });
  await expect(sub.getByRole("menuitem", { name: "Align left-right center", exact: true })).toBeDisabled();
  await expect(sub.getByRole("menuitem", { name: "Distribute left-right", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  await volumeRows(page).nth(0).click();
  await expect(volumeRows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await volumeRows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await expect(objectList(page).locator(".object-row.object-part[aria-selected='true']")).toHaveCount(2);
  await volumeRows(page).nth(1).click({ button: "right" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  const subAlign = page.getByRole("menu", { name: "Align/Distribute", exact: true });
  const align = subAlign.getByRole("menuitem", { name: "Align left-right center", exact: true });
  await expect(align).toBeEnabled();
  await expect(subAlign.getByRole("menuitem", { name: "Distribute left-right", exact: true })).toBeDisabled();

  const oracle = await browser.newPage();
  try {
    await oracleSplitToParts(oracle, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [0, 1], "volume", "centerX", "selection");
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await align.click();
    await expect(menu).toHaveCount(0);
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Parts distribute from the object menu matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = partsFixture();
  await splitToParts(page, bytes);
  await volumeRows(page).nth(0).click();
  await volumeRows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await volumeRows(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await expect(objectList(page).locator(".object-row.object-part[aria-selected='true']")).toHaveCount(3);
  await volumeRows(page).nth(2).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  const distribute = page
    .getByRole("menu", { name: "Align/Distribute", exact: true })
    .getByRole("menuitem", { name: "Distribute left-right", exact: true });
  await expect(distribute).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await oracleSplitToParts(oracle, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "distributeParts", 0, 0, [0, 1, 2], "volume", "x");
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await distribute.click();
    await expect(menu).toHaveCount(0);
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Parts instance-mode align from the object menu matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = partsFixture();
  await splitToParts(page, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  const align = page
    .getByRole("menu", { name: "Align/Distribute", exact: true })
    .getByRole("menuitem", { name: "Align left-right center", exact: true });
  await expect(align).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await oracleSplitToParts(oracle, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [0, 1, 2], "instance", "centerX", "selection");
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await align.click();
    await expect(menu).toHaveCount(0);
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Parts parent align from the Move panel matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = partsFixture();
  await splitToParts(page, bytes);
  const align = page.getByRole("group", { name: "Align" });

  await volumeRows(page).nth(0).click();
  await expect(align).toBeVisible();
  const reference = align.getByRole("combobox", { name: "Align reference" });
  await expect(reference).toHaveValue("plate");
  await expect(align.locator("option[value='selection']")).toHaveCount(0);
  await expect(align.getByRole("button", { name: "Align left-right center", exact: true })).toBeEnabled();
  await expect(align.getByRole("button", { name: "Align top-bottom center", exact: true })).toBeEnabled();

  await volumeRows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await expect(reference).toHaveValue("selection");
  await expect(align.getByRole("button", { name: "Align top-bottom center", exact: true })).toBeEnabled();
  await reference.selectOption("plate");
  await expect(reference).toHaveValue("plate");
  await expect(align.getByRole("button", { name: "Align top-bottom center", exact: true })).toBeEnabled();
  await expect(align.getByRole("button", { name: "Align bottom", exact: true })).toBeEnabled();
  await expect(align.getByRole("button", { name: "Align top", exact: true })).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await oracleSplitToParts(oracle, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "alignParts", 0, 0, [0, 1], "volume", "centerX", "plate");
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await align.getByRole("button", { name: "Align left-right center", exact: true }).click();
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});
