import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { chooseProjectDrop, projectDropDialog } from "./projectDrop";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const CUBE = readFileSync(`${root}tests/parity/cube10.stl`);
const PRISMS = `${root}tests/parity/arachne/default-prisms.3mf`;
const FILAMENTS = ["Bambu PLA Basic @BBL P1S 0.4 nozzle", "Bambu PLA Matte @BBL P1S 0.4 nozzle"];

async function seed(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
      installedFilaments: FILAMENTS,
      printer: "Bambu Lab P1S 0.4 nozzle",
      printers: {
        "Bambu Lab P1S 0.4 nozzle": { filaments: [FILAMENTS[0]], process: "0.20mm Standard @BBL X1C" },
      },
    },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab P1S 0.4 nozzle",
    { timeout: 60_000 },
  );
}

const objectRows = (page: Page) => page.getByTestId("object-list").locator('[role="treeitem"][data-object-id]');
const rowIds = (page: Page) =>
  objectRows(page).evaluateAll((items) => items.map((item) => item.getAttribute("data-object-id")!));
const selectedIds = (page: Page) =>
  objectRows(page).evaluateAll((items) =>
    items
      .filter((item) => item.getAttribute("aria-selected") === "true")
      .map((item) => item.getAttribute("data-object-id")!),
  );

async function waitReady(page: Page) {
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const stlFiles = (...names: string[]) =>
  names.map((name) => ({ name, mimeType: "model/stl", buffer: Buffer.from(CUBE) }));

test("one STL on the empty page has its only object row selected", async ({ page }) => {
  test.setTimeout(120_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(stlFiles("a.stl"));
  await waitReady(page);
  const ids = await rowIds(page);
  expect(ids).toHaveLength(1);
  await expect.poll(() => selectedIds(page)).toEqual(ids);
});

test("two STL objects on an empty page are both selected", async ({ page }) => {
  test.setTimeout(120_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(stlFiles("a.stl", "b.stl"));
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await waitReady(page);
  const ids = await rowIds(page);
  expect(ids).toHaveLength(2);
  await expect.poll(() => selectedIds(page)).toEqual(ids);
});

test("a 3MF imported as geometry selects all newly added objects only", async ({ page }) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await waitReady(page);
  const before = await rowIds(page);
  expect(before).toHaveLength(3);
  await expect.poll(() => selectedIds(page)).toEqual([]);

  await page.getByTestId("import-input").setInputFiles(PRISMS);
  const drop = projectDropDialog(page);
  await expect(drop).toBeVisible();
  await chooseProjectDrop(page, "Import geometry only");
  await waitReady(page);
  const after = await rowIds(page);
  expect(after).toHaveLength(6);
  const added = after.filter((id) => !before.includes(id));
  expect(added).toHaveLength(3);
  await expect.poll(() => selectedIds(page)).toEqual(added);
});

test("opening a project selects no object", async ({ page }) => {
  test.setTimeout(120_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await waitReady(page);
  const ids = await rowIds(page);
  expect(ids).toHaveLength(3);
  await expect.poll(() => selectedIds(page)).toEqual([]);
});

test("STL parts joined to one object on an empty page select that object", async ({ page }) => {
  test.setTimeout(120_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(stlFiles("base.stl", "upper.stl"));
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "Yes", exact: true }).click();
  await waitReady(page);
  const ids = await rowIds(page);
  expect(ids).toHaveLength(1);
  await expect.poll(() => selectedIds(page)).toEqual(ids);
});

test("undo restores the previous selection and redo restores the loaded objects", async ({ page }) => {
  test.setTimeout(120_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(stlFiles("a.stl", "b.stl"));
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await waitReady(page);
  const ids = await rowIds(page);
  expect(ids).toHaveLength(2);
  await expect.poll(() => selectedIds(page)).toEqual(ids);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => objectRows(page).count(), { timeout: 60_000 }).toBe(0);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(() => rowIds(page), { timeout: 60_000 }).toEqual(ids);
  await expect.poll(() => selectedIds(page)).toEqual(ids);
});
