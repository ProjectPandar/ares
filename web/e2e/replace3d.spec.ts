// Object menu Replace 3D file (`GUI_Factories.cpp:1125-1131,1439-1455`, `Plater.cpp:11829-11925`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const NEGATIVE = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const TETRA = `${repositoryRoot}tests/parity/irregular-tetrahedron.stl`;
const list = (page: Page) => page.getByTestId("object-list");

async function replaceFromMenu(
  page: Page,
  row: ReturnType<typeof list>,
  file: string | { name: string; mimeType: string; buffer: Buffer },
) {
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "More", exact: true }).click();
  const more = page.getByRole("menu", { name: "More" });
  await expect(more.getByRole("menuitem", { name: "Replace 3D file...", exact: true })).toBeEnabled();
  const [chooser] = await Promise.all([
    page.waitForEvent("filechooser"),
    more.getByRole("menuitem", { name: "Replace 3D file...", exact: true }).click(),
  ]);
  await chooser.setFiles(file);
}

test("Replace 3D file replaces one part, keeps the other parts and undoes once", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  await list(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  const objectMenu = page.getByRole("menu", { name: "Object menu" });
  await objectMenu.getByRole("menuitem", { name: "More", exact: true }).click();
  const more = page.getByRole("menu", { name: "More" });
  await expect(more.getByRole("menuitem", { name: "Replace 3D file...", exact: true })).toBeDisabled();
  await expect(more.getByRole("menuitem", { name: "Export as one STL...", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
  const toggle = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const part = list(page).locator(".object-row.object-part").filter({ hasText: "base-box.stl" }).first();
  await replaceFromMenu(page, part, TETRA);
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.map(({ name }) => name))
    .toEqual(["irregular-tetrahedron.stl", "overlay-box.stl", "negative"]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.map(({ name }) => name))
    .toEqual(["base-box.stl", "overlay-box.stl", "negative"]);
});

test("Replace 3D file reports more than one volume and nothing changes", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const before = await uiProbe(page);
  const toggle = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const part = list(page).locator(".object-row.object-part").filter({ hasText: "base-box.stl" }).first();
  await replaceFromMenu(page, part, `${repositoryRoot}${NEGATIVE}`);
  const dialog = page.getByRole("dialog", { name: "Error during replacement" });
  await expect(dialog).toContainText("Unable to replace with more than one volume");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await uiProbe(page)).toEqual(before);
});

test("Replace 3D file with a broken STL reports the import error and adds no undo step", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const before = await uiProbe(page);
  const toggle = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const part = list(page).locator(".object-row.object-part").filter({ hasText: "base-box.stl" }).first();
  await replaceFromMenu(page, part, {
    name: "broken.stl",
    mimeType: "model/stl",
    buffer: Buffer.from("not an STL"),
  });
  await expect(page.getByTestId("status")).toContainText("Import failed", {
    timeout: 60_000,
  });
  expect(await uiProbe(page)).toEqual(before);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
});

test("Replace 3D file cancelled in the STEP mesh dialog changes nothing", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const before = await uiProbe(page);
  const toggle = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const part = list(page).locator(".object-row.object-part").filter({ hasText: "base-box.stl" }).first();
  await replaceFromMenu(
    page,
    part,
    `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/security_classification.step`,
  );
  const dialog = page.getByRole("dialog", {
    name: "STEP file import parameters",
    exact: true,
  });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByTestId("step-facet-count")).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await uiProbe(page)).toEqual(before);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
});
