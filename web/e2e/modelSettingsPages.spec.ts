// Object, part and height range settings pages: object/part/range keys, core rule dialogs,
// one-step undo, save metadata and reset to inheritance (Tab.cpp:3927-4081, 4336-4382).
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const overhangFixture = `${root}tests/parity/prepare-object-support/two-overhangs.3mf`;
const modifierFixture = `${root}tests/parity/object-layer-ranges/modifier-range.3mf`;
const h2dFixture = `${root}tests/parity/nozzle-id-diameters/h2d-canonical-startup.3mf`;

const status = (page: Page) => page.getByTestId("status");
const tree = (page: Page) => page.getByTestId("object-list");
const scope = (page: Page) => page.getByTestId("object-process-settings");

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openObjectScope(page: Page) {
  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await expect(scope(page)).toBeVisible();
}

async function saveProject(page: Page, info: TestInfo, name: string) {
  const path = info.outputPath(`${name}.3mf`);
  await downloadProjectFile(page, path);
  return path;
}

function xmlOf(file: string, member: string) {
  return strFromU8(unzipSync(readFileSync(file))[member]);
}

function objectMetadata(xml: string) {
  return Object.fromEntries(
    [...xml.matchAll(/<object id="\d+"[^>]*>([\s\S]*?)<\/object>/g)].map((match) => {
      const body = match[1];
      const name = /<metadata key="name" value="([^"]*)"\s*\/>/.exec(body)?.[1] ?? "";
      const keys = Object.fromEntries(
        [...body.matchAll(/<metadata key="([^"]+)" value="([^"]*)"\s*\/>/g)].map((item) => [item[1], item[2]]),
      );
      return [name, keys];
    }),
  );
}

function partMetadata(xml: string, name: string) {
  const part = [...xml.matchAll(/<part\b[^>]*>([\s\S]*?)<\/part>/g)]
    .map((match) => match[1])
    .find((body) => body.includes(`value="${name}"`));
  if (!part) return undefined;
  return Object.fromEntries(
    [...part.matchAll(/<metadata key="([^"]+)" value="([^"]*)"\s*\/>/g)].map((item) => [item[1], item[2]]),
  );
}

function rangeOptions(xml: string) {
  const options = [...xml.matchAll(/<option opt_key="([^"]+)">([^<]*)<\/option>/g)].map((item) => [item[1], item[2]]);
  return Object.fromEntries(options);
}

test("object layer height rule corrects inside the edit's undo step and saves", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, overhangFixture);
  await tree(page).getByText("Support target", { exact: true }).click();
  await openObjectScope(page);
  await expect(scope(page).getByRole("tab", { name: "Frequent" })).toBeVisible();
  const field = scope(page).getByRole("textbox", { name: "layer_height", exact: true });
  await expect(field).toHaveValue("0.2");
  await field.fill("0.01");
  await field.press("Enter");
  const dialog = page.getByTestId("config-rules-dialog");
  await expect(dialog).toContainText("0.08 mm");
  await dialog.getByRole("button", { name: "Adjust", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(field).toHaveValue("0.08");
  expect(
    objectMetadata(xmlOf(await saveProject(page, info, "adjusted"), "Metadata/model_settings.config"))[
      "Support target"
    ],
  ).toMatchObject({
    layer_height: "0.08",
  });

  await scope(page).locator(".process-edited").first().click();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field).toHaveValue("0.2");
  expect(
    objectMetadata(xmlOf(await saveProject(page, info, "undone"), "Metadata/model_settings.config"))["Support target"],
  ).not.toHaveProperty("layer_height");
});

