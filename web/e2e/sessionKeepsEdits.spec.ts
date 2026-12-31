import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { uiProbe } from "./platerOpsOracle";
import { openPainted } from "./colourPaintingProject";
import { downloadProjectFile } from "./projectDownload";
import { heldReplies, holdReplies, installReplyHold, releaseFirstReply, releaseReplies } from "./replyHold";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const CUBE = `${root}tests/parity/cube10.stl`;
const STEP = `${root}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;
const DUAL = `${root}tests/parity/master-extruder-id/stock-right-only.3mf`;
const PROJECT_CONFIG = "Metadata/project_settings.config";
const MODEL_CONFIG = "Metadata/model_settings.config";
const PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
    "Bambu Lab A1 mini": ["0.4"],
    "Bambu Lab H2D": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4"] },
};
const FILAMENTS = [
  "Bambu PLA Basic @BBL P1S 0.4 nozzle",
  "Bambu PLA Basic @BBL X1C",
  "Bambu PLA Basic @BBL A1M",
  "Bambu PLA Matte @BBL P1S 0.4 nozzle",
  "Generic PLA @System",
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
        "MyKlipper 0.4 nozzle": { filaments: [FILAMENTS[4]], process: "0.20mm Standard @MyKlipper" },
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

const bedPolygon = async (page: Page) =>
  JSON.parse((await page.locator("[data-bed]").first().getAttribute("data-bed"))!).polygon as number[][];

const SQUARE = (size: number) => [
  [0, 0],
  [size, 0],
  [size, size],
  [0, size],
];

const roundMatrix = (matrix: readonly number[]) => matrix.map((value) => Math.round(value * 1e4) / 1e4);

const shapeOf = (objects: Awaited<ReturnType<typeof objectsOf>>) =>
  objects.map((object) => ({
    name: object.name,
    instances: object.instances.map(({ matrix, printable, auto_drop }) => ({
      matrix: roundMatrix(matrix),
      printable,
      auto_drop,
    })),
    painted: object.painted,
    volumes: object.volumes.map(({ name, type, matrix, digest }) => ({
      name,
      type,
      matrix: roundMatrix(matrix),
      digest,
    })),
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
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await field(page, "Position X", "60");
  await expect.poll(async () => (await objectsOf(page))[0].instances[0].matrix[12]).toBeCloseTo(60, 2);
  await field(page, "Rotate (absolute) Z", "30");
  await expect.poll(async () => (await objectsOf(page))[0].instances[0].matrix[0]).toBeCloseTo(0.866, 2);
  await field(page, "Scale X", "150");
  await expect.poll(async () => (await objectsOf(page))[0].instances[0].matrix[0]).toBeCloseTo(1.299, 2);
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
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(180));

  const saved = testInfo.outputPath("edited.3mf");
  await downloadProjectFile(page, saved);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await objectsOf(page)).length).toBe(1);
  expect(await objectsOf(page)).toEqual(single);
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(180));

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
  await page.addInitScript(installReplyHold, "platerScene");
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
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
  await holdReplies(page);
  await pickPrinter(page, "Bambu Lab P1S");
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBeGreaterThan(0);
  await releaseReplies(page);
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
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
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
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
  const openHeight = async () => {
    await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
    await expect(dialog).toBeVisible();
    return { dialog, height: dialog.getByRole("textbox", { name: "printable_height", exact: true }) };
  };
  const first = await openHeight();
  const original = await first.height.inputValue();
  await first.height.fill("1");
  await first.height.blur();
  await expect(first.dialog.getByTestId("printer-edited")).toContainText("1 modified option");
  await first.dialog.locator("header button.close").first().click();
  await expect(first.dialog).toHaveCount(0);
  await expect
    .poll(async () => JSON.parse((await page.locator("[data-bed]").first().getAttribute("data-bed"))!).height)
    .toBe(1);
  await expect(objects.getByText("Outside", { exact: true }).first()).toBeVisible({ timeout: 60_000 });
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);

  const restored = await openHeight();
  await restored.height.fill(original);
  await restored.height.blur();
  await expect(restored.dialog.getByTestId("printer-edited")).toContainText("0 modified options");
  await restored.dialog.locator("header button.close").first().click();
  await expect(restored.dialog).toHaveCount(0);
  await expect(objects.getByText("Outside", { exact: true })).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(async () => (await objectsOf(page)).length).toBe(2);
});

test("a stale applyConfigChange answer still shows the new bed and keeps the chosen process", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(installReplyHold, "platerApplyConfigChange");
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
  await holdReplies(page);

  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab A1 mini", exact: true }).click();
  await expect(printer).toHaveAttribute("title", /Bambu Lab A1 mini/, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBeGreaterThanOrEqual(1);
  const before = await heldReplies(page);
  const process = page.getByRole("button", { name: "Process preset", exact: true });
  const current = (await process.textContent())?.trim();
  await process.click();
  const options = page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("group", { name: "System presets" })
    .getByRole("option");
  const names = await options.evaluateAll((items) =>
    items.map((item) => (item.getAttribute("aria-label") ?? item.textContent ?? "").trim()),
  );
  const chosen = names.find((name) => name !== current);
  expect(chosen).toBeDefined();
  await options.nth(names.indexOf(chosen!)).click();
  await expect(process).toContainText(chosen!, { timeout: 60_000 });
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBeGreaterThan(before);
  await releaseFirstReply(page);
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBe(before);
  await releaseReplies(page);
  await expect.poll(() => bedPolygon(page), { timeout: 60_000 }).toEqual(SQUARE(180));
  await expect(process).toContainText(chosen!);
});
test("choosing the printer of an opened project keeps its filament slots, colours, flush matrix and extruder", async ({
  page,
}, testInfo) => {
  test.setTimeout(180_000);
  await seed(page);
  const entries = unzipSync(readFileSync(DUAL));
  entries[PROJECT_CONFIG] = strToU8(
    JSON.stringify({ ...JSON.parse(strFromU8(entries[PROJECT_CONFIG])), master_extruder_id: "2" }),
  );
  const project = testInfo.outputPath("dual.3mf");
  writeFileSync(project, zipSync(entries));
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const before = testInfo.outputPath("before.3mf");
  await downloadProjectFile(page, before);
  const extruders = (path: string) =>
    [...strFromU8(unzipSync(readFileSync(path))[MODEL_CONFIG]).matchAll(/key="extruder" value="([^"]*)"/g)].map(
      (match) => match[1],
    );
  const keptExtruders = extruders(before);

  await pickPrinter(page, "Bambu Lab H2D");
  const after = testInfo.outputPath("after.3mf");
  await downloadProjectFile(page, after);
  const saved = unzipSync(readFileSync(after));
  const settings = JSON.parse(strFromU8(saved[PROJECT_CONFIG]));
  expect(settings.filament_settings_id).toHaveLength(2);
  expect(settings.filament_colour).toEqual(["#F2754E", "#0000FF"]);
  expect(settings.flush_volumes_matrix).toEqual(["0", "140", "140", "0", "0", "140", "140", "0"]);
  expect(extruders(after)).toEqual(keptExtruders);
});

test("an opened project's printer comes back with its filaments, bed and slice after another printer", async ({
  page,
}, testInfo) => {
  test.setTimeout(300_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(DUAL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slice = async (name: string) => {
    await page.getByRole("button", { name: "Slice plate", exact: true }).click();
    await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("button", { name: /Export G-code/ }).click(),
    ]);
    const path = testInfo.outputPath(name);
    await download.saveAs(path);
    return readFileSync(path, "utf8");
  };
  const bed = await bedPolygon(page);
  const opened = await slice("opened.gcode");
  const filaments = page.getByRole("button", { name: /^Filament \d preset$/ });
  await expect(filaments).toHaveCount(2);

  await page.getByRole("link", { name: "Prepare" }).click();
  await pickPrinter(page, "Bambu Lab A1 mini");
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(180));
  await expect(filaments).toHaveCount(1);

  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "Project presets" })
    .getByRole("option", { name: "Bambu Lab H2D 0.4 nozzle", exact: true })
    .click();
  await expect(printer).toHaveText("Bambu Lab H2D 0.4 nozzle", { timeout: 60_000 });
  await expect.poll(() => bedPolygon(page)).toEqual(bed);
  await expect(filaments).toHaveCount(2);
  // Every other printer recalculates the flushing volumes (Plater.cpp:13035-13036) and gives the tower the default
  // place of the new bed (PartPlate.cpp:6372-6440).
  const kept = (gcode: string) =>
    gcode
      .split("\n")
      .filter((line) => !/^; (flush_volumes_matrix|wipe_tower_[xy]) = /.test(line))
      .join("\n");
  expect(kept(await slice("again.gcode"))).toBe(kept(opened));
});

test("an STL session draws the bed of the selected printer", async ({ page }) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(256));
  await pickPrinter(page, "Bambu Lab A1 mini");
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(180));
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "System presets" })
    .getByRole("option", { name: "Generic Klipper Printer", exact: true })
    .click();
  await expect(printer).toHaveAttribute("title", /MyKlipper 0\.4 nozzle/, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(() => bedPolygon(page)).toEqual(SQUARE(250));
});

test("changing the printer reloads the arrange settings and turns on align to Y", async ({ page }) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const popup = page.getByRole("dialog", { name: "Arrange settings" });
  await page.getByRole("button", { name: "Arrange", exact: true }).click();
  await expect(popup.getByRole("checkbox", { name: "Align to Y axis" })).not.toBeChecked();
  await popup.getByRole("button", { name: "Close", exact: true }).click();
  await pickPrinter(page, "Bambu Lab A1 mini");
  await page.getByRole("button", { name: "Arrange", exact: true }).click();
  await expect(popup.getByRole("checkbox", { name: "Align to Y axis" })).toBeChecked({ timeout: 60_000 });
});

test("opening a second model file keeps the chosen filament colours of an STL session", async ({ page }, testInfo) => {
  test.setTimeout(180_000);
  await seed(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  for (const [slot, colour] of [
    [1, "112233"],
    [2, "445566"],
  ] as const) {
    await page.getByTestId(`filament-swatch-${slot}`).click();
    const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
    await expect(picker).toBeVisible();
    const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
    await hex.fill(colour);
    await hex.press("Enter");
    await picker.getByRole("button", { name: "OK", exact: true }).click();
    await expect(picker).toHaveCount(0);
  }
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(17, 34, 51)");
  await expect(page.getByTestId("filament-swatch-2")).toHaveCSS("background-color", "rgb(68, 85, 102)");

  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = testInfo.outputPath("colours.3mf");
  await downloadProjectFile(page, saved);
  const settings = JSON.parse(strFromU8(unzipSync(readFileSync(saved))[PROJECT_CONFIG])) as {
    filament_colour: string[];
  };
  expect(settings.filament_colour).toEqual(["#112233", "#445566"]);
});
