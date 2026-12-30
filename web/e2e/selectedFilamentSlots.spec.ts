// The filament slots of the selected presets: OrcaSlicer edits one list of filament presets and one project config,
// stores them for the printer (PresetBundle::export_selections, PresetBundle.cpp:4465-4560) and loads another printer's
// when it is chosen (update_selections, :4147-4250; Tab.cpp:7782-7784). See docs/architecture/web-selected-filament-slots.md.
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { addMixed, project, rgb, saveProject, swatch } from "./mixedFilamentProject";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const X1C = "Bambu Lab X1 Carbon";
const P1S = "Bambu Lab P1S";
const PLA = "Bambu PLA Basic @BBL X1C";
const MATTE = "Bambu PLA Matte @BBL X1C";
const P1S_PLA = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
const COLOURS = ["#CF3020", "#307CC0", "#00C1AE"];
const ADDED = "#00C1AE";

test.use({ firstRunConfig: false });

/** Both printers are installed and remembered: the X1C with three filaments, the P1S with one. */
async function start(page: Page, printer: string | null, model: string) {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { [X1C]: ["0.4"], [P1S]: ["0.4"] } },
      installedFilaments: [PLA, MATTE, P1S_PLA],
      printer: printer && `${printer} 0.4 nozzle`,
      printers: {
        [`${X1C} 0.4 nozzle`]: {
          process: "0.20mm Standard @BBL X1C",
          filaments: [PLA, PLA, PLA],
          filamentColours: COLOURS,
          filamentMultiColours: COLOURS,
          filamentColourTypes: ["1", "1", "1"],
          flushVolumesMatrix: [0, 205, 229, 211, 0, 237, 241, 253, 0],
          flushVolumesVector: [140, 140, 140, 140, 140, 140],
          flushMultiplier: [0.3],
        },
        [`${P1S} 0.4 nozzle`]: {
          process: "0.20mm Standard @BBL X1C",
          filaments: [P1S_PLA],
          filamentColours: ["#112233"],
          filamentMultiColours: ["#112233"],
          filamentColourTypes: ["1"],
          flushVolumesMatrix: [0],
          flushVolumesVector: [140, 140],
          flushMultiplier: [0.3],
        },
      },
    },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  if (printer) {
    await expect(printerPreset(page)).toHaveAttribute("title", `${printer} 0.4 nozzle`, { timeout: 60_000 });
    await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  }
  await page.getByTestId("import-input").setInputFiles(model);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  return errors;
}

const printerPreset = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });

