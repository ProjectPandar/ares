import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/calibration-flow-rate/", import.meta.url));
const probe = process.env.ARES_CALIBRATION_BIN;

async function installCreality(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Creality Ender-3", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Creality Ender-3 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const process = page.getByRole("button", { name: "Process preset", exact: true });
  await process.click();
  await page.getByRole("option", { name: "0.20mm Standard @Creality Ender3 0.4", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const filament = page.getByRole("button", { name: "Filament 1 preset", exact: true });
  await filament.click();
  await page.getByRole("option", { name: "Generic PLA @Creality", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

const menu = (page: Page) => page.getByRole("button", { name: "Calibration", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Flow Ratio Calibration" });

async function openDialog(page: Page) {
  await menu(page).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  const item = calibration.getByRole("menuitem", { name: "Flow ratio" });
  await expect(item).toBeEnabled();
  await expect(item).toHaveAttribute("title", "Flow Rate Calibration");
  await item.click();
  const flow = dialog(page);
  await expect(flow).toBeVisible();
  return flow;
}

const cases = [
  {
    label: "Pass 1 (Coarse)",
    title: "Flowrate Test - Pass1",
    filename: "flowrate-test-pass1.3mf",
    objects: 9,
    last: "flowrate_m20",
  },
  {
    label: "Pass 2 (Fine)",
    title: "Flowrate Test - Pass2",
    filename: "flowrate-test-pass2.3mf",
    objects: 10,
    last: "flowrate_m9",
  },
  {
    label: "YOLO (Recommended)",
    title: "Orca YOLO Flow Calibration",
    filename: "Orca-LinearFlow.3mf",
    objects: 11,
    last: "flowrate_m0.05",
  },
  {
    label: "YOLO (Perfectionist)",
    title: "Orca YOLO Flow Calibration - Perfectionist version",
    filename: "Orca-LinearFlow_fine.3mf",
    objects: 16,
    last: "flowrate_m0.04",
  },
] as const;

test("Calibration > Flow ratio dialog matches FlowRateCalibrationDialog and prepares each test", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  const calibrationRequests: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/calib/filament_flow/")) calibrationRequests.push(request.url());
  });

  const flow = await openDialog(page);
  await expect(flow.getByRole("heading", { name: "Flow Ratio Calibration" })).toBeVisible();
  await expect(flow.getByRole("group", { name: "Calibration Test Type" }).locator("label")).toHaveText([
    "Pass 1 (Coarse)",
    "Pass 2 (Fine)",
    "YOLO (Recommended)",
    "YOLO (Perfectionist)",
  ]);
  await expect(flow.getByRole("radio", { name: "YOLO (Recommended)", exact: true })).toBeChecked();
  await expect(flow.getByLabel("Top Surface Pattern")).toHaveValue("archimedean");
  await expect(flow.getByLabel("Top Surface Pattern").locator("option")).toHaveText([
    "Archimedean Chords",
    "Monotonic",
  ]);
  await expect(flow.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/flow_ratio_calib",
  );
  await expect(flow.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  expect(calibrationRequests).toEqual([]);

  for (const item of cases) {
    if (!(await flow.isVisible())) await openDialog(page);
    const current = dialog(page);
    await current.getByRole("radio", { name: item.label, exact: true }).check();
    await current.getByRole("button", { name: "OK", exact: true }).click();
    await expect(current).toBeHidden({ timeout: 60_000 });
    const save = page.getByRole("alertdialog", { name: "Ares - Save" });
    await expect
      .poll(
        async () => (await save.isVisible()) || (await page.getByTestId("status").textContent()) === "Ready to slice",
        {
          timeout: 30_000,
        },
      )
      .toBe(true);
    if (await save.isVisible()) {
      await save.getByRole("button", { name: "No", exact: true }).click();
      const presetChanges = page.getByRole("dialog", { name: "Creating a new project", exact: true });
      await expect(presetChanges).toBeVisible();
      await presetChanges.getByRole("button", { name: "Transfer", exact: true }).click();
      await expect(presetChanges).toHaveCount(0);
    }
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
    await expect(page.locator(".titlebar-title")).toHaveText(
      new RegExp(`^\\*?${item.title.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} - Ares$`),
    );
    const objects = page.getByTestId("object-list").getByRole("treeitem");
    await expect(objects).toHaveCount(item.objects + 2);
    await expect(
      page.getByTestId("object-list").getByRole("treeitem", { name: "flowrate_0", exact: true }),
    ).toHaveCount(1);
    await expect(page.getByTestId("object-list").getByRole("treeitem", { name: item.last, exact: true })).toHaveCount(
      1,
    );
    expect(calibrationRequests.some((url) => url.endsWith(`/calib/filament_flow/${item.filename}`))).toBe(true);
    if (item.label === "Pass 1 (Coarse)") {
      await expect(page.getByTestId("process-edited")).toContainText("6 modified options");
      await expect(page.getByRole("textbox", { name: "layer_height", exact: true })).toHaveValue("0.2");
      await expect(page.getByRole("textbox", { name: "initial_layer_print_height", exact: true })).toHaveValue("0.2");
      await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
      const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
      await expect(printer.getByTestId("printer-edited")).toContainText("1 modified option");
      await printer.locator("button.close").first().click();
      await expect(printer).toHaveCount(0);
      await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
      const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
      await expect(filament.getByTestId("filament-edited")).toContainText("0 modified options");
      await filament.locator("button.close").first().click();
      await expect(filament).toHaveCount(0);
    }
  }
  void info;
  expect(errors).toEqual([]);
});

test("Calibration > Flow ratio YOLO prepares, slices and matches the pinned probe", async ({ page }, info) => {
  test.skip(!probe, "ARES_CALIBRATION_BIN is unset; the pinned calibration probe comparison did not run");
  test.setTimeout(600_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  const flow = await openDialog(page);
  await expect(flow.getByRole("radio", { name: "YOLO (Recommended)", exact: true })).toBeChecked();
  await expect(flow.getByLabel("Top Surface Pattern")).toHaveValue("archimedean");
  await flow.getByRole("button", { name: "OK", exact: true }).click();
  await expect(flow).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [gcodeDownload] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const browserGcode = `${artifacts}browser.gcode`;
  await gcodeDownload.saveAs(browserGcode);
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [projectDownload] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
      const saveAs = page.getByRole("dialog", { name: "Save file as" });
      await expect(saveAs).toBeVisible();
      await saveAs.getByRole("button", { name: "Save", exact: true }).click();
    })(),
  ]);
  const savedProject = `${artifacts}prepared.3mf`;
  await projectDownload.saveAs(savedProject);
  const output = `${artifacts}probe.gcode`;
  const receipt = `${artifacts}probe.json`;
  const data = `${artifacts}probe-data/`;
  mkdirSync(data, { recursive: true });
  const archive = unzipSync(readFileSync(savedProject));
  const settings = JSON.parse(strFromU8(archive["Metadata/project_settings.config"]));
  if (!("plugins" in settings)) settings.plugins = [];
  archive["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  const probeInput = `${artifacts}probe-input.3mf`;
  writeFileSync(probeInput, zipSync(archive));
  execFileSync(
    probe!,
    [
      "flow_rate",
      "0",
      "0",
      probeInput,
      `${repositoryRoot}OrcaSlicer/resources`,
      data,
      output,
      receipt,
      "1",
      "1",
      "archimedean",
    ],
    {
      env: { ...process.env, LC_ALL: "C", TZ: "UTC", ORCA_REPLAY_SEED: "0" },
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
  const strip = (gcode: string) =>
    gcode
      .replace(/^; generated by .+$/m, "; generated by <SLICER>")
      .replace(/^(; generated by .+) on \d{4}-\d{1,2}-\d{1,2} at \d{1,2}:\d{1,2}:\d{1,2}$/gm, "$1 on <DATE> at <TIME>");
  const reference = readFileSync(output, "utf8").replace(
    /^; extruder_ams_count = $/m,
    "; extruder_ams_count = 1#0|4#0;1#0|4#0",
  );
  expect(strip(readFileSync(browserGcode, "utf8"))).toBe(strip(reference));
  writeFileSync(
    `${artifacts}result.json`,
    JSON.stringify({ linear: true, pass: 1, pattern: "archimedean", equal: true }, null, 2),
  );
  expect(errors).toEqual([]);
  void info;
});