test("part page edits only its region keys, reverts and resets to inheritance", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, modifierFixture);
  await tree(page).getByText("cube10.stl", { exact: true }).click();
  await tree(page).getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByText("epsilon-modifier", { exact: true }).click();
  await openObjectScope(page);
  await expect(scope(page).getByRole("tab", { name: "Frequent" })).toBeVisible();
  await expect(scope(page).getByRole("textbox", { name: "layer_height", exact: true })).toHaveCount(0);
  const walls = scope(page).getByRole("spinbutton", { name: "wall_loops", exact: true });
  await expect(walls).toHaveValue("4");
  await walls.fill("6");
  await walls.press("Enter");
  await expect(walls).toHaveValue("6");
  let xml = xmlOf(await saveProject(page, info, "part-edited"), "Metadata/model_settings.config");
  expect(partMetadata(xml, "epsilon-modifier")).toMatchObject({ wall_loops: "6" });

  await scope(page).locator(".process-edited").first().click();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(walls).toHaveValue("4");

  await scope(page).getByRole("button", { name: "Reset Options", exact: true }).click();
  await expect(walls).toHaveValue("2");
  await expect(scope(page).getByRole("button", { name: "Reset Options", exact: true })).toBeDisabled();
  xml = xmlOf(await saveProject(page, info, "part-reset"), "Metadata/model_settings.config");
  expect(partMetadata(xml, "epsilon-modifier")).not.toHaveProperty("wall_loops");
});

test("height range page rule, undo and saved layer range options", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, modifierFixture);
  await tree(page).getByText("cube10.stl", { exact: true }).click();
  await tree(page).getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByText("Range 0.30-0.60 (mm)", { exact: true }).click();
  await openObjectScope(page);
  await expect(scope(page).getByRole("tab", { name: "Frequent" })).toBeVisible();
  const field = scope(page).getByRole("textbox", { name: "layer_height", exact: true });
  await expect(field).toHaveValue("0.2");
  await field.fill("0.01");
  await field.press("Enter");
  const dialog = page.getByTestId("config-rules-dialog");
  await expect(dialog).toContainText("0.08 mm");
  await dialog.getByRole("button", { name: "Adjust", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(field).toHaveValue("0.08");
  const saved = await saveProject(page, info, "range-adjusted");
  expect(rangeOptions(xmlOf(saved, "Metadata/layer_config_ranges.xml"))).toMatchObject({ layer_height: "0.08" });

  await scope(page).locator(".process-edited").first().click();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field).toHaveValue("0.2");
  const undone = await saveProject(page, info, "range-undone");
  expect(rangeOptions(xmlOf(undone, "Metadata/layer_config_ranges.xml"))).toMatchObject({ layer_height: "0.2" });
});

function derivedFixture(
  info: TestInfo,
  source: string,
  name: string,
  change: (files: ReturnType<typeof unzipSync>) => void,
) {
  const files = unzipSync(readFileSync(source));
  change(files);
  const path = info.outputPath(name);
  writeFileSync(path, zipSync(files));
  return path;
}

