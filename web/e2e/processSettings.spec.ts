// Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`,
// `GUI_Factories.cpp:2529-2544`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { downloadProjectFile } from "./projectDownload";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const TWO = "tests/parity/prepare-object-support/two-overhangs.3mf";
const list = (page: Page) => page.getByTestId("object-list");

test("Copy/Paste Process Settings menu entries follow the clipboard item kind", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "two-overhangs.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${TWO}`)));
  await list(page).getByText("Support target", { exact: true }).click({ button: "right" });
  let menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Copy Process Settings", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true })).toBeDisabled();
  await menu.getByRole("menuitem", { name: "Copy Process Settings", exact: true }).click();

  await list(page).getByText("Support control", { exact: true }).click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  const paste = menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true });
  await expect(paste).toBeEnabled();
  await paste.click();
  await expect(menu).toHaveCount(0);

  await list(page).getByText("Support control", { exact: true }).click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
});

const scope = (page: Page) => page.getByTestId("object-process-settings");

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

function savedMetadata(path: string) {
  return objectMetadata(strFromU8(unzipSync(readFileSync(path))["Metadata/model_settings.config"]));
}

async function setObjectValue(page: Page, object: string, key: string, role: "textbox" | "spinbutton", value: string) {
  const row = list(page).getByText(object, { exact: true });
  const selected = await row.evaluate((element) => element.closest('[role="treeitem"]')?.getAttribute("aria-selected"));
  if (selected !== "true") await row.click();
  const button = page.getByRole("button", { name: "Object process settings", exact: true });
  if ((await scope(page).count()) === 0) await button.click();
  const field = scope(page).getByRole(role, { name: key, exact: true });
  await field.fill(value);
  await field.press("Enter");
  await expect(field).toHaveValue(value);
}

async function openProjectFile(page: Page, path: string, name: string) {
  await page.getByTestId("project-input").setInputFiles(path);
  const save = page.getByRole("alertdialog", { name: "Ares - Save" });
  try {
    await save.waitFor({ state: "visible", timeout: 2000 });
    await save.getByRole("button", { name: "No", exact: true }).click();
  } catch {}
  await expect(page.locator(".titlebar-title")).toContainText(name, { timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function copyFrom(page: Page, name: string) {
  await list(page).getByText(name, { exact: true }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Copy Process Settings", exact: true })
    .click();
}

async function pasteInto(page: Page, name: string) {
  await list(page).getByText(name, { exact: true }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Paste Process Settings", exact: true })
    .click();
}

test("Copy/Paste Process Settings applies the values, clears other keys, keeps extruder, invalidates the slice and undoes once", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const files = unzipSync(readFileSync(`${repositoryRoot}${TWO}`));
  let xml = strFromU8(files["Metadata/model_settings.config"]);
  const marker = '<metadata key="name" value="Support control" />';
  const at = xml.indexOf(marker);
  const extruder = xml.indexOf('<metadata key="extruder" value="1" />', at);
  xml = `${xml.slice(0, extruder)}<metadata key="extruder" value="2" />${xml.slice(extruder + '<metadata key="extruder" value="1" />'.length)}`;
  files["Metadata/model_settings.config"] = strToU8(xml);
  await openApp(page);
  await importAppFixture(page, "two-overhangs.3mf", Buffer.from(zipSync(files)));

  await setObjectValue(page, "Support target", "wall_loops", "spinbutton", "4");
  await setObjectValue(page, "Support target", "sparse_infill_density", "textbox", "40");
  await setObjectValue(page, "Support control", "layer_height", "textbox", "0.12");
  await setObjectValue(page, "Support control", "wall_loops", "spinbutton", "6");
  await setObjectValue(page, "Support control", "sparse_infill_density", "textbox", "25");

  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await copyFrom(page, "Support target");
  await pasteInto(page, "Support control");
  await expect(scope(page).getByRole("spinbutton", { name: "wall_loops", exact: true })).toHaveValue("4");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.locator(".titlebar-title")).toContainText("*");
  const pasted = info.outputPath("pasted.3mf");
  await downloadProjectFile(page, pasted);
  expect(savedMetadata(pasted)["Support control"]).toMatchObject({
    wall_loops: "4",
    sparse_infill_density: "40%",
    extruder: "1",
  });
  expect(savedMetadata(pasted)["Support control"]).not.toHaveProperty("layer_height");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Redo", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
  const undone = info.outputPath("undone.3mf");
  await downloadProjectFile(page, undone);
  expect(savedMetadata(undone)["Support control"]).toMatchObject({
    wall_loops: "6",
    sparse_infill_density: "25%",
    layer_height: "0.12",
    extruder: "1",
  });
});

test("Copy/Paste Process Settings keeps the clipboard across projects and pastes into two selected objects", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  await openApp(page);
  await openProjectFile(page, `${repositoryRoot}${TWO}`, "two-overhangs.3mf");
  await setObjectValue(page, "Support target", "wall_loops", "spinbutton", "4");
  await copyFrom(page, "Support target");
  await openProjectFile(page, `${repositoryRoot}tests/parity/print-object-centering/single.3mf`, "single.3mf");
  const object = list(page).locator(".object-row[data-object-id]").first();
  await object.click({ button: "right" });
  const paste = page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Paste Process Settings", exact: true });
  await expect(paste).toBeEnabled();
  await paste.click();
  const next = info.outputPath("next-project.3mf");
  await downloadProjectFile(page, next);
  expect(Object.values(savedMetadata(next))[0]).toMatchObject({ wall_loops: "4" });

  await openProjectFile(page, `${repositoryRoot}${TWO}`, "two-overhangs.3mf");
  await setObjectValue(page, "Support target", "wall_loops", "spinbutton", "4");
  await copyFrom(page, "Support target");
  const rows = list(page).locator(".object-row[data-object-id]");
  await page.keyboard.press("Escape");
  await rows.nth(0).click();
  await rows.nth(1).click({ modifiers: ["Control"] });
  await expect(rows.nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rows.nth(1)).toHaveAttribute("aria-selected", "true");
  await rows.nth(0).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Copy Process Settings", exact: true })).toBeDisabled();
  await menu.getByRole("menuitem", { name: "Paste Process Settings", exact: true }).click();
  const both = info.outputPath("both.3mf");
  await downloadProjectFile(page, both);
  const metadata = savedMetadata(both);
  expect(metadata["Support target"]).toMatchObject({ wall_loops: "4" });
  expect(metadata["Support control"]).toMatchObject({ wall_loops: "4" });
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Redo", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
  const undoBoth = info.outputPath("undo-both.3mf");
  await downloadProjectFile(page, undoBoth);
  expect(savedMetadata(undoBoth)["Support target"]).toMatchObject({ wall_loops: "4" });
  expect(savedMetadata(undoBoth)["Support control"]).not.toHaveProperty("wall_loops");
});
