import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { uiProbe } from "./platerOpsOracle";
import { openPainted } from "./colourPaintingProject";
import { downloadProjectFile } from "./projectDownload";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const CUBE = `${root}tests/parity/cube10.stl`;
const STEP = `${root}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;
const PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
    "Bambu Lab A1 mini": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4"] },
};
const FILAMENTS = [
  "Bambu PLA Basic @BBL P1S 0.4 nozzle",
  "Bambu PLA Basic @BBL X1C",
  "Bambu PLA Basic @BBL A1M",
  "Bambu PLA Matte @BBL P1S 0.4 nozzle",
];

async function seed(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: PRINTERS,
      installedFilaments: FILAMENTS,
      printer: "Bambu Lab P1S 0.4 nozzle",
      printers: {
        "Bambu Lab P1S 0.4 nozzle": { filaments: [FILAMENTS[0]], process: "0.20mm Standard @BBL X1C" },
        "Bambu Lab X1 Carbon 0.4 nozzle": { filaments: [FILAMENTS[1]], process: "0.20mm Standard @BBL X1C" },
        "Bambu Lab A1 mini 0.4 nozzle": { filaments: [FILAMENTS[2]], process: "0.20mm Standard @BBL A1M" },
      },
    },
  );
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Bambu Lab P1S 0.4 nozzle",
    { timeout: 60_000 },
  );
}

const objectsOf = async (page: Page) => (await uiProbe(page)).objects;

const shapeOf = (objects: Awaited<ReturnType<typeof objectsOf>>) =>
  objects.map((object) => ({
    name: object.name,
    instances: object.instances.map(({ matrix, printable, auto_drop }) => ({ matrix, printable, auto_drop })),
    painted: object.painted,
    volumes: object.volumes.map(({ name, type, matrix, digest }) => ({ name, type, matrix, digest })),
  }));

async function field(page: Page, name: string, value: string) {
  const input = page.getByRole("textbox", { name, exact: true });
  await input.fill(value);
  await input.press("Enter");
  await input.blur();
}

async function pickOther(page: Page, combo: string) {
  const button = page.getByRole("button", { name: combo, exact: true });
  const current = (await button.textContent())?.trim();
  await button.click();
  const options = page
    .getByRole("listbox", { name: combo, exact: true })
    .getByRole("group", { name: "System presets" })
    .getByRole("option");
  const names = await options.evaluateAll((items) =>
    items.map((item) => (item.getAttribute("aria-label") ?? item.textContent ?? "").trim()),
  );
  const index = names.findIndex((name) => name !== current);
  expect(index, `${combo} has another system preset (${names.join(" | ")})`).toBeGreaterThanOrEqual(0);
  const chosen = names[index];
  await options.nth(index).click();
  await expect(button).toContainText(chosen, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function pickPrinter(page: Page, model: string) {
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: model, exact: true }).click();
  await expect(printer).toHaveAttribute("title", new RegExp(model), { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function expectKept(page: Page, expected: Awaited<ReturnType<typeof objectsOf>>) {
  await expect
    .poll(async () => JSON.stringify(await objectsOf(page)), { timeout: 60_000 })
    .toBe(JSON.stringify(expected));
}

test("moved, rotated, scaled and pasted objects keep their state and undo across process, filament and printer changes", async ({
  page,
}, testInfo) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await field(page, "Position X", "60");
  await field(page, "Rotate (absolute) Z", "30");
  await field(page, "Scale X", "150");
  const single = await objectsOf(page);
  expect(single[0].instances[0].matrix[12]).toBeCloseTo(60, 2);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Copy", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Paste", exact: true }).click();
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);
  const edited = await objectsOf(page);

  await pickOther(page, "Process preset");
  await expectKept(page, edited);
  await pickOther(page, "Filament 1 preset");
  await expectKept(page, edited);
  await pickPrinter(page, "Bambu Lab X1 Carbon");
  await expectKept(page, edited);
  await pickPrinter(page, "Bambu Lab A1 mini");
  await expectKept(page, edited);

  const saved = testInfo.outputPath("edited.3mf");
  await downloadProjectFile(page, saved);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await objectsOf(page)).length).toBe(1);
  expect(await objectsOf(page)).toEqual(single);
  await expect
    .poll(async () => JSON.parse((await page.locator("[data-bed]").getAttribute("data-bed"))!).polygon)
    .toEqual([
      [0, 0],
      [180, 0],
      [180, 180],
      [0, 180],
    ]);

  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect
    .poll(async () => JSON.stringify(shapeOf(await objectsOf(page))), { timeout: 60_000 })
    .toBe(JSON.stringify(shapeOf(edited)));
});

test("a cut and an opened painted object keep their parts and paint across preset changes", async ({ page }) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  const panel = page.locator(".cut-panel");
  await panel.getByLabel("Cut position", { exact: true }).fill("5");
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(panel).toHaveCount(0);
  const cut = await objectsOf(page);
  expect(cut.length).toBeGreaterThan(0);
  await pickOther(page, "Process preset");
  await expectKept(page, cut);

  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  const painted = await objectsOf(page);
  expect(painted.some((object) => Object.values(object.painted).some(Boolean))).toBe(true);
  await pickOther(page, "Process preset");
  await expectKept(page, painted);
  await pickOther(page, "Filament 1 preset");
  await expectKept(page, painted);
});

test("a STEP and STL batch on the empty page keeps both objects after another printer", async ({ page }) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles([
    { name: "a.stl", buffer: readFileSync(CUBE), mimeType: "model/stl" },
    { name: "box.step", buffer: readFileSync(STEP), mimeType: "model/step" },
  ]);
  const step = page.getByRole("dialog", { name: "STEP file import parameters", exact: true });
  await expect(step).toBeVisible();
  await expect(step.getByRole("button", { name: "OK", exact: true })).toBeEnabled({ timeout: 30_000 });
  await step.getByRole("button", { name: "OK", exact: true }).click();
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);
  const batch = await objectsOf(page);
  await pickPrinter(page, "Bambu Lab A1 mini");
  await expectKept(page, batch);
});

test("a printer draft bed change moves an object to Outside and reverting brings it and a pasted copy back", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await field(page, "Position X", "180");
  await field(page, "Position Y", "160");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Copy", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Paste", exact: true }).click();
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);
  const objects = page.getByTestId("object-list");
  await expect(objects.getByText("Outside", { exact: true })).toHaveCount(0);

  await page.evaluate(() =>
    (
      window as unknown as { aresStateProbe: { setPrinterOverride: (k: string, v: unknown, o: unknown) => void } }
    ).aresStateProbe.setPrinterOverride(
      "printable_area",
      ["0x0", "200x0", "200x150", "0x150"],
      ["0x0", "256x0", "256x256", "0x256"],
    ),
  );
  await expect(objects.getByText("Outside", { exact: true })).toBeVisible({ timeout: 60_000 });
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);

  await page.evaluate(() =>
    (
      window as unknown as { aresStateProbe: { setPrinterOverride: (k: string, v: unknown, o: unknown) => void } }
    ).aresStateProbe.setPrinterOverride("printable_area", undefined, ["0x0", "256x0", "256x256", "0x256"]),
  );
  await expect(objects.getByText("Outside", { exact: true })).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);
});
