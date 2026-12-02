import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

const fixture = fileURLToPath(new URL("../../tests/parity/prepare-object-support/two-overhangs.3mf", import.meta.url));

async function open(page: Page, file: string) {
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function save(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
  return path;
}

async function objectKeys(page: Page, file: string) {
  const member = unzipSync(readFileSync(file))["Metadata/model_settings.config"];
  return page.evaluate((xml) => {
    const config = new DOMParser().parseFromString(xml, "application/xml");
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
  }, strFromU8(member));
}

async function slice(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const pending = page.waitForEvent("download");
  await page.getByRole("button", { name: "Export G-code file", exact: true }).click();
  const path = info.outputPath(`${name}.gcode`);
  await (await pending).saveAs(path);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  return readFileSync(path, "utf8");
}

const inheritedKeys = { "Support target": { extruder: "1" }, "Support control": { extruder: "1" } };
const editedKeys = { ...inheritedKeys, "Support target": { extruder: "1", enable_support: "1" } };

function selectObject(page: Page, name: string) {
  return page.getByTestId("object-list").getByText(name, { exact: true }).click();
}

test("enable support on one object, reopen the saved override, and reset to inheritance", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await open(page, fixture);
  await selectObject(page, "Support target");
  const scope = page.getByRole("button", { name: "Object process settings", exact: true });
  await expect(scope).toBeEnabled();
  await scope.click();
  const support = page.getByRole("checkbox", { name: "Enable support", exact: true });
  const reset = page.getByRole("button", { name: "Reset Enable support", exact: true });
  await expect(support).not.toBeChecked();
  await expect(reset).toBeDisabled();
  await support.check();
  await expect(reset).toBeEnabled();
  const edited = await save(page, info, "enabled");
  expect(await objectKeys(page, edited)).toEqual(editedKeys);
  const gui = process.env.ARES_E2E_OBJECT_SUPPORT_GUI;
  if (gui) expect(await objectKeys(page, edited)).toEqual(await objectKeys(page, gui));

  await page.reload();
  await open(page, edited);
  await selectObject(page, "Support control");
  await scope.click();
  await expect(support).not.toBeChecked();
  await expect(reset).toBeDisabled();
  await selectObject(page, "Support target");
  await expect(support).toBeChecked();
  expect(await slice(page, info, "enabled")).toMatch(/^; (?:TYPE|FEATURE):\s*Support/m);

  await selectObject(page, "Support target");
  if (!(await support.isVisible())) await scope.click();
  await reset.click();
  await expect(support).not.toBeChecked();
  await expect(reset).toBeDisabled();
  expect(await objectKeys(page, await save(page, info, "reset"))).toEqual(inheritedKeys);
  expect(await slice(page, info, "reset")).not.toMatch(/^; (?:TYPE|FEATURE):\s*Support/m);
  await page.keyboard.press("ControlOrMeta+z");
  expect(await objectKeys(page, await save(page, info, "undo-reset"))).toEqual(editedKeys);
});
