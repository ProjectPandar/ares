// Object, part and height range settings pages: object/part/range keys, core rule dialogs,
// one-step undo, save metadata and reset to inheritance (Tab.cpp:3927-4081, 4336-4382).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const overhangFixture = `${root}tests/parity/prepare-object-support/two-overhangs.3mf`;
const modifierFixture = `${root}tests/parity/object-layer-ranges/modifier-range.3mf`;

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
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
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
