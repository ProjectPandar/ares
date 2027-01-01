import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import type { PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  normalizedProbe,
  openApp,
  openOracle,
  oracleOutDir,
  oracleScene,
  probeFromScene,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const DISCONNECTED = "split-disconnected.3mf";

let server: PreviewServer;
let url: string;
let artifacts: string;

test.beforeAll(async () => {
  const outputDir = test.info().project.outputDir;
  artifacts = oracleOutDir(outputDir, "plater-split-ui-artifacts");
  mkdirSync(artifacts, { recursive: true });
  ({ server, url } = await startOracleServer(`${outputDir}/plater-split-ui-page`));
});

test.afterAll(async () => {
  await server?.close();
});

function multiPartFixture(): Buffer {
  const entries = unzipSync(readFileSync(`${PLANAR}clone-multivolume.3mf`));
  const name = "Metadata/model_settings.config";
  const xml = strFromU8(entries[name]);
  if (!xml.includes('subtype="negative_part"')) throw new Error("clone-multivolume fixture has no negative part");
  entries[name] = strToU8(xml.replace('subtype="negative_part"', 'subtype="normal_part"'));
  return Buffer.from(zipSync(entries));
}

async function setupOraclePage(page: Page, name: string, bytes: Uint8Array) {
  await openOracle(page, url);
  await loadOracle(page, name, bytes);
  return oracleScene(page);
}

function withoutIds(probe: ReturnType<typeof normalizedProbe>) {
  return {
    ...probe,
    objects: probe.objects.map((object) => ({
      ...object,
      id: 0,
      instances: object.instances.map((instance) => ({ ...instance, id: [0, ...instance.id.slice(1)] })),
      volumes: object.volumes.map((volume) => ({ ...volume, id: 0 })),
    })),
    plates: probe.plates.map((plate) => ({
      ...plate,
      instances: plate.instances.map(([, ...rest]) => [0, ...rest]),
    })),
  };
}

async function waitProbe(page: Page, expected: ReturnType<typeof normalizedProbe>) {
  await expect.poll(async () => normalizedProbe(await uiProbe(page)), { timeout: 30_000 }).toEqual(expected);
}

async function waitProbeLayout(page: Page, expected: ReturnType<typeof normalizedProbe>) {
  await expect
    .poll(async () => withoutIds(normalizedProbe(await uiProbe(page))), { timeout: 30_000 })
    .toEqual(withoutIds(expected));
}

function objectIds(probe: ReturnType<typeof normalizedProbe>) {
  return probe.objects.map((object) => object.id);
}

function volumeIds(probe: ReturnType<typeof normalizedProbe>) {
  return probe.objects.flatMap((object) => object.volumes.map((volume) => volume.id));
}

function expectFreshIds(previous: number[], next: number[]) {
  const used = new Set(previous);
  for (const id of next) expect(used.has(id), `id ${id} reused from ${previous.join(",")}`).toBe(false);
}

async function waitSecondSplit(
  page: Page,
  before: ReturnType<typeof normalizedProbe>,
  after: ReturnType<typeof normalizedProbe>,
  splitObjects: boolean,
) {
  await waitProbeLayout(page, after);
  const second = normalizedProbe(await uiProbe(page));
  if (splitObjects) expectFreshIds([...objectIds(before), ...objectIds(after)], objectIds(second));
  else expect(objectIds(second)).toEqual(objectIds(before));
  expectFreshIds([...volumeIds(before), ...volumeIds(after)], volumeIds(second));
  return second;
}
const objectRows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const mainToolbar = (page: Page) => page.getByRole("toolbar", { name: "Main toolbar" });

async function selectAndAddInstance(page: Page) {
  const row = objectRows(page).nth(1);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await mainToolbar(page).getByRole("button", { name: "Add instance", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].instances.length).toBe(2);
  return row;
}

test("Split to objects from the context menu on a multi-volume multi-instance object matches core", async ({
  page,
  browser,
}) => {
  test.setTimeout(180_000);
  const bytes = multiPartFixture();
  const name = "multi-part.3mf";
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = await selectAndAddInstance(page);

  await expect(mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true })).toBeEnabled();
  await expect(mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true })).toBeDisabled();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const sub = page.getByRole("menu", { name: "Modify", exact: true });
  const toObjects = sub.getByRole("menuitem", { name: "To Objects", exact: true });
  const toParts = sub.getByRole("menuitem", { name: "To Parts", exact: true });
  await expect(toObjects).toBeEnabled();
  await expect(toParts).toBeDisabled();

  const oracle = await browser.newPage();
  try {
    await setupOraclePage(oracle, name, bytes);
    await callOracle(oracle, "increaseInstances", 0);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "splitToObjects", 0);
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await toObjects.click();
    await expect(menu).toHaveCount(0);
    await waitProbe(page, after);
    const selected = await page
      .getByTestId("object-list")
      .locator(".object-row:not(.plate-row)[aria-selected='true']")
      .count();
    expect(selected).toBe(2);
    writeFileSync(`${artifacts}split-objects-after.json`, JSON.stringify(await uiProbe(page), null, 2));

    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true }).click();
    const second = await waitSecondSplit(page, before, after, true);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, second);
  } finally {
    await oracle.close();
  }
});

