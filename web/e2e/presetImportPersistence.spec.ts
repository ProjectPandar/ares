import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strToU8, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";
import { importPresets } from "./importPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/preset-import-persistence/`;
const cube = `${root}tests/parity/cube10.stl`;

const filament = (name: string) =>
  JSON.stringify({
    type: "filament",
    name,
    from: "User",
    version: "2.5.5.0",
    inherits: "",
    filament_settings_id: [name],
    filament_id: "P12345",
    filament_type: ["PLA"],
    filament_diameter: ["1.75"],
    filament_density: ["1.24"],
    nozzle_temperature: ["200"],
  });

async function chooseFilament(page: Page, name: string) {
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Filament 1 preset", exact: true })
    .getByRole("option", { name, exact: true })
    .click();
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

test("an imported bundle keeps the overwritten value and the deletion across reload and a vendor change", async ({
  page,
}) => {
  test.setTimeout(900_000);
  mkdirSync(artifacts, { recursive: true });
  const bundle = `${artifacts}bundle.orca_bundle`;
  writeFileSync(
    bundle,
    zipSync({
      "a.json": strToU8(filament("Bundle A")),
      "b.json": strToU8(filament("Bundle B")),
      "c.json": strToU8(filament("Bundle C")),
    }),
  );
  await openProject(page, cube);
  await expertMode(page);
  await importPresets(page, bundle);
  await expect
    .poll(
      async () => {
        await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
        const count = await page
          .getByRole("listbox", { name: "Filament 1 preset", exact: true })
          .getByRole("option", { name: "Bundle A", exact: true })
          .count();
        await page.keyboard.press("Escape");
        await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
        return count;
      },
      { timeout: 60_000 },
    )
    .toBe(1);

  await chooseFilament(page, "Bundle A");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.39");
  await density.blur();
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Bundle A");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("button.close").first().click();

  await chooseFilament(page, "Bundle B");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const deleting = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await deleting.getByRole("button", { name: "Delete", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Delete Preset", exact: true })
    .getByRole("button", { name: "Yes", exact: true })
    .click();
  await expect(deleting.getByRole("button", { name: "Delete", exact: true })).toHaveCount(0);
  await deleting.locator("button.close").first().click();

  await page.reload();
  await openProject(page, cube);
  // Change the installed vendor set after the reload.
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  const all = wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true });
  if (await all.isChecked()) await all.uncheck();
  await all.check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });

  await chooseFilament(page, "Bundle A");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const reopened = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await reopened.getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(reopened.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.39");
  await reopened.locator("button.close").first().click();

  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(list.getByRole("option", { name: "Bundle B", exact: true })).toHaveCount(0);
  await list.getByRole("option", { name: "Bundle C", exact: true }).click();
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
});
