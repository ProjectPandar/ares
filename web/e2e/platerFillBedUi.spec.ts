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

const SINGLE = fileURLToPath(new URL("../../tests/parity/orca_cli_ender3.3mf", import.meta.url));
let server: PreviewServer;
let url: string;

test.beforeAll(async () => {
  ({ server, url } = await startOracleServer(`${test.info().project.outputDir}/plater-fill-bed-ui-page`));
});

test.afterAll(async () => {
  await server?.close();
});

function rewrite(bytes: Uint8Array, edits: Record<string, (text: string) => string>): Buffer {
  const entries = unzipSync(bytes);
  for (const [name, edit] of Object.entries(edits)) {
    const data = entries[name];
    if (!data) throw new Error(`archive is missing ${name}`);
    entries[name] = strToU8(edit(strFromU8(data)));
  }
  return Buffer.from(zipSync(entries));
}

/** `orca_cli_ender3.3mf` with a square printable area and the cube moved onto it. */
function smallBed(size: string, position: string): Buffer {
  return rewrite(readFileSync(SINGLE), {
    "3D/3dmodel.model": (text) => {
      const from = 'transform="1 0 0 0 1 0 0 0 1 110 110 5"';
      if (!text.includes(from)) throw new Error("fixture build item changed");
      return text.replace(from, `transform="1 0 0 0 1 0 0 0 1 ${position} 5"`);
    },
    "Metadata/project_settings.config": (text) => {
      const from = '\t\t"0x0",\n\t\t"220x0",\n\t\t"220x220",\n\t\t"0x220"';
      if (!text.includes(from)) throw new Error("fixture printable area changed");
      const to = `\t\t"0x0",\n\t\t"${size}x0",\n\t\t"${size}x${size}",\n\t\t"0x${size}"`;
      return text.replace(from, to);
    },
  });
}

function unprintable(): Buffer {
  return rewrite(readFileSync(SINGLE), {
    "3D/3dmodel.model": (text) => {
      if (!text.includes('printable="1"')) throw new Error("fixture build item changed");
      return text.replace('printable="1"', 'printable="0"');
    },
  });
}

const objectList = (page: Page) => page.getByTestId("object-list");
const objectRow = (page: Page) => objectList(page).locator(".object-row.object-nested").first();
const fillInstances = (page: Page) =>
  page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Fill bed with instances...", exact: true });
const fillCopies = (page: Page) =>
  page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Fill bed with copies", exact: true });

async function waitProbe(page: Page, expected: ReturnType<typeof normalizedProbe>) {
  await expect.poll(async () => normalizedProbe(await uiProbe(page)), { timeout: 30_000 }).toEqual(expected);
}

async function openObjectMenu(page: Page) {
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Instances", exact: true }).click();
  await expect(page.getByRole("menu", { name: "Instances", exact: true })).toBeVisible();
}

test("Fill bed with instances from the object menu fills a 60 mm bed like core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = smallBed("60", "30 30");
  await openApp(page);
  await importAppFixture(page, "fill-bed.3mf", bytes);
  await openObjectMenu(page);
  await expect(fillInstances(page)).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, url);
    await loadOracle(oracle, "fill-bed.3mf", bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "fillBedWithInstances", 0, 0);
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    expect(after.objects).toHaveLength(1);
    expect(after.objects[0].instances).toHaveLength(16);
    expect(after.plates[0].instances).toHaveLength(16);

    await fillInstances(page).click();
    await expect(page.getByRole("menu", { name: "Object menu" })).toHaveCount(0);
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Fill bed with copies from the object menu adds copies like core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = smallBed("60", "30 30");
  await openApp(page);
  await importAppFixture(page, "fill-bed.3mf", bytes);
  await openObjectMenu(page);
  await expect(fillCopies(page)).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, url);
    await loadOracle(oracle, "fill-bed.3mf", bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "fillBedWithCopies", 0, 0);
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    expect(after.objects).toHaveLength(16);
    expect(after.plates[0].instances).toHaveLength(16);

    await fillCopies(page).click();
    await expect(page.getByRole("menu", { name: "Object menu" })).toHaveCount(0);
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Fill bed items are disabled for an unprintable object", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "unprintable.3mf", unprintable());
  await openObjectMenu(page);
  await expect(fillCopies(page)).toBeDisabled();
  await expect(fillInstances(page)).toBeDisabled();
});

test("Fill bed items remain enabled on a full bed", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "full-bed.3mf", smallBed("10", "5 5"));
  await openObjectMenu(page);
  await expect(fillCopies(page)).toBeEnabled();
  await expect(fillInstances(page)).toBeEnabled();
});
