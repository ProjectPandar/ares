// Printer settings page rules (Tab.cpp:6784,6796,6950-7020,7107-7116,7148-7160).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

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
    .getByRole("tab", { name: /^Extruder \d+$/ })
    .first()
    .click();
  await page.waitForTimeout(300);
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
