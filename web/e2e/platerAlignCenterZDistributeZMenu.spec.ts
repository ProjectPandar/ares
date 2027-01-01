import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(
  new URL("../../target/web-e2e/plater-align-centerz-distributez-menu/", import.meta.url),
);
/** Three cut-prism objects on one plate, Auto-Drop off on every object. */
const FIXTURE = "tests/parity/planar-cut/align-centerz-distributez-three-objects.3mf";

type Probe = {
  objects: { instances: { matrix: number[] }[] }[];
  plates: number[][][];
};

/** Instance translations (column-major matrix elements 12..14) per object. */
const translations = async (page: Page) => {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe;
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
};

const plateMembership = async (page: Page) => {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe;
  return probe.plates;
};

async function loadFixture(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
}

/** Select all three objects in the object list (plain click, then Ctrl-clicks), then right-click the first. */
async function selectAllAndOpenMenu(page: Page) {
  const rows = page.getByTestId("object-list").getByRole("treeitem");
  // Plate row, then the three object rows in scene order.
  const first = rows.nth(1);
  const second = rows.nth(2);
  const third = rows.nth(3);
  await first.click();
  await expect(first).toHaveAttribute("aria-selected", "true");
  await page.keyboard.down("Control");
  await second.click();
  await third.click();
  await page.keyboard.up("Control");
  await expect(second).toHaveAttribute("aria-selected", "true");
  await expect(third).toHaveAttribute("aria-selected", "true");
  await first.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  return menu;
}

test.beforeEach(async () => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

// The multi-object menu's Align top-bottom center
// (GUI_Factories.cpp:2458, GLGizmoAlignment.cpp:136-228): every object
// moves on Z to the selection centre z -0.5, with no threshold.
test("Align top-bottom center through the object menu centers all three objects on Z", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  expect(await translations(page)).toEqual([[[80, 50, 4]], [[110, 95, -3]], [[200, 110, -5]]]);
  expect(await plateMembership(page)).toEqual([
    [
      [0, 0],
      [1, 0],
      [2, 0],
    ],
  ]);

  const menu = await selectAllAndOpenMenu(page);
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  await page
    .getByRole("menu", { name: "Align/Distribute", exact: true })
    .getByRole("menuitem", { name: "Align top-bottom center", exact: true })
    .click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => translations(page), { timeout: 30_000 })
    .toEqual([[[80, 50, -0.5]], [[110, 95, -0.5]], [[200, 110, -0.5]]]);
  expect(await plateMembership(page)).toEqual([
    [
      [0, 0],
      [1, 0],
      [2, 0],
    ],
  ]);
  await page.screenshot({ path: `${artifacts}align-center-z.png` });
});

// The multi-object menu's Distribute top-bottom
// (GUI_Factories.cpp:2447, GLGizmoAlignment.cpp:447-531): only the
// interior object moves on Z, to the equally spaced centre -0.5.
test("Distribute top-bottom through the object menu respaces only the interior object on Z", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  expect(await translations(page)).toEqual([[[80, 50, 4]], [[110, 95, -3]], [[200, 110, -5]]]);
  expect(await plateMembership(page)).toEqual([
    [
      [0, 0],
      [1, 0],
      [2, 0],
    ],
  ]);

  const menu = await selectAllAndOpenMenu(page);
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  await page
    .getByRole("menu", { name: "Align/Distribute", exact: true })
    .getByRole("menuitem", { name: "Distribute top-bottom", exact: true })
    .click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => translations(page), { timeout: 30_000 })
    .toEqual([[[80, 50, 4]], [[110, 95, -0.5]], [[200, 110, -5]]]);
  expect(await plateMembership(page)).toEqual([
    [
      [0, 0],
      [1, 0],
      [2, 0],
    ],
  ]);
  await page.screenshot({ path: `${artifacts}distribute-z.png` });
});
