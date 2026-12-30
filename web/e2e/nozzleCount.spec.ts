// The H2C sidebar nozzle count: the seed on load (Tab.cpp:6512-6520, seedExtruderNozzleStats), the card badge
// (updateNozzleCountDisplay, Plater.cpp:680-695), "Set nozzle count" (ManualNozzleCountDialog,
// Widgets/MultiNozzleSync.cpp:105-210, committed by manuallySetNozzleCount) and the flow switch
// (onNozzleVolumeTypeSwitch, Tab.cpp:8678-8690).
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { chooseProjectDrop } from "./projectDrop";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, unzipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { normalize } from "./orcaGcode";
import { orcaPlate, withGuiConfig } from "./platerOracle";
import { platerExport, withoutCliGroups } from "./platerExport";
import { nativeSelection, PROJECT_CONFIG, presetSelectProbe } from "./presetSelectOracle";
import { withSelectedPresets } from "./selectedPresetLines";

const h2c = "Bambu Lab H2C";
const p1s = "Bambu Lab P1S";
const h2cPreset = `${h2c} 0.4 nozzle`;
const p1sPreset = `${p1s} 0.4 nozzle`;
const h2cPla = "Bambu PLA Basic @BBL H2C";
const p1sPla = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const h2cProject = fileURLToPath(new URL("../../tests/parity/h2c-auto-flush-hybrid/control.3mf", import.meta.url));
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const status = (page: Page) => page.getByTestId("status");
const card = (page: Page, title: string) => page.getByRole("group", { name: title, exact: true });
const legend = (page: Page, title: string) => card(page, title).locator("legend");
const flow = (page: Page, title: string) => page.getByRole("combobox", { name: `${title} flow`, exact: true });
const countDialog = (page: Page) => page.getByRole("dialog", { name: "Set nozzle count", exact: true });
const count = (page: Page, type: string) => countDialog(page).getByRole("combobox", { name: type, exact: true });
const confirm = (page: Page) => countDialog(page).getByRole("button", { name: "Confirm", exact: true });

test.use({ firstRunConfig: false });

async function start(page: Page, preset: string, model: string) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { [h2c]: ["0.4"], [p1s]: ["0.4"] } },
    installedFilaments: [h2cPla, p1sPla],
    printer: preset,
    printers: {
      [h2cPreset]: { filaments: [h2cPla], process: "0.20mm Standard @BBL H2C" },
      [p1sPreset]: { filaments: [p1sPla], process: "0.20mm Standard @BBL X1C" },
    },
  });
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", preset, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(model);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function reopen(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles(path);
  await chooseProjectDrop(page, "Open as project");
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** The saved project's `extruder_nozzle_stats`, as Save writes the plater's full_fff_config (Plater.cpp:20493). */
async function savedStats(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG])).extruder_nozzle_stats;
}

async function openCount(page: Page, title: string) {
  await card(page, title).getByRole("button", { name: "Edit nozzle count", exact: true }).click();
  await expect(countDialog(page)).toBeVisible();
  await expect(countDialog(page)).toContainText("Please set nozzle count");
}

async function setCounts(page: Page, title: string, counts: Record<string, string>) {
  await openCount(page, title);
  for (const [type, value] of Object.entries(counts)) await count(page, type).selectOption(value);
  await confirm(page).click();
  await expect(countDialog(page)).toHaveCount(0);
}

/**
 * The session's slice against both oracles' slices of its plater export: the probe opens the project with the BBL
 * presets installed, which seeds the stats, and Save writes the dialog's result over them (Native GUI saves of
 * the same edits hold the same text).
 */
async function expectOrcaSlice(page: Page, info: TestInfo, stats: string[]) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(info.outputPath("browser.gcode"));
  const browser = normalize(readFileSync(info.outputPath("browser.gcode"), "utf8"), "Ares");
  writeFileSync(info.outputPath("browser.normalized.gcode"), browser);
  expect(browser.split("\n")).toContain(`; extruder_nozzle_stats = ${stats.join(";")}`);

  const probe = presetSelectProbe();
  test.skip(probe === null, "OrcaSlicer preset selection probe unavailable");
  const selection = nativeSelection(probe!, `${info.outputPath("native-selection")}/`, h2cProject, ["BBL"]);
  const reference = platerExport(selection, h2cProject, info.outputPath("plater-export.3mf"), {
    extruder_nozzle_stats: stats,
  });
  for (const leg of ["official", "seeded"] as const) {
    const raw = orcaPlate(reference, 1, leg);
    test.skip(raw === null, `${leg} OrcaSlicer unavailable`);
    const native = withGuiConfig(
      withoutCliGroups(withSelectedPresets(raw!, selection), selection),
      selection,
      reference,
      leg,
    );
    writeFileSync(info.outputPath(`${leg}.normalized.gcode`), native);
    expect(browser === native, `browser equals ${leg} OrcaSlicer`).toBe(true);
  }
}

test("an opened H2C project seeds each card with its maximum nozzle count", async ({ page }, info) => {
  await start(page, h2cPreset, h2cProject);
  await expect(legend(page, "Left Nozzle")).toHaveText("Left Nozzle (1)");
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
  expect(await savedStats(page, info.outputPath("seeded.3mf"))).toEqual(["Standard#1", "Standard#6"]);

  await openCount(page, "Right Nozzle");
  await expect(countDialog(page).getByRole("combobox")).toHaveCount(1);
  await expect(count(page, "Standard").locator("option")).toHaveText(["0", "1", "2", "3", "4", "5", "6"]);
  await expect(count(page, "Standard")).toHaveValue("6");
  await expect(countDialog(page).getByRole("alert")).toHaveCount(0);
  await expect(confirm(page)).toBeEnabled();
});

