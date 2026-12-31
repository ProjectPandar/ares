import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const NEGATIVE = "tests/parity/saved-nonordinary-volumes/negative.3mf";

const labels = [
  "Orca Cube",
  "OrcaSliced Combo",
  "Orca Badge",
  "Orca Tolerance Test",
  "3DBenchy",
  "Cali Cat",
  "Autodesk FDM Test",
  "Voron Cube",
  "Stanford Bunny",
  "Orca String Hell",
];

async function openDefaultMenu(page: Page) {
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  return page.getByRole("menu", { name: "Default menu", exact: true });
}

test("Add Handy models loads a bundled model on demand with its file name and undo step", async ({ page }) => {
  test.setTimeout(300_000);
  const requested: string[] = [];
  page.on("request", (request) => {
    const marker = "/handy-models/";
    if (request.url().includes(marker)) requested.push(decodeURIComponent(request.url().split(marker)[1]!));
  });
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  expect(requested).toEqual([]);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem", { name: /^Plate 1\b/ }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Delete All", exact: true })
    .click();
  await expect(page.getByTestId("object-count")).toHaveText("0");
  const menu = await openDefaultMenu(page);
  await menu.getByRole("menuitem", { name: "Add Handy models" }).click();
  const submenu = page.getByRole("menu", { name: "Add Handy models", exact: true });
  await expect(submenu.getByRole("menuitem")).toHaveText(labels);
  expect(requested).toEqual([]);
  await submenu.getByRole("menuitem", { name: "Cali Cat", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  expect(requested).toEqual(["calicat.drc"]);
  await expect(page.getByTestId("object-list")).toContainText("calicat.drc");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByTestId("object-count")).toHaveText("0");
});

test("Plate menu offers Add Handy models in source order and loads its model", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem", { name: /^Plate 1\b/ }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Plate menu", exact: true });
  const names = await menu
    .getByRole("menuitem")
    .evaluateAll((items) =>
      items.map((item) => (item.querySelector(".menu-label")?.textContent ?? item.textContent ?? "").trim()),
    );
  expect(names.slice(-3)).toEqual(["Add Primitive", "Add Handy models", "Add Models"]);
  await menu.getByRole("menuitem", { name: "Add Handy models" }).click();
  const submenu = page.getByRole("menu", { name: "Add Handy models", exact: true });
  await expect(submenu.getByRole("menuitem")).toHaveText(labels);
  await submenu.getByRole("menuitem", { name: "Orca Badge", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-list")).toContainText("OrcaSlicer Badge Horizontal");
});
