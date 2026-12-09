import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";

const root = fileURLToPath(new URL("../../", import.meta.url));

export async function chooseHeldGeometryPreset(page: Page, combo: string, name: string) {
  await page.getByRole("button", { name: combo, exact: true }).click();
  await page.getByRole("listbox", { name: combo, exact: true }).getByRole("option", { name, exact: true }).click();
  await expect(page.getByRole("button", { name: combo, exact: true })).toHaveText(name);
}

export async function openHeldGeometryWithPresets(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const profiles = [
    {
      type: "machine",
      name: "current-machine",
      from: "user",
      instantiation: "true",
      printer_model: "SyntheticCube",
      printer_variant: "0.4",
      nozzle_diameter: [0.4],
      layer_change_gcode: "G92 E0",
      printable_area: ["0x0", "256x0", "256x256", "0x256"],
    },
    {
      type: "process",
      name: "current-process",
      from: "user",
      instantiation: "true",
      layer_height: "0.27",
    },
    {
      type: "process",
      name: "alternate-process",
      from: "user",
      instantiation: "true",
      layer_height: "0.31",
    },
    {
      type: "filament",
      name: "current-filament",
      from: "user",
      instantiation: "true",
      filament_type: ["PLA"],
      filament_diameter: [1.75],
    },
  ].map((profile) => ({ ...profile, version: "2.5.0.0" }));
  await page.getByTestId("preset-import-input").setInputFiles(
    profiles.map((profile) => ({
      name: `${profile.name}.json`,
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify(profile)),
    })),
  );
  await chooseHeldGeometryPreset(page, "Printer preset", "current-machine");
  await chooseHeldGeometryPreset(page, "Process preset", "current-process");
  await chooseHeldGeometryPreset(page, "Filament 1 preset", "current-filament");
  await expect(page.getByTestId("preset-slice-blocker")).toHaveCount(0);
  const fixture = "tests/parity/three-mf-geometry-import/other-absent.3mf";
  await page.getByTestId("import-input").setInputFiles(`${root}${fixture}`);
  await page
    .getByRole("dialog", { name: "Load 3MF" })
    .getByRole("button", { name: "Import geometry only", exact: true })
    .click();
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText("current-machine");
  const field = page.getByRole("textbox", {
    name: "layer_height",
    exact: true,
  });
  await expect(field).toHaveValue("0.27");
  return { field, fixture, profiles };
}
