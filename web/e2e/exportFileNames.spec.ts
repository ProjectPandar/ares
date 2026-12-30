import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/export-file-names/", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/window-export/one-part.3mf`;

async function downloadBytes(download: import("@playwright/test").Download): Promise<Buffer> {
  return readFileSync((await download.path())!);
}

test("downloads and sliced files use the core's finished filename", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const project = `${artifacts}测试_grüße.3mf`;
  copyFileSync(fixture, project);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  const [gcode] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const name = gcode.suggestedFilename();
  expect(name).toBe("测试_grusse_PETG_2.3g_9m59s.gcode");
  await downloadBytes(gcode);

  const fileButton = page.getByRole("button", { name: "File", exact: true });
  const [sliced] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await fileButton.click();
      await page
        .getByRole("menu", { name: "File", exact: true })
        .getByRole("menuitem", { name: "Export", exact: true })
        .hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: "Export plate sliced file...", exact: true })
        .click();
    })(),
  ]);
  expect(sliced.suggestedFilename()).toBe("测试_grusse_PETG_2.3g_9m59s.gcode.3mf");
  writeFileSync(
    `${artifacts}names.json`,
    `${JSON.stringify({ gcode: name, sliced: sliced.suggestedFilename() }, null, 2)}\n`,
  );
});

test("a broken filename_format shows the original error and exports nothing", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const broken = `${artifacts}broken-name.3mf`;
  const source = unzipSync(readFileSync(fixture));
  const settings = JSON.parse(strFromU8(source["Metadata/project_settings.config"]!)) as Record<string, unknown>;
  settings.filename_format = "{no_such_variable}";
  source["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings, null, "\t"));
  writeFileSync(broken, zipSync(source));
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(broken);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  await page.getByRole("button", { name: "Export G-code file", exact: true }).click();
  await expect(page.getByTestId("export-notice")).toContainText("Processing of the filename_format template failed.");
  expect(downloads).toEqual([]);

  const fileButton = page.getByRole("button", { name: "File", exact: true });
  await fileButton.click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export plate sliced file...", exact: true })
    .click();
  await expect(page.getByTestId("export-notice")).toContainText("Processing of the filename_format template failed.");
  expect(downloads).toEqual([]);
});
