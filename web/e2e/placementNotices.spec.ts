import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/placement-notices/", import.meta.url));
const CANTILEVER = `${root}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const H2D = `${root}tests/parity/brim-extruder-printable/single-pla-right.3mf`;
const IDEX = `${root}tests/parity/imex-plate-routing/whole-file/idex-copy-standard.3mf`;
const TWO_EXTRUDER = `${root}tests/parity/prime-tower-warning/two-extruder.3mf`;

function patched(
  source: string,
  changes: Record<string, unknown>,
  name: string,
  modelSettings?: (text: string) => string,
) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, changes);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  if (modelSettings) {
    const key = "Metadata/model_settings.config";
    entries[key] = strToU8(modelSettings(strFromU8(entries[key])));
  }
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const warnings = (page: Page) => page.getByTestId("slice-warning");
const errors = (page: Page) => warnings(page).filter({ has: page.locator("p", { hasText: /^Error:/ }) });
const slicePlate = (page: Page) =>
  page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
const positionX = (page: Page) => page.getByRole("textbox", { name: "Position X", exact: true });

test("ObjectClashed lists the partly outside object and clears when moved back", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, CANTILEVER);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const original = await positionX(page).inputValue();
  await positionX(page).fill("215");
  await positionX(page).press("Enter");
  const card = errors(page).filter({ hasText: "Following objects are laid over the boundary" });
  await expect(card).toHaveCount(1);
  await expect(card.locator("p")).toHaveText(
    "Error:\nFollowing objects are laid over the boundary of plate or exceeds the height limit:\ncantilever-with-gap\nPlease solve the problem by moving it totally on or off the plate, and confirming that the height is within the build volume.",
  );
  await expect(slicePlate(page)).toBeDisabled();
  await positionX(page).fill(original);
  await positionX(page).press("Enter");
  await expect(card).toHaveCount(0);
  await expect(slicePlate(page)).toBeEnabled();
});

test("extruder unprintable shows Native text and Click here to regroup opens the grouping dialog", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(
    H2D,
    {
      extruder_printable_area: ["0x0,350x0,350x320,0x320", "0x0,60x0,60x200,0x200"],
      extruder_printable_height: ["320", "325"],
    },
    "extruder-unprintable.3mf",
    (text) =>
      text.replace(
        '<metadata key="filament_map_mode" value="Auto For Flush"/>',
        '<metadata key="filament_map_mode" value="Manual"/>\n    <metadata key="filament_maps" value="2"/>',
      ),
  );
  await open(page, project);
  const error = errors(page).filter({ hasText: "exceeds the right nozzle's printable range" });
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Error:\nThe position or size of the model compound.stl exceeds the right nozzle's printable range. Please check and adjust the part's position or size to fit the printable range:\nRight nozzle: X:0-60, Y:0-200, Z:0-325",
  );
  await expect(slicePlate(page)).toBeDisabled();
  await error.getByRole("button", { name: "Click here to regroup", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament grouping" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Auto", exact: true }).click();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(error).toHaveCount(0);
  await expect(slicePlate(page)).toBeEnabled();
});

test("IDEX reserved-zone placement blocks Slice plate and clears when moved back", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, IDEX);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const original = await positionX(page).inputValue();
  await positionX(page).fill("300");
  await positionX(page).press("Enter");
  const error = errors(page).filter({ hasText: "Cannot slice: an object overlaps" });
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Error:\nCannot slice: an object overlaps an area reserved for IDEX/IQEX parallel printing (a secondary zone, or a carriage clearance strip inside the primary zone).",
  );
  await expect(slicePlate(page)).toBeDisabled();
  await positionX(page).fill(original);
  await positionX(page).press("Enter");
  await expect(error).toHaveCount(0);
  await expect(slicePlate(page)).toBeEnabled();
});

test("PrimeTowerOutside appears only after the plate has a slice result", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(TWO_EXTRUDER));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, {
    print_sequence: "by layer",
    wipe_tower_x: ["200"],
    wipe_tower_y: ["50"],
    wipe_tower_rotation_angle: "0",
    extruder_printable_area: ["0x0,10x0"],
    extruder_printable_height: ["200"],
  });
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const model = strFromU8(entries["3D/3dmodel.model"]).replace(/\s*<item objectid="2" p:UUID="0000000f[^>]*\/>/, "");
  entries["3D/3dmodel.model"] = strToU8(model);
  const settings = strFromU8(entries["Metadata/model_settings.config"]).replace(
    /\s*<model_instance>\s*<metadata key="object_id" value="2"\/>\s*<metadata key="instance_id" value="1"\/>[\s\S]*?<\/model_instance>/,
    "",
  );
  entries["Metadata/model_settings.config"] = strToU8(settings);
  const project = `${artifacts}prime-tower-outside.3mf`;
  writeFileSync(project, zipSync(entries));
  await open(page, project);
  const warning = warnings(page).filter({ hasText: "The prime tower extends beyond the plate boundary." });
  await expect(warning).toHaveCount(0);
  await slicePlate(page).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 180_000 });
  await expect(warning).toHaveCount(1);
  await expect(warning.locator("p")).toHaveText("Warning:\nThe prime tower extends beyond the plate boundary.");
  await expect(warning).toHaveAttribute("data-level", "warning");
});