async function advancedMode(page: Page) {
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const { width, height } = (await mode.boundingBox())!;
  await mode.click({ position: { x: width / 2, y: height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Advanced settings");
}

test("an edit equal to the inherited value stays stored and marked", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, overhangFixture);
  await tree(page).getByText("Support target", { exact: true }).click();
  await openObjectScope(page);
  const walls = scope(page).getByRole("spinbutton", { name: "wall_loops", exact: true });
  await expect(walls).toHaveValue("2");
  await walls.fill("4");
  await walls.press("Enter");
  await expect(scope(page).getByText("Overridden", { exact: true })).toBeVisible();
  await walls.fill("2");
  await walls.press("Enter");
  await expect(scope(page).getByText("Overridden", { exact: true })).toBeVisible();
  await expect(scope(page).getByRole("button", { name: "Revert wall_loops", exact: true })).toBeVisible();
  let xml = xmlOf(await saveProject(page, info, "equal"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["Support target"]).toMatchObject({ wall_loops: "2" });

  await scope(page).getByRole("button", { name: "Revert wall_loops", exact: true }).click();
  await expect(scope(page).getByText("Inherited", { exact: true })).toBeVisible();
  xml = xmlOf(await saveProject(page, info, "equal-reverted"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["Support target"]).not.toHaveProperty("wall_loops");
});

test("a nozzle vector slot stores nil in the other slots and reverts to nil", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, h2dFixture);
  await advancedMode(page);
  await tree(page).getByText("cube10.stl", { exact: true }).click();
  await openObjectScope(page);
  await scope(page).getByRole("tab", { name: "Speed", exact: true }).click();
  const radios = scope(page).getByRole("radiogroup", { name: "Extruder variant", exact: true }).getByRole("radio");
  await expect(radios).toHaveCount(2);
  await radios.nth(1).click();
  const field = scope(page).getByRole("textbox", { name: "outer_wall_speed", exact: true });
  await expect(field).toHaveValue("200");
  await field.fill("50");
  await field.press("Enter");
  await expect(field).toHaveValue("50");
  await expect(scope(page).getByRole("button", { name: "Revert outer_wall_speed", exact: true })).toBeVisible();
  let xml = xmlOf(await saveProject(page, info, "vector"), "Metadata/model_settings.config");
  const saved = objectMetadata(xml)["cube10.stl"].outer_wall_speed;
  expect(saved).toBeDefined();
  const slots = saved.split(",");
  expect(slots[3]).toBe("50");
  expect(slots.filter((_, index) => index !== 3).every((value) => value === "nil")).toBe(true);

  await scope(page).getByRole("button", { name: "Revert outer_wall_speed", exact: true }).click();
  await expect(field).toHaveValue("200");
  await expect(scope(page).getByText("Inherited", { exact: true })).toBeVisible();
  await expect(scope(page).getByRole("button", { name: "Revert outer_wall_speed", exact: true })).toHaveCount(0);
  xml = xmlOf(await saveProject(page, info, "vector-reverted"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["cube10.stl"]).not.toHaveProperty("outer_wall_speed");
});

test("a part inherits the object vector slot by slot over the global vector", async ({ page }, info) => {
  test.setTimeout(120_000);
  const fixture = derivedFixture(info, modifierFixture, "h2d-part.3mf", (files) => {
    const h2d = unzipSync(readFileSync(h2dFixture));
    files["Metadata/project_settings.config"] = h2d["Metadata/project_settings.config"];
    const xml = strFromU8(files["Metadata/model_settings.config"]);
    files["Metadata/model_settings.config"] = strToU8(
      xml.replace(
        '    <metadata key="extruder" value="1"/>',
        '    <metadata key="extruder" value="1"/>\n    <metadata key="outer_wall_speed" value="nil,nil,nil,50,nil,nil,nil"/>',
      ),
    );
  });
  await open(page, fixture);
  await advancedMode(page);
  await tree(page).getByText("cube10.stl", { exact: true }).click();
  await tree(page).getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByText("epsilon-modifier", { exact: true }).click();
  await openObjectScope(page);
  await scope(page).getByRole("tab", { name: "Speed", exact: true }).click();
  const radios = scope(page).getByRole("radiogroup", { name: "Extruder variant", exact: true }).getByRole("radio");
  await expect(radios).toHaveCount(2);
  const field = scope(page).getByRole("textbox", { name: "outer_wall_speed", exact: true });
  await expect(field).toHaveValue("200");
  await radios.nth(1).click();
  await expect(field).toHaveValue("50");
});

test("plate spiral mode reaches the object page rules", async ({ page }, info) => {
  test.setTimeout(120_000);
  const fixture = derivedFixture(info, overhangFixture, "spiral-plate.3mf", (files) => {
    const xml = strFromU8(files["Metadata/model_settings.config"]);
    files["Metadata/model_settings.config"] = strToU8(
      xml.replace(
        '<metadata key="plater_id" value="1" />',
        '<metadata key="plater_id" value="1" />\n    <metadata key="spiral_mode" value="true" />',
      ),
    );
  });
  await open(page, fixture);
  await advancedMode(page);
  await tree(page).getByText("Support target", { exact: true }).click();
  await openObjectScope(page);
  await scope(page).getByRole("tab", { name: "Quality", exact: true }).click();
  const slope = scope(page).getByRole("combobox", { name: "seam_slope_type", exact: true });
  await expect(slope).toBeDisabled();
  await expect(slope).toHaveAttribute(
    "title",
    /^Scarf seams are unavailable in spiral vase mode and for belt printers\.\n\n/,
  );
});

test("X1C object and part vector slots keep the other nozzle variants nil", async ({ page }, info) => {
  test.setTimeout(180_000);
  await open(page, overhangFixture);
  await advancedMode(page);
  await tree(page).getByText("Support target", { exact: true }).click();
  await openObjectScope(page);
  await scope(page).getByRole("tab", { name: "Speed", exact: true }).click();
  const objectField = scope(page).getByRole("textbox", { name: "outer_wall_speed", exact: true });
  await expect(objectField).toHaveValue("200");
  await objectField.fill("180");
  await objectField.press("Enter");
  await expect(objectField).toHaveValue("180");
  const objectXml = xmlOf(await saveProject(page, info, "x1c-object-vector"), "Metadata/model_settings.config");
  expect(objectMetadata(objectXml)["Support target"].outer_wall_speed).toBe("180,nil");

  const partFixture = derivedFixture(info, modifierFixture, "x1c-part-vector.3mf", (files) => {
    const settings = JSON.parse(strFromU8(files["Metadata/project_settings.config"]));
    settings.outer_wall_speed = ["200", "350"];
    files["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  });
  await open(page, partFixture);
  await advancedMode(page);
  await tree(page).getByText("cube10.stl", { exact: true }).click();
  await tree(page).getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByText("epsilon-modifier", { exact: true }).click();
  await openObjectScope(page);
  await scope(page).getByRole("tab", { name: "Speed", exact: true }).click();
  const partField = scope(page).getByRole("textbox", { name: "outer_wall_speed", exact: true });
  await expect(partField).toHaveValue("200");
  await partField.fill("180");
  await partField.press("Enter");
  await expect(partField).toHaveValue("180");
  const partXml = xmlOf(await saveProject(page, info, "x1c-part-vector-saved"), "Metadata/model_settings.config");
  expect(partMetadata(partXml, "epsilon-modifier")?.outer_wall_speed).toBe("180,nil");
});

test("settings pages are remembered per tab across selection clear and Global/Objects", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, overhangFixture);
  await advancedMode(page);
  const target = tree(page).getByRole("treeitem").filter({ hasText: "Support target" }).first();
  await target.click();
  const tabs = page.locator(".process-tabs");
  await tabs.getByRole("tab", { name: "Speed", exact: true }).click();
  await expect(tabs.getByRole("tab", { name: "Speed", exact: true })).toHaveAttribute("aria-selected", "true");

  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await expect(scope(page)).toBeVisible();
  await tabs.getByRole("tab", { name: "Support", exact: true }).click();
  await expect(tabs.getByRole("tab", { name: "Support", exact: true })).toHaveAttribute("aria-selected", "true");

  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await expect(scope(page)).toHaveCount(0);
  await expect(tabs.getByRole("tab", { name: "Speed", exact: true })).toHaveAttribute("aria-selected", "true");

  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await expect(scope(page)).toBeVisible();
  await expect(tabs.getByRole("tab", { name: "Support", exact: true })).toHaveAttribute("aria-selected", "true");

  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").first().boundingBox())!;
  await page.mouse.click(box.x + 20, box.y + 20, { button: "right" });
  await expect(target).toHaveAttribute("aria-selected", "false");
  await target.click();
  await expect(scope(page)).toBeVisible();
  await expect(tabs.getByRole("tab", { name: "Support", exact: true })).toHaveAttribute("aria-selected", "true");
});
