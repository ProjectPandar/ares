import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";

const cube = readFileSync(fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url)));
const SWITCHED_PROCESS = "0.20mm Quiet @LH Stinger";
const PICKED_FILAMENT = "LHS PETG";

interface SliceRelay {
  hold: boolean;
  results: (() => void)[];
}

/** Holds every plater slice result in the page before the app sees it, until `deliverSlices`. */
async function holdSlices(page: Page) {
  await page.addInitScript(() => {
    const relay: SliceRelay = { hold: true, results: [] };
    (window as unknown as { sliceRelay: SliceRelay }).sliceRelay = relay;
    const slices = new Set<number>();
    window.Worker = class extends Worker {
      constructor(...args: ConstructorParameters<typeof Worker>) {
        super(...args);
        // Registered before the client's `onmessage`, so a held result never reaches it; the delivered copy is untrusted.
        this.addEventListener("message", (event) => {
          const { data } = event;
          if (!event.isTrusted || !relay.hold || "status" in data || !slices.has(data.id)) return;
          event.stopImmediatePropagation();
          relay.results.push(() => this.dispatchEvent(new MessageEvent("message", { data })));
        });
      }

      postMessage(request: { id: number; kind: string }, options?: Transferable[] | StructuredSerializeOptions) {
        if (request.kind.startsWith("platerSlice")) slices.add(request.id);
        if (Array.isArray(options)) super.postMessage(request, options);
        else super.postMessage(request, options);
      }
    };
  });
}

const heldSlices = (page: Page) =>
  page.evaluate(() => (window as unknown as { sliceRelay: SliceRelay }).sliceRelay.results.length);

const deliverSlices = (page: Page) =>
  page.evaluate(() => {
    const { sliceRelay } = window as unknown as { sliceRelay: SliceRelay };
    sliceRelay.hold = false;
    for (const deliver of sliceRelay.results.splice(0)) deliver();
  });

async function openWithPresets(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog");
  await wizard.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await wizard.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  await choose(page, "mouse", "Printer preset", "System presets", PRESETS.printer);
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

const slicePlate = (page: Page) =>
  page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });

async function exportedLine(page: Page, key: string, path: string) {
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return readFileSync(path, "utf8")
    .split("\n")
    .find((line) => line.startsWith(`; ${key} = `));
}

// Plater.cpp:11402-11466, PrintApply.cpp:1702: a preset change applies a new config to the one current print,
// stops a running slice and invalidates the plate's result.
test("a preset switch during a slice leaves the plate unsliced", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await holdSlices(page);
  await openWithPresets(page);
  await page.getByTestId("import-input").setInputFiles({ name: "cube.stl", buffer: cube, mimeType: "model/stl" });
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice");

  await slicePlate(page).click();
  await expect.poll(() => heldSlices(page), { timeout: 120_000 }).toBe(1);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await choose(page, "mouse", "Process preset", "System presets", SWITCHED_PROCESS);
  await expect(status).not.toHaveText("Ready to slice");
  await deliverSlices(page);
  await expect(status).toHaveText("Ready to slice");
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
  await page.screenshot({ path: info.outputPath("invalidated.png") });

  await slicePlate(page).click();
  await expect(status).toContainText("Slice complete", { timeout: 240_000 });
  await expect(page.getByRole("slider", { name: "Moves" })).toBeVisible({ timeout: 60_000 });
  await page.screenshot({ path: info.outputPath("resliced.png") });
  expect(await exportedLine(page, "print_settings_id", info.outputPath("resliced.gcode"))).toBe(
    `; print_settings_id = ${SWITCHED_PROCESS}`,
  );
  expect(errors).toEqual([]);
});

// Plater::priv::on_select_preset applies the picked filament's values as well (Plater.cpp:13027-13032), so the
// plate's finished result goes with the previous filament.
test("a filament picked after a slice leaves the plate unsliced", async ({ page }, info) => {
  await openWithPresets(page);
  await page.getByTestId("import-input").setInputFiles({ name: "cube.stl", buffer: cube, mimeType: "model/stl" });
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice");
  await slicePlate(page).click();
  await expect(status).toContainText("Slice complete", { timeout: 240_000 });

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await choose(page, "mouse", "Filament 1 preset", "System presets", PICKED_FILAMENT);
  await expect(status).toHaveText("Ready to slice");
  await slicePlate(page).click();
  await expect(status).toContainText("Slice complete", { timeout: 240_000 });
  expect(await exportedLine(page, "filament_settings_id", info.outputPath("picked.gcode"))).toBe(
    `; filament_settings_id = "${PICKED_FILAMENT}"`,
  );
});

// Plater::on_config_change sets the new printer's bed before anything can be sliced (Plater.cpp:21636-21815). In the
// page the session's answer with that bed can come after a slice of the new printer, which stays valid.
test("a slice started while the session takes over another printer keeps its result", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(installReplyHold, "platerApplyConfigChange");
  await openWithPresets(page);
  await page.getByTestId("import-input").setInputFiles({ name: "cube.stl", buffer: cube, mimeType: "model/stl" });
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice");
  await holdReplies(page);
  await choose(page, "mouse", "Printer preset", "System presets", "Generic Klipper Printer");
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBeGreaterThan(0);

  await slicePlate(page).click();
  await expect(status).toContainText("Slice complete", { timeout: 240_000 });
  await releaseReplies(page);
  const bed = page.locator("[data-bed]").first();
  await expect
    .poll(async () => JSON.parse((await bed.getAttribute("data-bed"))!).polygon)
    .toEqual([
      [0, 0],
      [250, 0],
      [250, 250],
      [0, 250],
    ]);
  await expect(status).toContainText("Slice complete");
  expect(await exportedLine(page, "printer_settings_id", info.outputPath("switched.gcode"))).toBe(
    "; printer_settings_id = MyKlipper 0.4 nozzle",
  );
  expect(errors).toEqual([]);
});
