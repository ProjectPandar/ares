import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/scan-unretract-comment/stock-control.3mf`;
const CONFIG = "Metadata/project_settings.config";

async function pickExport(page: Page, label: string): Promise<Download> {
  const file = page.getByRole("button", { name: "File", exact: true });
  const menu = page.getByRole("menu", { name: "File", exact: true });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await file.click();
      await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: label, exact: true })
        .click();
    })(),
  ]);
  return download;
}

async function configOf(download: Download) {
  const archive = unzipSync(readFileSync((await download.path())!));
  return JSON.parse(strFromU8(archive[CONFIG]!)) as Record<string, string | string[]>;
}

test("an opened project's edits reach Save Project, Generic 3MF and the sliced file", async ({ page }, info) => {
  test.setTimeout(300_000);
  const entries = unzipSync(readFileSync(fixture));
  const config = JSON.parse(strFromU8(entries[CONFIG]!)) as Record<string, unknown>;
  entries[CONFIG] = strToU8(
    JSON.stringify({ ...config, filament_extruder_variant: ["Direct Drive Standard", "Direct Drive Standard"] }),
  );
  const project = info.outputPath("two-filament.3mf");
  writeFileSync(project, zipSync(entries));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  await page.getByRole("button", { name: "Filament 2 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("slider", { name: "Settings mode" }).press("End");
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.5");
  await density.press("Enter");
  await expect(density).toHaveValue("1.5");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.12");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.12");

  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });

  const saved = await configOf(await downloadProjectFile(page, info.outputPath("saved.3mf")));
  const generic = await configOf(await pickExport(page, "Export Generic 3MF..."));
  const sliced = await configOf(await pickExport(page, "Export plate sliced file..."));
  expect(saved.layer_height).toBe("0.12");
  expect((saved.filament_density as string[])[1]).toBe("1.5");
  expect(generic).toEqual(saved);
  expect(sliced).toEqual(saved);
});