async function choosePrinter(page: Page, group: string, option: string, title: string) {
  await printerPreset(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: group })
    .getByRole("option", { name: option, exact: true })
    .click();
  await expect(printerPreset(page)).toHaveAttribute("title", title, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function addFilament(page: Page, slot: number) {
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(swatch(page, slot)).toBeVisible();
}

async function deleteFilament(page: Page, slot: number, left: number) {
  await page.getByRole("button", { name: `Filament ${slot} actions`, exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(page.getByTestId(/^filament-swatch-\d+$/)).toHaveCount(left);
}

async function pickFilament(page: Page, slot: number, filament: string) {
  const combo = page.getByRole("button", { name: `Filament ${slot} preset`, exact: true });
  await combo.click();
  await page.getByRole("option", { name: filament, exact: true }).click();
  await expect(combo).toHaveAttribute("title", filament, { timeout: 60_000 });
}

async function expectSwatches(page: Page, colours: string[]) {
  await expect(page.getByTestId(/^filament-swatch-\d+$/)).toHaveCount(colours.length);
  for (const [index, colour] of colours.entries())
    await expect(swatch(page, index + 1)).toHaveCSS("background-color", rgb(colour));
}

/** Save Project's filament presets and colours; its flush matrix has a row and a column per slot. */
async function expectSaved(page: Page, info: TestInfo, filaments: string[], colours: string[]) {
  const config = await saveProject(page, info.outputPath("saved.3mf"));
  expect(config.filament_settings_id).toEqual(filaments);
  expect(config.filament_colour).toEqual(colours);
  expect(config.flush_volumes_matrix).toHaveLength(colours.length ** 2);
  return config;
}

async function slice(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
}

test("a filament picked after an added slot changes that slot only", async ({ page }, info) => {
  const errors = await start(page, X1C, cube);
  await addFilament(page, 4);
  await pickFilament(page, 4, MATTE);
  await expectSwatches(page, [...COLOURS, ADDED]);
  await pickFilament(page, 1, MATTE);
  await expectSaved(page, info, [MATTE, PLA, PLA, MATTE], [...COLOURS, ADDED]);
  await slice(page);
  expect(errors).toEqual([]);
});

test("a filament picked after a deleted slot keeps the slots that moved up", async ({ page }, info) => {
  const errors = await start(page, X1C, cube);
  await deleteFilament(page, 1, 2);
  await pickFilament(page, 1, MATTE);
  await expectSwatches(page, COLOURS.slice(1));
  await expectSaved(page, info, [MATTE, PLA], COLOURS.slice(1));
  await slice(page);
  expect(errors).toEqual([]);
});

test("each printer keeps its own slots, its mixed filament included", async ({ page }, info) => {
  test.setTimeout(180_000);
  const errors = await start(page, X1C, cube);
  await deleteFilament(page, 3, 2);
  await addMixed(page);
  await expect(swatch(page, 3)).toBeVisible();
  const mixed = await saveProject(page, info.outputPath("mixed.3mf"));
  const colours = mixed.filament_colour as string[];
  expect(colours.slice(0, 2)).toEqual(COLOURS.slice(0, 2));
  expect(mixed.filament_settings_id).toEqual([PLA, PLA, PLA]);
  expect(mixed.filament_is_mixed).toEqual(["0", "0", "1"]);

  await choosePrinter(page, "System presets", P1S, `${P1S} 0.4 nozzle`);
  await expectSwatches(page, ["#112233"]);
  const other = await expectSaved(page, info, [P1S_PLA], ["#112233"]);
  expect(other.filament_is_mixed ?? ["0"]).toEqual(["0"]);
  await slice(page);

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await choosePrinter(page, "System presets", X1C, `${X1C} 0.4 nozzle`);
  await expectSwatches(page, colours);
  const back = await expectSaved(page, info, [PLA, PLA, PLA], colours);
  for (const key of ["filament_is_mixed", "filament_mixed_components", "filament_mixed_sublayer_ratios"])
    expect(back[key], key).toEqual(mixed[key]);
  // Remembered across a restart too (load_selections, PresetBundle.cpp:4390).
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expectSwatches(page, colours);
  expect((await expectSaved(page, info, [PLA, PLA, PLA], colours)).filament_is_mixed).toEqual(["0", "0", "1"]);
  expect(errors).toEqual([]);
});

test("an opened project's edited slots wait while another printer is selected", async ({ page }, info) => {
  test.setTimeout(180_000);
  const errors = await start(
    page,
    null,
    project(info.outputPath("three.3mf"), (config) => {
      config.filament_colour = COLOURS;
    }),
  );
  const own = (await printerPreset(page).getAttribute("title"))!;
  await addFilament(page, 4);
  await expectSaved(page, info, [PLA, PLA, PLA, PLA], [...COLOURS, ADDED]);

  await choosePrinter(page, "System presets", P1S, `${P1S} 0.4 nozzle`);
  await expectSwatches(page, ["#112233"]);
  await addFilament(page, 2);
  await expectSaved(page, info, [P1S_PLA, P1S_PLA], ["#112233", "#F4E2C1"]);

  await choosePrinter(page, "Project presets", own, own);
  await expectSwatches(page, [...COLOURS, ADDED]);
  await expectSaved(page, info, [PLA, PLA, PLA, PLA], [...COLOURS, ADDED]);
  await slice(page);
  expect(errors).toEqual([]);
});
