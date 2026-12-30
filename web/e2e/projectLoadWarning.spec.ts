import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { chooseProjectDrop } from "./projectDrop";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const fixture = new URL("../../tests/parity/orca_cli_ender3.3mf", import.meta.url);
const settingsPath = "Metadata/project_settings.config";
const substitutedKey = "upward_compatible_machine";

function projectFile(malformed: boolean) {
  const archive = unzipSync(readFileSync(fixture));
  const settings = JSON.parse(strFromU8(archive[settingsPath]));
  settings[substitutedKey] = malformed ? ["ok", 1] : [];
  settings.wall_loops = "7";
  // The Bambu Studio fixture's process group comes first; its dirty setting survives preset refresh.
  settings.different_settings_to_system[0] = "wall_loops";
  archive[settingsPath] = strToU8(JSON.stringify(settings));
  return {
    name: malformed ? "malformed.3mf" : "valid-counterpart.3mf",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(zipSync(archive)),
  };
}

async function openProject(page: Page, malformed: boolean, replacing = false, keepDialog = false) {
  const file = projectFile(malformed);
  await page.getByTestId("import-input").setInputFiles(file);
  if (replacing) await chooseProjectDrop(page, "Open as project");
  await expect(page.getByText(`${file.name} - Ares`, { exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  if (keepDialog) return;
  const dialog = page.getByRole("dialog", {
    name: /The configuration file .* was loaded, but some values were not recognized\./,
  });
  if (malformed) await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const process = page.getByTestId("process-settings");
  await process.getByRole("tab", { name: "Strength", exact: true }).click();
  await expect(process.getByRole("spinbutton", { name: "wall_loops", exact: true })).toHaveValue("7");
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
});

test("a malformed project opens with the authored wall loops", async ({ page }) => {
  await openProject(page, true);
});

test("the valid counterpart retains wall loops without a load warning", async ({ page }) => {
  await openProject(page, false);
  await expect(page.getByTestId("load-warning")).toHaveCount(0);
});

test("a malformed project opens the native settings substitution dialog", async ({ page }) => {
  await openProject(page, true, false, true);
  const dialog = page.getByRole("dialog", {
    name: /The configuration file .* was loaded, but some values were not recognized\./,
  });
  await expect(dialog, "successful malformed import should show the settings substitution dialog").toBeVisible();
  await expect(dialog).toContainText("Some values have been replaced. Please check them:");
  await expect(dialog).toContainText(`"${substitutedKey}"`);
  await expect(dialog).toContainText("was replaced with");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await openProject(page, true, true, true);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await openProject(page, false, true);
  await expect(page.getByTestId("load-warning")).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
});