// A model load keeps the stats the selected printer's load seeded (Plater.cpp:9835 loads no printer).
test("an STL imported with the H2C selected has the printer's nozzle counts", async ({ page }, info) => {
  await start(page, h2cPreset, cube);
  await setCounts(page, "Right Nozzle", { Standard: "3" });
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (3)");
  await flow(page, "Right Nozzle").selectOption("Hybrid");
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (3)");
  await expect(flow(page, "Right Nozzle")).toHaveValue("Hybrid");
  await flow(page, "Right Nozzle").selectOption("Standard");
  expect(await savedStats(page, info.outputPath("stl.3mf"))).toEqual(["Standard#1", "Standard#3"]);
});

// The choice's event ends before Confirm's (MultiNozzleSync.cpp:150-188), however long the engine takes to count.
test("Confirm commits the count chosen just before it", async ({ page }) => {
  await page.addInitScript(installReplyHold, "chooseNozzleCount");
  await start(page, h2cPreset, h2cProject);
  await openCount(page, "Right Nozzle");
  await holdReplies(page);
  await count(page, "Standard").selectOption("3");
  await expect.poll(() => heldReplies(page)).toBe(1);
  await confirm(page).click();
  await releaseReplies(page);
  await expect(countDialog(page)).toHaveCount(0);
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (3)");
});

test("a single-nozzle P1S shows no nozzle count", async ({ page }) => {
  await start(page, p1sPreset, cube);
  await expect(page.getByRole("button", { name: "Edit nozzle count", exact: true })).toHaveCount(0);
});

test("a confirmed right count shows on its card, saves, slices like OrcaSlicer and reseeds on reopen", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  await start(page, h2cPreset, h2cProject);
  await setCounts(page, "Right Nozzle", { Standard: "3" });
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (3)");
  const saved = info.outputPath("right-3.3mf");
  expect(await savedStats(page, saved)).toEqual(["Standard#1", "Standard#3"]);
  await expectOrcaSlice(page, info, ["Standard#1", "Standard#3"]);

  // The key is not a printer preset option (Preset.cpp:1604): the open rebuilds the edited config without it.
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await reopen(page, saved);
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
});

test("a zero left head slices like OrcaSlicer, and the right head cannot follow it to zero", async ({ page }, info) => {
  test.setTimeout(300_000);
  await start(page, h2cPreset, h2cProject);
  // force_no_zero is false while the other extruder has nozzles (MultiNozzleSync.cpp:339-341).
  await openCount(page, "Left Nozzle");
  await expect(count(page, "Standard").locator("option")).toHaveText(["0", "1"]);
  await count(page, "Standard").selectOption("0");
  await expect(countDialog(page).getByRole("alert")).toHaveCount(0);
  await confirm(page).click();
  await expect(countDialog(page)).toHaveCount(0);
  await expect(legend(page, "Left Nozzle")).toHaveText("Left Nozzle (0)");

  await openCount(page, "Right Nozzle");
  await count(page, "Standard").selectOption("0");
  await expect(countDialog(page).getByRole("alert")).toHaveText("Error: Can not set both nozzle count to zero.");
  await expect(confirm(page)).toBeDisabled();
  // The close box ends the dialog without its result (MultiNozzleSync.cpp:186-188, 344).
  await countDialog(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(countDialog(page)).toHaveCount(0);
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
  expect(await savedStats(page, info.outputPath("zero-left.3mf"))).toEqual(["Standard#0", "Standard#6"]);
  await expectOrcaSlice(page, info, ["Standard#0", "Standard#6"]);
});

test("the flow switch carries the count, and Hybrid commits every type", async ({ page }, info) => {
  await start(page, h2cPreset, h2cProject);
  await flow(page, "Right Nozzle").selectOption("High Flow");
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
  expect(await savedStats(page, info.outputPath("high-flow.3mf"))).toEqual(["Standard#1", "High Flow#6"]);

  // Hybrid keeps the map and shows its total; the dialog lists the supported types (PrintConfig.cpp:840-858).
  await flow(page, "Right Nozzle").selectOption("Hybrid");
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
  await openCount(page, "Right Nozzle");
  await expect(countDialog(page).getByRole("combobox")).toHaveCount(2);
  await expect(count(page, "Standard")).toHaveValue("0");
  await expect(count(page, "High Flow")).toHaveValue("6");
  await count(page, "Standard").selectOption("2");
  await expect(countDialog(page).getByRole("alert")).toHaveText("Error: Nozzle count can not exceed 6.");
  await expect(confirm(page)).toBeDisabled();
  await count(page, "High Flow").selectOption("4");
  await expect(countDialog(page).getByRole("alert")).toHaveCount(0);
  await confirm(page).click();
  await expect(countDialog(page)).toHaveCount(0);
  await expect(legend(page, "Right Nozzle")).toHaveText("Right Nozzle (6)");
  expect(await savedStats(page, info.outputPath("hybrid.3mf"))).toEqual([
    "Standard#1",
    "Standard#2|High Flow#4|E3D High Flow#0",
  ]);

  await flow(page, "Right Nozzle").selectOption("Standard");
  expect(await savedStats(page, info.outputPath("back-to-standard.3mf"))).toEqual(["Standard#1", "Standard#6"]);
});
