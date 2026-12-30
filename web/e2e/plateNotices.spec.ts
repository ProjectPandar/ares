import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));

function patched(source: string, out: string, changes: Record<string, unknown>) {
  const entries = unzipSync(readFileSync(source));
  const path = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[path]!)) as Record<string, unknown>;
  Object.assign(config, changes);
  entries[path] = strToU8(JSON.stringify(config));
  writeFileSync(out, zipSync(entries));
  return out;
}

async function setupSnapmaker(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Snapmaker models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function setupBambu(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function openProject(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
}

const twoTools = `${root}tests/parity/type2-tower-entry-z/j1-two-tools.3mf`;
const twoExtruder = `${root}tests/parity/type1-compacted-exit/x1c-two-slots.3mf`;
const snapmakerTwo = `${root}tests/parity/prime-tower-warning/two-extruder.3mf`;

test("switching the second object to PLA clears the PLA/PETG warning", async ({ page }, info) => {
  test.setTimeout(300_000);
  const project = patched(twoTools, info.outputPath("pla-petg.3mf"), {
    filament_type: ["PLA", "PETG"],
    filament_settings_id: ["Snapmaker J1 PLA", "Snapmaker J1 PETG"],
  });
  await setupSnapmaker(page);
  await openProject(page, project);
  const warning = page.getByTestId("slice-warning").filter({ hasText: "PLA and PETG" });
  await expect(warning).toHaveCount(1);
  await expect(warning.locator("p")).toHaveText(
    "Warning:\nPLA and PETG filaments detected in the mixture. Adjust parameters according to the Wiki to ensure print quality.",
  );
  await expect(warning).toHaveAttribute("data-kind", "pla-petg");
  await expect(warning.getByRole("button", { name: "Click Wiki for help.", exact: true })).toBeVisible();

  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "azure.stl" });
  await object.getByText("azure.stl", { exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Change Filament", exact: true }).click();
  await page
    .getByRole("menuitem", {
      name: /^Filament 1:/,
    })
    .click();
  await expect(warning).toHaveCount(0);

  await object.getByText("azure.stl", { exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Change Filament", exact: true }).click();
  await page
    .getByRole("menuitem", {
      name: /^Filament 2:/,
    })
    .click();
  await expect(warning).toHaveCount(1);
});

test("the zero flushing volume notice opens the flushing volumes dialog", async ({ page }, info) => {
  test.setTimeout(300_000);
  const project = patched(twoExtruder, info.outputPath("flushing-zero.3mf"), {
    print_sequence: "by layer",
    enable_prime_tower: "0",
    flush_volumes_matrix: ["0", "0", "10", "0"],
    flush_multiplier: ["1"],
  });
  await setupBambu(page);
  await openProject(page, project);
  const warning = page.getByTestId("slice-warning").filter({ hasText: "Partial flushing volume" });
  await expect(warning).toHaveCount(1);
  await expect(warning).toHaveAttribute("data-kind", "flushing-volume-zero");
  await warning.getByRole("button", { name: "Flushing Volume", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "Flushing volumes for filament change",
    exact: true,
  });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});

test("a broken mixed filament shows the raw error and blocks slicing", async ({ page }, info) => {
  test.setTimeout(300_000);
  const project = patched(snapmakerTwo, info.outputPath("mixed-broken.3mf"), {
    print_sequence: "by layer",
    enable_prime_tower: "0",
    filament_colour: ["#F2754E", "#0000FF", "#00FF00"],
    filament_type: ["PLA", "PLA", "PLA"],
    filament_is_mixed: ["0", "0", "1"],
    filament_mixed_components: ["", "", "1,3"],
    filament_mixed_sublayer_ratios: ["", "", "0.5,0.5"],
    filament_settings_id: ["Snapmaker J1 PLA", "Snapmaker J1 PLA", "Snapmaker J1 PLA"],
  });
  await setupSnapmaker(page);
  await openProject(page, project);
  const error = page.getByTestId("slice-warning").filter({ hasText: "Mixed filament has invalid" });
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Mixed filament has invalid or mismatched components. Please re-edit affected entries.",
  );
  await expect(error).toHaveAttribute("data-kind", "mixed-filament-broken");
  await expect(error).toHaveAttribute("data-level", "error");
  await expect(page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
});
