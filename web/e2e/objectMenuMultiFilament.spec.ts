import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

const root = fileURLToPath(new URL("../../", import.meta.url));
const ASSIGNED = readFileSync(`${root}tests/parity/type2-tower-entry-z/j1-two-tools.3mf`);

function initiallySameFilament() {
  const files = unzipSync(ASSIGNED);
  const model = strFromU8(files["Metadata/model_settings.config"]);
  files["Metadata/model_settings.config"] = strToU8(
    model.replace(/(<metadata key="extruder" value=")2("\s*\/>)/, "$11$2"),
  );
  return Buffer.from(zipSync(files));
}

async function open(page: import("@playwright/test").Page, buffer: Buffer) {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Snapmaker models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "two.3mf", mimeType: "application/octet-stream", buffer });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("multi-object Change Filament assigns both objects in one undo step", async ({ page }) => {
  await open(page, initiallySameFilament());
  const tree = page.getByTestId("object-list");
  const coral = tree.getByRole("treeitem").filter({ hasText: "coral.stl" });
  const azure = tree.getByRole("treeitem").filter({ hasText: "azure.stl" });
  await coral.getByText("coral.stl", { exact: true }).click();
  await page.keyboard.down("Control");
  await azure.getByText("azure.stl", { exact: true }).click();
  await page.keyboard.up("Control");
  await coral.getByText("coral.stl", { exact: true }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Set Filament for selected items", exact: true }).click();
  await page.getByRole("menuitem", { name: /^Filament 2/ }).click();
  await expect(coral.getByRole("img", { name: "Filament 2" })).toBeVisible();
  await expect(azure.getByRole("img", { name: "Filament 2" })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(coral.getByRole("img", { name: "Filament 1" })).toBeVisible();
  await expect(azure.getByRole("img", { name: "Filament 1" })).toBeVisible();
});

test("multi-part Change Filament assigns both parts in one undo step and saves extruder 2", async ({ page }) => {
  await open(page, readFileSync(`${root}tests/parity/acceleration-jerk-variants/endpoint-contact.3mf`));
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).click();
  const rows = tree.getByRole("treeitem");
  const parts = rows.filter({ has: page.locator('[data-role="part"], .part-row') });
  let targets = await parts.all();
  if (targets.length < 2) {
    const all = await rows.all();
    targets = all.slice(2, 4);
  }
  await targets[0].click();
  await page.keyboard.down("Control");
  await targets[1].click();
  await page.keyboard.up("Control");
  await targets[0].click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Set Filament for selected items", exact: true }).click();
  await page.getByRole("menuitem", { name: /^Filament 2/ }).click();
  await expect(tree.getByRole("img", { name: "Filament 2" })).toHaveCount(2);
  const saved = `${root}target/web-e2e/multi-part-filament.3mf`;
  await downloadProjectFile(page, saved);
  const model = strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
  expect(model.match(/<metadata key="extruder" value="2"\s*\/>/g)).toHaveLength(2);
  await page.keyboard.press("Control+z");
  await expect(tree.getByRole("img", { name: "Filament 1" })).toHaveCount(2);
  await tree.getByRole("treeitem").first().click({ button: "right" });
  await page.keyboard.press("Escape");
});
