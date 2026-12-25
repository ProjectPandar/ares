// Process settings and height ranges copied in the object list (`GUI_ObjectList.cpp:1309-1463`,
// `GUI_Factories.cpp:2510-2532`; docs/architecture/2026-12-25-object-settings-clipboard.md).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import type { PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  openApp,
  openOracle,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";
import { downloadProject } from "./saveProjectSupport";

const SETTINGS = "Metadata/model_settings.config";
const fixture = (name: string) =>
  new Uint8Array(readFileSync(fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url))));
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const row = (page: Page, name: string) => rows(page).filter({ hasText: name });
const menuItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
const copyItem = (page: Page) => menuItem(page, "Copy Process Settings");
const pasteItem = (page: Page) => menuItem(page, "Paste Process Settings");
const options = async (page: Page) => (await uiProbe(page)).objects.map((object) => object.options);

/** The rows after the plate's: an object of a solid and a negative volume, and two solids. */
const [PARTS, SECOND, THIRD] = [1, 2, 3];
const COPIED = { sparse_infill_density: "30%", wall_loops: "4" };
const REPLACED = { top_shell_layers: "8", wall_loops: "3" };

let server: PreviewServer;
let oracleUrl: string;
let input: Uint8Array | undefined;

test.beforeAll(async () => {
  const outDir = test.info().project.outputDir;
  ({ server, url: oracleUrl } = await startOracleServer(`${outDir}/plate-settings-clipboard-oracle`));
});

test.afterAll(async () => server?.close());

const metadata = (settings: Record<string, string>) =>
  Object.entries(settings)
    .map(([key, value]) => `<metadata key="${key}" value="${value}"/>\n`)
    .join("");

/** Three objects on one plate; the first two have settings, a part of the first too, and the first height ranges. */
async function projectWithSettings(page: Page) {
  if (input) return input;
  await openOracle(page, oracleUrl);
  await loadOracle(page, "clone-multivolume.3mf", fixture("clone-multivolume.3mf"));
  await callOracle(page, "copyParts", [[0, 0, 1]]);
  await loadOracle(page, "align-front-two-objects.3mf", fixture("align-front-two-objects.3mf"));
  await callOracle(page, "pasteParts", 0, 0);
  await callOracle(page, "copySelection", [[1, 0]]);
  await callOracle(page, "pasteClipboard");
  const archive = unzipSync(Uint8Array.from(await callOracle<number[]>(page, "saveProject")));
  const objects = strFromU8(archive[SETTINGS]).split(/(?<=<object [^>]*>\n)/);
  expect(objects).toHaveLength(4);
  const parts = objects[1].split(/(?<=<part [^>]*>\n)/);
  parts[1] = metadata({ wall_loops: "6" }) + parts[1];
  objects[1] = metadata(COPIED) + parts.join("");
  objects[2] = metadata(REPLACED) + objects[2];
  archive[SETTINGS] = strToU8(objects.join(""));
  const range = (min: number, max: number, height: string) =>
    `<range min_z="${min}" max_z="${max}"><option opt_key="extruder">0</option>` +
    `<option opt_key="layer_height">${height}</option></range>`;
  archive["Metadata/layer_config_ranges.xml"] = strToU8(
    `<objects><object id="1">${range(1, 2, "0.1")}${range(4, 6, "0.28")}</object></objects>`,
  );
  return (input = zipSync(archive));
}

async function openProject(page: Page) {
  const project = await projectWithSettings(page);
  await openApp(page);
  await importAppFixture(page, "settings.3mf", project);
  expect(await options(page)).toEqual([COPIED, REPLACED, {}]);
}

/** Waits for the Edit menu to show whether there is a step to undo. */
async function undoEnabled(page: Page, enabled: boolean) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(menuItem(page, "Undo")).toBeEnabled({ enabled });
  await page.keyboard.press("Escape");
}

const context = (page: Page, index: number) => rows(page).nth(index).click({ button: "right" });
const expand = (page: Page, index: number) =>
  rows(page).nth(index).getByRole("button", { name: "Toggle parts" }).click();

