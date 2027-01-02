// Printer settings page rules (Tab.cpp:6784,6796,6950-7020,7107-7116,7148-7160).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const artifacts = `${root}target/web-e2e/printer-settings-rules/`;

function patched(name: string, patch: Record<string, unknown>) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, patch);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function openPrinter(page: Page, file: string) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), FIRST_RUN_CONFIG);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

const field = (dialog: Locator, key: string) => dialog.locator(`[data-option="${key}"]`);

test("firmware retraction greys the retraction rows with the core reason", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openPrinter(
    page,
    patched("firmware-retraction", {
      use_firmware_retraction: "1",
      retraction_length: ["1.5", "1.5", "1.5", "1.5"],
      retract_before_wipe: ["100%", "100%", "100%", "100%"],
    }),
  );
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  const speed = field(dialog, "retraction_speed");
  await expect(speed).toBeDisabled();
  await expect(speed).toHaveAttribute(
    "title",
    /Set retraction length above zero and disable firmware retraction to edit this setting\./,
  );
});

test("klipper hides the input shaping rows and greys the travel acceleration row", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openPrinter(page, patched("klipper-motion", { gcode_flavor: "klipper" }));
  await dialog.getByRole("tab", { name: "Motion ability", exact: true }).click();
  await expect(field(dialog, "input_shaping_type")).toHaveCount(0);
  await expect(field(dialog, "input_shaping_freq_x")).toHaveCount(0);
  const travel = field(dialog, "machine_max_acceleration_travel");
  await expect(travel).toBeDisabled();
  await expect(travel).toHaveAttribute(
    "title",
    /Travel acceleration limits are unavailable for the Marlin legacy and Klipper G-code flavors\./,
  );
});

test("belt printer greys the build plate tilt row with the core reason", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openPrinter(page, patched("belt-tilt", { belt_printer: "1", build_plate_tilt_x: "0" }));
  const tilt = field(dialog, "build_plate_tilt_x");
  await expect(tilt).toBeDisabled();
  await expect(tilt).toHaveAttribute("title", /Build plate tilt is derived from the belt tilt on belt printers\./);
});

const INSTALLED_PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
    "Bambu Lab H2C": ["0.4"],
    "Bambu Lab H2D": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4", "0.6", "0.8"] },
};

async function openEditablePrinter(page: Page, file: string, printer: string) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: INSTALLED_PRINTERS,
    developerMode: true,
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: printer, exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("retract before/after wipe are clamped and complemented", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openEditablePrinter(page, SINGLE, "Bambu Lab X1 Carbon");
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  const wipe = field(dialog, "wipe");
  if (!(await wipe.isChecked())) await wipe.check();
  const before = field(dialog, "retract_before_wipe");
  await before.fill("150");
  await before.press("Enter");
  await expect(before).toHaveValue("100");
  await before.fill("50");
  await before.press("Enter");
  await expect(before).toHaveValue("50");
  const after = field(dialog, "retract_after_wipe");
  await after.fill("150");
  await after.press("Enter");
  await expect(after).toHaveValue("50");
});

test("extruder count 1 -> 2 -> 1 keeps the first extruder values", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openEditablePrinter(page, SINGLE, "Bambu Lab X1 Carbon");
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  const length = field(dialog, "retraction_length");
  await length.fill("2.5");
  await length.press("Enter");
  await dialog.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  const semm = field(dialog, "single_extruder_multi_material");
  if (await semm.isChecked()) await semm.uncheck();
  const count = dialog.locator('input[aria-label="extruders_count"]');
  await expect(count).toHaveValue("1");
  await expect(count).toHaveAttribute("max", "64");
  await expect(count).toHaveAttribute("title", /Number of extruders of the printer\./);
  await count.fill("5000");
  await count.press("Enter");
  await expect(count).toHaveValue("64");
  await count.fill("1");
  await count.press("Enter");
  await expect(count).toHaveValue("1");
  await count.fill("2");
  await count.press("Enter");
  await expect(dialog.getByRole("tab", { name: "Extruder 2", exact: true })).toBeVisible();
  await semm.check();
  await expect(dialog.getByTestId("config-rules-dialog")).toHaveCount(0);
  await expect(count).toHaveValue("1");
  await expect(dialog.getByRole("tab", { name: "Extruder 2", exact: true })).toHaveCount(0);
  await semm.uncheck();
  await semm.check();
  await semm.uncheck();
  await count.fill("2");
  await count.press("Enter");
  await expect(dialog.getByRole("tab", { name: "Extruder 2", exact: true })).toBeVisible();
  await count.fill("1");
  await count.press("Enter");
  await expect(dialog.getByRole("tab", { name: "Extruder 2", exact: true })).toHaveCount(0);
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  await expect(field(dialog, "retraction_length")).toHaveValue("2.5");
});

test("enabling firmware retraction with wipe asks the original question", async ({ page }) => {
  test.setTimeout(300_000);
  const dialog = await openEditablePrinter(page, SINGLE, "Generic Klipper Printer");
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  const wipe = field(dialog, "wipe");
  if (!(await wipe.isChecked())) await wipe.check();
  const before = field(dialog, "retract_before_wipe");
  await before.fill("50");
  await before.press("Enter");
  await dialog.getByRole("tab", { name: "Basic information", exact: true }).click();
  const firmware = field(dialog, "use_firmware_retraction");
  await firmware.check();
  await dialog
    .getByRole("tab", { name: /^Extruder( \d+)?$/ })
    .first()
    .click();
  const question = page.getByTestId("config-rules-dialog");
  await expect(question).toBeVisible();
  await expect(question.locator(".notice")).toContainText(
    "The Retract before wipe option could be only 100% when using the Firmware Retraction mode.",
  );
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(question).toHaveCount(0);
  await dialog.getByRole("tab", { name: "Basic information", exact: true }).click();
  await expect(field(dialog, "use_firmware_retraction")).not.toBeChecked();
});
