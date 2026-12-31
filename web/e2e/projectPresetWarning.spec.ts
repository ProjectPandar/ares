import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const X1C_PROJECT = `${root}tests/parity/adaptive-octree-spacing/baseline.3mf`;
const X1C_TWO_SLOTS = `${root}tests/parity/type1-compacted-exit/x1c-two-slots.3mf`;

const x1cConfig = {
  ...FIRST_RUN_CONFIG,
  preferences: { noWarnWhenModifiedGcodes: false },
  installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
  installedFilaments: ["Bambu PLA Basic @BBL X1C"],
  printer: "Bambu Lab X1 Carbon 0.4 nozzle",
  printers: {
    "Bambu Lab X1 Carbon 0.4 nozzle": {
      filaments: ["Bambu PLA Basic @BBL X1C"],
      process: "0.20mm Standard @BBL X1C",
    },
  },
};

const crealityConfig = {
  ...FIRST_RUN_CONFIG,
  preferences: { noWarnWhenModifiedGcodes: false },
  installedPrinters: { Creality: { "Creality Ender-3": ["0.4"] } },
  installedFilaments: ["Creality Generic PLA"],
  printer: "Creality Ender-3 0.4 nozzle",
  printers: {
    "Creality Ender-3 0.4 nozzle": {
      filaments: ["Creality Generic PLA"],
      process: "0.20mm Standard @Creality Ender3 0.4",
    },
  },
};

async function seed(page: Page, config: object) {
  await page.addInitScript((record) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(record));
  }, config);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

test("an X1C project with only Creality installed asks the Customized Preset question", async ({ page }) => {
  await seed(page, crealityConfig);
  await page.getByTestId("project-input").setInputFiles(X1C_PROJECT);
  const dialog = page.getByRole("dialog", { name: "Customized Preset", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(dialog).toContainText("The 3MF has the following customized filament or printer presets:");
  await expect(dialog).toContainText(
    "Please confirm that the G-code within these presets is safe to prevent any damage to the machine!",
  );
  const body = (await dialog.textContent()) ?? "";
  expect(body.indexOf("-Bambu Lab X1 Carbon 0.4 nozzle")).toBeGreaterThanOrEqual(0);
  expect(body.indexOf("-Bambu PLA Basic @BBL X1C")).toBeGreaterThan(body.indexOf("-Bambu Lab X1 Carbon 0.4 nozzle"));
  await expect(dialog.getByRole("checkbox", { name: "Don't show again", exact: true })).not.toBeChecked();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

function modifiedGcodeProject(path: string) {
  const entries = unzipSync(readFileSync(X1C_TWO_SLOTS));
  const configPath = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[configPath])) as Record<string, unknown>;
  config.different_settings_to_system = ["", "filament_start_gcode", "", ""];
  entries[configPath] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
}

test("a project with modified filament G-code asks the Modified G-code question before loading", async ({
  page,
}, info) => {
  const project = info.outputPath("modified-gcode.3mf");
  modifiedGcodeProject(project);
  await seed(page, x1cConfig);
  await page.getByTestId("project-input").setInputFiles(project);
  const dialog = page.getByRole("dialog", { name: "Modified G-code", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(dialog).toContainText("The 3MF has the following modified G-code in filament or printer presets:");
  await expect(dialog).toContainText(
    "Please confirm that all modified G-code is safe to prevent any damage to the machine!",
  );
  await expect(dialog).toContainText("-filament_start_gcode");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("an undecodable different_settings_to_system column still opens after the warning", async ({ page }, info) => {
  const entries = unzipSync(readFileSync(X1C_TWO_SLOTS));
  const configPath = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[configPath])) as Record<string, unknown>;
  config.different_settings_to_system = ["", 'filament_start_gcode;"broken', "", ""];
  entries[configPath] = strToU8(JSON.stringify(config));
  const project = info.outputPath("undecodable-column.3mf");
  writeFileSync(project, zipSync(entries));
  await seed(page, x1cConfig);
  await page.getByTestId("project-input").setInputFiles(project);
  const dialog = page.getByRole("dialog", { name: "Modified G-code", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(dialog).toContainText("-filament_start_gcode");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("closing the warning still loads the project", async ({ page }, info) => {
  const project = info.outputPath("closed-warning.3mf");
  modifiedGcodeProject(project);
  await seed(page, x1cConfig);
  await page.getByTestId("project-input").setInputFiles(project);
  const dialog = page.getByRole("dialog", { name: "Modified G-code", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("an ordinary project with its presets installed asks nothing", async ({ page }) => {
  await seed(page, x1cConfig);
  await page.getByTestId("project-input").setInputFiles(X1C_PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("dialog", { name: "Customized Preset", exact: true })).toHaveCount(0);
  await expect(page.getByRole("dialog", { name: "Modified G-code", exact: true })).toHaveCount(0);
});

test("Don't show again survives a reload", async ({ page }) => {
  await seed(page, crealityConfig);
  await page.getByTestId("project-input").setInputFiles(X1C_PROJECT);
  const dialog = page.getByRole("dialog", { name: "Customized Preset", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await dialog.getByRole("checkbox", { name: "Don't show again", exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  expect(
    await page.evaluate(() => {
      const config = JSON.parse(localStorage.getItem("ares.config")!) as {
        preferences?: { noWarnWhenModifiedGcodes?: boolean };
      };
      return config.preferences?.noWarnWhenModifiedGcodes;
    }),
  ).toBe(true);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(X1C_PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(dialog).toHaveCount(0);
});

test("the Preferences row switches the warning back on", async ({ page }) => {
  await seed(page, {
    ...crealityConfig,
    preferences: { noWarnWhenModifiedGcodes: true },
  });
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(preferences).toBeVisible();
  const row = preferences.getByRole("checkbox", {
    name: "Don't warn when loading 3MF with modified G-code",
    exact: true,
  });
  await expect(row).toBeChecked();
  await row.uncheck();
  await expect(row).not.toBeChecked();
  await page.keyboard.press("Escape");
  await expect(preferences).toBeHidden();
  await page.getByTestId("project-input").setInputFiles(X1C_PROJECT);
  const dialog = page.getByRole("dialog", { name: "Customized Preset", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
});

test("a 3MF with truncated model XML reports the same load error with the warning preference off and on", async ({
  page,
}, info) => {
  const truncated = info.outputPath("truncated.3mf");
  const rootRelationships = `<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/root.model" Id="r1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>`;
  writeFileSync(
    truncated,
    zipSync({
      "_rels/.rels": strToU8(rootRelationships),
      "3D/root.model": strToU8("<model><broken"),
      "Metadata/project_settings.config": strToU8(JSON.stringify({ printer_settings_id: "Missing Printer" })),
    }),
  );
  const loadError = async (noWarnWhenModifiedGcodes: boolean) => {
    await page.goto("/");
    await page.evaluate(({ record }) => localStorage.setItem("ares.config", JSON.stringify(record)), {
      record: { ...x1cConfig, preferences: { noWarnWhenModifiedGcodes } },
    });
    await page.reload();
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
    await page.getByTestId("project-input").setInputFiles(truncated);
    await expect(page.getByTestId("status")).toContainText("Import failed:", { timeout: 60_000 });
    return page.getByTestId("status").textContent();
  };
  const on = await loadError(true);
  const off = await loadError(false);
  expect(off, "warning preference off must not change the import error").toBe(on);
});