test("The menu copies the settings of an object onto others", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page);
  await context(page, SECOND);
  await expect(copyItem(page)).toBeEnabled();
  await expect(pasteItem(page)).toBeDisabled();
  await page.keyboard.press("Escape");

  await context(page, PARTS);
  await copyItem(page).click();
  await rows(page).nth(SECOND).click();
  await rows(page)
    .nth(THIRD)
    .click({ modifiers: ["ControlOrMeta"] });
  await context(page, THIRD);
  await expect(copyItem(page)).toBeDisabled();
  await pasteItem(page).click();
  await expect.poll(() => options(page)).toEqual([COPIED, COPIED, COPIED]);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => options(page)).toEqual([COPIED, REPLACED, {}]);
});

test("The settings of a part go onto another part and stay in the saved project", async ({ page }, info) => {
  test.setTimeout(180_000);
  await openProject(page);
  await expand(page, PARTS);
  const parts = page.getByTestId("object-list").locator(".object-row.object-part");
  await parts.nth(0).click({ button: "right" });
  await copyItem(page).click();
  // An object does not take the settings of a part from the menu.
  await rows(page).nth(PARTS).click({ button: "right" });
  await expect(pasteItem(page)).toBeDisabled();
  await page.keyboard.press("Escape");
  await parts.nth(1).click({ button: "right" });
  await pasteItem(page).click();

  const saved = info.outputPath("settings.3mf");
  const walls = async () => {
    await downloadProject(page, "Save Project as…", saved, "settings.3mf");
    const config = strFromU8(unzipSync(readFileSync(saved))[SETTINGS]);
    const [object] = config.split("</object>");
    return object
      .split("<part ")
      .slice(1)
      .map((part) => /key="wall_loops" value="(\d+)"/.exec(part)?.[1]);
  };
  // The snapshot comes with the paste, and the worker answers a save after it.
  await undoEnabled(page, true);
  expect(await walls()).toEqual(["6", "6"]);
  await page.keyboard.press("ControlOrMeta+z");
  await undoEnabled(page, false);
  expect(await walls()).toEqual(["6", undefined]);
});

test("Height ranges are copied from their rows and pasted onto an object", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page);
  const ranges = row(page, "Range ");
  const layers = rows(page).filter({ hasText: /^Layers$/ });
  await expand(page, PARTS);
  await expect(layers).toHaveCount(1);
  await expect(ranges).toHaveText(["Range 1.00-2.00 (mm)", "Range 4.00-6.00 (mm)"]);
  await expect(ranges.first().locator("img")).toBeVisible();

  await ranges.last().click();
  await page.keyboard.press("Delete");
  await page.keyboard.press("ControlOrMeta+c");
  await expand(page, PARTS);
  await rows(page).nth(THIRD).click();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(ranges).toHaveText(["Range 4.00-6.00 (mm)"]);
  await expect(layers).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(layers).toHaveCount(0);

  await expand(page, PARTS);
  await layers.click();
  await page.keyboard.press("ControlOrMeta+x");
  await expect(ranges).toHaveCount(2);
  await expand(page, PARTS);
  await rows(page).nth(SECOND).click();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(ranges).toHaveText(["Range 1.00-2.00 (mm)", "Range 4.00-6.00 (mm)"]);
});

test("Copying an object forgets copied settings", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page);
  await context(page, PARTS);
  await copyItem(page).click();
  await rows(page).nth(THIRD).click();
  await page.keyboard.press("ControlOrMeta+v");
  await expect.poll(() => options(page)).toEqual([COPIED, REPLACED, COPIED]);

  await rows(page).nth(SECOND).click();
  await page.keyboard.press("ControlOrMeta+c");
  await context(page, THIRD);
  await expect(pasteItem(page)).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press("ControlOrMeta+v");
  await expect.poll(() => options(page)).toEqual([COPIED, REPLACED, COPIED, REPLACED]);
});
