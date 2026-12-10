// The object tab's Frequent page (TabPrintModel::build, Tab.cpp:3775-3781): a field edit sets the key on the selected
// object's ModelConfig (on_value_change, Tab.cpp:3977-4055), its revert erases it, and Reset Options erases them all
// (reset_model_config, Tab.cpp:3927-3940).
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";

const fixture = fileURLToPath(new URL("../../tests/parity/prepare-object-support/two-overhangs.3mf", import.meta.url));
const MODEL_SETTINGS = "Metadata/model_settings.config";
const TARGET = '<metadata key="name" value="Support target" />\n    <metadata key="extruder" value="1" />';

type Field = { key: string; role: "textbox" | "spinbutton"; global: string; text: string; saved: string };
const FIELDS: Field[] = [
  { key: "layer_height", role: "textbox", global: "0.2", text: "0.12", saved: "0.12" },
  { key: "sparse_infill_density", role: "textbox", global: "15", text: "40", saved: "40%" },
  { key: "wall_loops", role: "spinbutton", global: "2", text: "4", saved: "4" },
];
const inherited = { "Support target": { extruder: "1" }, "Support control": { extruder: "1" } };

const scope = (page: Page) => page.getByTestId("object-process-settings");
const field = (page: Page, { key, role }: Field) => scope(page).getByRole(role, { name: key, exact: true });

async function commit(input: Locator, text: string) {
  await input.fill(text);
  await input.press("Enter");
}

/** Opens the fixture on the first-run route and shows "Support target"'s object tab; returns the opened copy. */
async function openTarget(page: Page, info: TestInfo) {
  const opened = info.outputPath("two-overhangs.3mf");
  copyFileSync(fixture, opened);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(opened);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("Support target", { exact: true }).click();
  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  return opened;
}

async function setFields(page: Page, fields: Field[]) {
  for (const item of fields) {
    await expect(field(page, item)).toHaveValue(item.global);
    await commit(field(page, item), item.text);
    await expect(field(page, item)).toHaveValue(item.text);
  }
}

/** The saved project's object metadata by object name, as Save writes each object's ModelConfig keys. */
async function savedKeys(page: Page, info: TestInfo, file: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${file}.3mf`);
  await (await pending).saveAs(path);
  const xml = strFromU8(unzipSync(readFileSync(path))[MODEL_SETTINGS]);
  return page.evaluate((text) => {
    const config = new DOMParser().parseFromString(text, "application/xml");
    return Object.fromEntries(
      Array.from(config.querySelectorAll("config > object"), (object) => {
        const keys = Array.from(object.querySelectorAll(":scope > metadata"), (item) => [
          item.getAttribute("key"),
          item.getAttribute("value"),
        ]);
        const { name, ...options } = Object.fromEntries(keys);
        return [name, options];
      }),
    );
  }, xml);
}

const edited = (fields: Field[]) => ({
  ...inherited,
  "Support target": { extruder: "1", ...Object.fromEntries(fields.map(({ key, saved }) => [key, saved])) },
});

/** The fixture with `fields` written into "Support target"'s metadata, as on_value_change stores them. */
function reference(info: TestInfo, name: string, fields: Field[]) {
  const files = unzipSync(readFileSync(fixture));
  const xml = strFromU8(files[MODEL_SETTINGS]);
  expect(xml.split(TARGET)).toHaveLength(2);
  const added = fields.map(({ key, saved }) => `\n    <metadata key="${key}" value="${saved}" />`).join("");
  const path = info.outputPath(`${name}-reference.3mf`);
  writeFileSync(path, zipSync({ ...files, [MODEL_SETTINGS]: strToU8(xml.split(TARGET).join(TARGET + added)) }));
  return path;
}

/** The plate's whole G-code against both Native lanes slicing `project`. */
async function expectOrcaSlice(page: Page, info: TestInfo, name: string, project: string, opened: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(info.outputPath(`${name}.gcode`));
  const browser = normalize(readFileSync(info.outputPath(`${name}.gcode`), "utf8"), "Ares");
  writeFileSync(info.outputPath(`${name}.normalized.gcode`), browser);
  for (const leg of ["official", "seeded"] as const) {
    const native = orcaPlate(project, 1, leg, opened);
    test.skip(native === null, `${leg} OrcaSlicer unavailable`);
    writeFileSync(info.outputPath(`${name}-${leg}.normalized.gcode`), native!);
    expect(browser === native, `${name} equals ${leg} OrcaSlicer`).toBe(true);
  }
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
}

for (const item of FIELDS) {
  test(`${item.key} on one object saves on that object only and slices like OrcaSlicer`, async ({ page }, info) => {
    test.setTimeout(300_000);
    const opened = await openTarget(page, info);
    await setFields(page, [item]);
    expect(await savedKeys(page, info, item.key)).toEqual(edited([item]));
    await expectOrcaSlice(page, info, item.key, reference(info, item.key, [item]), opened);
  });
}

test("the Frequent fields together slice like OrcaSlicer", async ({ page }, info) => {
  test.setTimeout(300_000);
  const opened = await openTarget(page, info);
  await setFields(page, FIELDS);
  expect(await savedKeys(page, info, "frequent")).toEqual(edited(FIELDS));
  await expectOrcaSlice(page, info, "frequent", reference(info, "frequent", FIELDS), opened);
});

test("revert, undo and Reset Options return the object to the global values", async ({ page }, info) => {
  test.setTimeout(300_000);
  const opened = await openTarget(page, info);
  await setFields(page, FIELDS);
  const [layer, density, walls] = FIELDS;

  // The back-to-system arrow erases one key (Tab.cpp:4009-4030).
  await scope(page).getByRole("button", { name: "Revert wall_loops", exact: true }).click();
  await expect(field(page, walls)).toHaveValue(walls.global);
  expect(await savedKeys(page, info, "reverted")).toEqual(edited([layer, density]));
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field(page, walls)).toHaveValue(walls.text);
  expect(await savedKeys(page, info, "undone")).toEqual(edited(FIELDS));

  await scope(page).getByRole("button", { name: "Reset Options", exact: true }).click();
  for (const item of FIELDS) await expect(field(page, item)).toHaveValue(item.global);
  expect(await savedKeys(page, info, "reset")).toEqual(inherited);
  await expectOrcaSlice(page, info, "reset", reference(info, "reset", []), opened);
});
