import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const BRIM = `${repositoryRoot}tests/parity/type1-generated-footprint/brim-off.3mf`;
const MIXED = `${repositoryRoot}tests/parity/mixed-filament-runtime/alternating.3mf`;
const WINDOW_MIXED = `${repositoryRoot}tests/parity/published-window/mixed.published.3mf`;
const KEYS = [
  "orca_published",
  "orca_published_keys",
  "orca_published_material_keys",
  "orca_published_config",
  "orca_published_extruder_layout",
] as const;

const status = (page: Page) => page.getByTestId("status");
const dialog = (page: Page) => page.getByRole("dialog", { name: "Publish 3MF..." });
const fileMenu = (page: Page) => page.getByRole("menu", { name: "File", exact: true });
const checkbox = (page: Page, name: string) => dialog(page).getByRole("checkbox", { name, exact: true });

function decodeXml(value: string) {
  return value
    .replace(/&#x([0-9a-f]+);/gi, (_, hex) => String.fromCodePoint(Number.parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, number) => String.fromCodePoint(Number.parseInt(number, 10)))
    .replaceAll("&quot;", '"')
    .replaceAll("&apos;", "'")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&");
}

function publishedMetadata(bytes: Uint8Array) {
  const model = strFromU8(unzipSync(bytes)["3D/3dmodel.model"]!);
  const metadata: Record<string, string> = {};
  for (const match of model.matchAll(/<metadata name="([^"]+)">([\s\S]*?)<\/metadata>/g)) {
    metadata[match[1]!] = decodeXml(match[2]!);
  }
  return metadata;
}

async function open(page: Page, fixture: string, layerHeight = "0.24") {
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  const field = page.getByRole("textbox", { name: "layer_height", exact: true });
  await field.fill(layerHeight);
  await field.press("Enter");
  await expect(field).toHaveValue(layerHeight);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
}

test("enabling a mixed slot enables and full-publishes its component slots and exports like the window", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await open(page, MIXED);
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  const mixed = dialog(page).getByRole("tab", { name: "1 (50%) + 2 (50%)", exact: true });
  await mixed.click();
  await checkbox(page, "Enable").check();
  await dialog(page).getByRole("tab", { name: "Bambu PLA Basic", exact: true }).first().click();
  await expect(checkbox(page, "Enable")).toBeChecked();
  await expect(checkbox(page, "Full Publish")).toBeChecked();
  await dialog(page).getByRole("tab", { name: "1 (50%) + 2 (50%)", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog(page).getByRole("button", { name: "OK", exact: true }).click(),
  ]);
  const actual = publishedMetadata(new Uint8Array(readFileSync((await download.path())!)));
  const expected = publishedMetadata(new Uint8Array(readFileSync(WINDOW_MIXED)));
  for (const key of KEYS) expect(actual[key], key).toBe(expected[key]);
});

test("All and None skip rows greyed by Full Publish and never clear Full Publish", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, BRIM);
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await checkbox(page, "Enable").check();
  const row = dialog(page).locator('[data-option="filament_long_retractions_when_cut"] input');
  await row.check();
  await checkbox(page, "Full Publish").check();
  await dialog(page).getByRole("button", { name: "None", exact: true }).click();
  await expect(checkbox(page, "Enable")).not.toBeChecked();
  await checkbox(page, "Enable").check();
  await expect(checkbox(page, "Full Publish")).toBeChecked();
  await expect(row).toBeChecked();
  await expect(row).toBeDisabled();
});

