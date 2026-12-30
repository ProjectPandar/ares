import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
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
  expect(name).toMatch(/^测试_grusse_[A-Z]+_[\d.]+g_\d+m\d+s\.gcode$/);
  expect(name).not.toContain("_plate_");
  const slicedName = name.replace(/\.gcode$/, ".gcode.3mf");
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
  expect(sliced.suggestedFilename()).toBe(slicedName);
  writeFileSync(
    `${artifacts}names.json`,
    `${JSON.stringify({ gcode: name, sliced: sliced.suggestedFilename() }, null, 2)}\n`,
  );
});
