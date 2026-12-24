// Assemble (`ObjectList::merge(true)`, `docs/architecture/web-plate-assemble.md`).
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-assemble/", import.meta.url));
const TWO_OBJECTS = "tests/parity/planar-cut/align-front-two-objects.3mf";
const ORDER = "tests/parity/planar-cut/assemble-order.3mf";
const ctrl = "ControlOrMeta";
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");

async function load(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function translations(page: Page) {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { instances: { matrix: number[] }[] }[];
  };
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
}

test.beforeEach(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

test("Assemble merges the selected objects into one multipart Assembly object and undoes once", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, TWO_OBJECTS);
  await expect(rows(page)).toHaveCount(3); // Plate 1 and its two objects
  await rows(page).nth(1).click();
  await rows(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await rows(page).nth(2).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Assemble", exact: true }).click();
  await expect(rows(page)).toHaveCount(2); // Plate 1 and Assembly
  await expect(rows(page).nth(1)).toContainText("Assembly");
  // Union box x 55..225, y 43..87, z 0..12 -> centered instance offset (140,65,6).
  await expect.poll(() => translations(page)).toEqual([[[140, 65, 6]]]);

  await rows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  await expect(rows(page)).toHaveCount(4); // Assembly and its two parts
  const saved = await (async () => {
    await page.getByRole("link", { name: "Prepare" }).click();
    await page.getByRole("button", { name: "File", exact: true }).click();
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
    ]);
    const path = `${artifacts}assembly.3mf`;
    await download.saveAs(path);
    return path;
  })();
  const settings = strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
  expect(settings).toContain('<metadata key="name" value="Assembly"/>');

  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[200, 80, 6]]]);
  await page.keyboard.press(`${ctrl}+y`);
  await expect.poll(() => translations(page)).toEqual([[[140, 65, 6]]]);
});

test("Assemble takes the lower row first but the first list object wins settings and part order", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, ORDER);
  await expect(rows(page)).toHaveCount(3); // Plate 1 and its two objects
  await rows(page).nth(2).click();
  await rows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await rows(page).nth(2).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Assemble", exact: true }).click();
  await expect(rows(page)).toHaveCount(2);
  await expect.poll(() => translations(page)).toEqual([[[140, 65, 6]]]);
  const saved = await (async () => {
    await page.getByRole("button", { name: "File", exact: true }).click();
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
    ]);
    const path = `${artifacts}order.3mf`;
    await download.saveAs(path);
    return path;
  })();
  const settings = strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
  expect(settings).toContain('<metadata key="wall_loops" value="3"/>');
  expect(settings).not.toContain('<metadata key="wall_loops" value="5"/>');
  const upper = settings.indexOf('<metadata key="name" value="upper-part"/>');
  const lower = settings.indexOf('<metadata key="name" value="lower-part"/>');
  expect(upper).toBeGreaterThanOrEqual(0);
  expect(lower).toBeGreaterThan(upper);
});