test("filter text uses section/page/group/label/value/unit and pseudo filters change controls and messages", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page, BRIM);
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  const search = dialog(page).getByPlaceholder("Type to filter...");
  await search.fill("Process Quality Layer height Layer height 0.24 mm");
  await expect(dialog(page).locator('[data-option="layer_height"]')).toBeVisible();
  await search.fill(" process");
  await expect(dialog(page)).toContainText("No matching items...");
  await search.fill("wall loops");
  await expect(dialog(page).getByRole("tab", { name: "Strength", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(dialog(page).locator('[data-option="wall_loops"]')).toBeVisible();
  await search.fill("");
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await dialog(page).locator('[data-option="layer_height"] input').uncheck();
  await dialog(page).getByRole("button", { name: "Filter", exact: true }).click();
  const menu = dialog(page).getByRole("menu", { name: "Filter", exact: true });
  await expect(menu.getByRole("menuitem", { name: "Select All", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Select visible", exact: true })).toBeDisabled();
  await expect(menu.getByRole("menuitemcheckbox", { name: "Filter selected", exact: true })).toBeVisible();
  await menu.getByRole("menuitemcheckbox", { name: "Filter selected", exact: true }).click();
  await expect(dialog(page).getByRole("button", { name: "All", exact: true })).toHaveCount(0);
  await expect(dialog(page).getByRole("button", { name: "Filter selected ×", exact: true })).toBeVisible();
  await expect(dialog(page)).toContainText("No selected items...");
  await search.focus();
  await expect(dialog(page).getByRole("button", { name: "All", exact: true })).toBeVisible();
  await dialog(page).getByRole("button", { name: "All", exact: true }).click();
  await dialog(page).getByRole("button", { name: "Filter", exact: true }).click();
  await menu.getByRole("menuitemcheckbox", { name: "Filter non-selected", exact: true }).click();
  await expect(dialog(page).getByRole("button", { name: "Filter non-selected ×", exact: true })).toBeVisible();
  await expect(dialog(page)).toContainText("All items selected...");
  await dialog(page).getByRole("button", { name: "Filter non-selected ×", exact: true }).click();
  await expect(dialog(page).getByRole("button", { name: "All", exact: true })).toBeVisible();
});

test("filter menu disables by filter state, shows check marks and toggles Select visible with pseudo clear", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page, BRIM);
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  const search = dialog(page).getByPlaceholder("Type to filter...");
  await search.fill("layer height");
  await dialog(page).getByRole("button", { name: "Filter", exact: true }).click();
  let menu = dialog(page).getByRole("menu", { name: "Filter", exact: true });
  await expect(menu.getByRole("menuitem", { name: "Select All", exact: true })).toBeDisabled();
  await expect(menu.getByRole("menuitem", { name: "Select visible", exact: true })).toBeEnabled();
  await menu.getByRole("menuitemcheckbox", { name: "Filter non-selected", exact: true }).click();
  await expect(dialog(page).getByRole("button", { name: "Filter non-selected ×", exact: true })).toBeVisible();
  await dialog(page).getByRole("button", { name: "Filter", exact: true }).click();
  menu = dialog(page).getByRole("menu", { name: "Filter", exact: true });
  await expect(menu.getByRole("menuitemcheckbox", { name: "Filter non-selected", exact: true })).toBeChecked();
  await menu.getByRole("menuitem", { name: "Deselect visible", exact: true }).click();
  await expect(dialog(page).getByRole("button", { name: "All", exact: true })).toBeVisible();
  await expect(search).toHaveValue("");
  await dialog(page).locator('[data-option="layer_height"] input').uncheck();
  await search.fill("layer height");
  await dialog(page).getByRole("button", { name: "Filter", exact: true }).click();
  menu = dialog(page).getByRole("menu", { name: "Filter", exact: true });
  await menu.getByRole("menuitem", { name: "Select visible", exact: true }).click();
  await expect(dialog(page).locator('[data-option="layer_height"] input')).toBeChecked();
});

test("a failed export closes the dialog and shows the separate Publish message window", async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(() => {
    const Base = window.Worker;
    window.Worker = class extends Base {
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      postMessage(message: any, options?: any) {
        const request = message as { id?: number; kind?: string };
        if (request?.kind === "platerExportPublished3mfWithProfiles" || request?.kind === "platerExportPublished3mf") {
          setTimeout(
            () =>
              this.dispatchEvent(
                new MessageEvent("message", { data: { id: request.id, ok: false, error: "disk full" } }),
              ),
            0,
          );
          return;
        }
        super.postMessage(message, options);
      }
    };
  });
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await open(page, BRIM);
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  const error = page.getByRole("dialog", { name: "Publish", exact: true });
  await expect(error).toBeVisible();
  await expect(error).toContainText(
    "Failed to export the published 3MF file.\nPlease check whether the folder exists online or if other programs have the file open.",
  );
  expect(errors.some((text) => text.includes("disk full"))).toBe(true);
  await error.getByRole("button", { name: "OK", exact: true }).click();
  await expect(error).toHaveCount(0);
});
