import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { probedTowers } from "./platerOracle";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const TOWER_SOURCE = `${root}tests/parity/acceleration-jerk-variants/endpoint-contact.3mf`;

function towerFixture(directory: string) {
  const path = `${directory}opened-overrides-tower.3mf`;
  const entries = unzipSync(readFileSync(TOWER_SOURCE));
  const key = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[key])) as Record<string, unknown>;
  Object.assign(config, {
    enable_prime_tower: "1",
    wipe_tower_wall_type: "rectangle",
    wipe_tower_rotation_angle: "0",
    wipe_tower_cone_angle: "0",
    prime_tower_brim_width: "0",
    prime_tower_width: "25",
    wipe_tower_x: ["280"],
    wipe_tower_y: ["100"],
  });
  entries[key] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return path;
}

const widthField = (page: Page) => page.getByRole("textbox", { name: "prime_tower_width", exact: true });

test("an opened project without chosen presets applies a prime-tower width edit to the session and keeps the moved tower after reset", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, mode: "expert" },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  mkdirSync(info.outputDir, { recursive: true });
  await page.getByTestId("import-input").setInputFiles(towerFixture(info.outputDir + "/"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  // PartPlate.cpp:4092-4150: margin 1, auto margin 15, tolerance 5; width 25 -> max x 298, stored 280 stays.
  await expect.poll(() => probedTowers(page)).toEqual([[280], [100]]);
  await expect(page.getByTestId("wipe-tower-notice")).toHaveCount(0);
  await page.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  const field = widthField(page);
  await field.fill("60");
  await field.press("Enter");
  await field.blur();
  await expect(field).toHaveValue("60");
  // width 60 -> max x 324 - 60 - 1 = 263; 280 > 263 + 5 -> moved to 324 - 60 - 15 = 249.
  await expect.poll(() => probedTowers(page)).toEqual([[249], [100]]);
  await expect(page.getByTestId("wipe-tower-notice")).toContainText(
    "The prime tower on plate 1 no longer fits where it was placed, so it was moved to free space on the plate.",
  );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const reset = page
    .locator(".option-row")
    .filter({ has: page.getByRole("textbox", { name: "prime_tower_width", exact: true }) })
    .locator("button.option-reset");
  await reset.click();
  await expect(field).toHaveValue("25");
  // The moved position is written into the project config, so resetting the width leaves it at 249.
  await expect.poll(() => probedTowers(page)).toEqual([[249], [100]]);
});