test("Split to parts from the context menu on a multi-instance splittable object matches core", async ({
  page,
  browser,
}) => {
  test.setTimeout(180_000);
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${DISCONNECTED}`));
  await openApp(page);
  await importAppFixture(page, DISCONNECTED, bytes);
  const row = await selectAndAddInstance(page);

  await expect(mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true })).toBeEnabled();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  await expect(
    page.getByRole("menu", { name: "Modify", exact: true }).getByRole("menuitem", { name: "To Parts", exact: true }),
  ).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await setupOraclePage(oracle, DISCONNECTED, bytes);
    await callOracle(oracle, "increaseInstances", 0);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "splitToParts", 0, 0);
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await page
      .getByRole("menu", { name: "Modify", exact: true })
      .getByRole("menuitem", { name: "To Parts", exact: true })
      .click();
    await expect(menu).toHaveCount(0);
    await waitProbe(page, after);
    writeFileSync(`${artifacts}split-parts-after.json`, JSON.stringify(await uiProbe(page), null, 2));

    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true }).click();
    const second = await waitSecondSplit(page, before, after, false);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, second);
  } finally {
    await oracle.close();
  }
});

test("Split menu and toolbar items are disabled for a single non-splittable part", async ({ page }) => {
  test.setTimeout(120_000);
  const bytes = new Uint8Array(readFileSync(CUBE));
  await openApp(page);
  await importAppFixture(page, "cube10.stl", bytes);
  expect((await uiProbe(page)).objects[0].volumes.map(({ splittable }) => splittable)).toEqual([false]);
  const row = objectRows(page).nth(1);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");

  await expect(mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true })).toBeDisabled();
  await expect(mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true })).toBeDisabled();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const sub = page.getByRole("menu", { name: "Modify", exact: true });
  await expect(sub.getByRole("menuitem", { name: "To Objects", exact: true })).toBeDisabled();
  await expect(sub.getByRole("menuitem", { name: "To Parts", exact: true })).toBeDisabled();
});

test("Split to objects on a single-volume disconnected object matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${DISCONNECTED}`));
  await openApp(page);
  await importAppFixture(page, DISCONNECTED, bytes);
  const row = objectRows(page).nth(1);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true })).toBeEnabled();
  await expect(mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true })).toBeEnabled();

  const oracle = await browser.newPage();
  try {
    await setupOraclePage(oracle, DISCONNECTED, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "splitToObjects", 0);
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true }).click();
    await waitProbe(page, after);
    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Split items on a volume row follow ObjectList volume gating", async ({ page }) => {
  test.setTimeout(120_000);
  const name = "clone-multivolume.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRows(page).nth(1);
  await row.click();
  await row.getByRole("button", { name: "Toggle parts" }).click();
  const volumes = page.getByTestId("object-list").locator(".object-row.object-part");
  await expect(volumes).toHaveCount(2);
  await volumes.first().click();
  await expect(volumes.first()).toHaveAttribute("aria-selected", "true");
  await expect(mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true })).toBeDisabled();
  const splittable = (await uiProbe(page)).objects[0].volumes[0].splittable;
  const toParts = mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true });
  if (splittable) await expect(toParts).toBeEnabled();
  else await expect(toParts).toBeDisabled();
  await volumes.first().click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const sub = page.getByRole("menu", { name: "Modify", exact: true });
  await expect(sub.getByRole("menuitem", { name: "To Objects", exact: true })).toBeDisabled();
  const menuToParts = sub.getByRole("menuitem", { name: "To Parts", exact: true });
  if (splittable) await expect(menuToParts).toBeEnabled();
  else await expect(menuToParts).toBeDisabled();
});
