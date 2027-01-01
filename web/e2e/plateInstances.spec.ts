import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { CUBE_FIXTURE, cubeWithTwoCopies } from "./instanceOracle";
import { normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-instances/", import.meta.url));
const FIXTURE = CUBE_FIXTURE;

test("the object menu adds and removes instances, and the copies slice like OrcaSlicer", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });

  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  const menu = page.getByRole("menu", { name: "Object menu" });
  // One instance: "Remove instance" is off (can_decrease_instances).
  await row.click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Instances", exact: true }).click();
  const instances = page.getByRole("menu", { name: "Instances", exact: true });
  await expect(instances.getByRole("menuitem", { name: "Remove instance" })).toBeDisabled();
  await instances.getByRole("menuitem", { name: "Add instance" }).click();
  await expect(row).toContainText("×2");
  // The "+" shortcut on the selected object.
  await page.keyboard.press("+");
  await expect(row).toContainText("×3");
  await page.screenshot({ path: `${artifacts}three.png` });
  // "-" removes the last copy, "+" puts it back where it was.
  await page.keyboard.press("-");
  await expect(row).toContainText("×2");
  await page.keyboard.press("+");
  await expect(row).toContainText("×3");

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${artifacts}browser.gcode`);
  const gcode = readFileSync(`${artifacts}browser.gcode`, "utf8");

  const oracle = `${artifacts}two-copies.3mf`;
  writeFileSync(oracle, cubeWithTwoCopies());
  const legs = {
    official: orcaPlate(oracle, 1, "official", `${repositoryRoot}${FIXTURE}`),
    seeded: orcaPlate(oracle, 1, "seeded", `${repositoryRoot}${FIXTURE}`),
  };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null ? "skipped" : native === normalize(gcode, "Ares") ? "PASS" : "FAIL",
    ]),
  );
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify(
      {
        fixture: FIXTURE,
        edits: ["object menu: Add instance", "+", "-", "+"],
        oracle: "OrcaSlicer --slice 1 of the exported project with the two copies (official and seed-replay legs)",
        evidence: "ordered_bytes_generator_only",
        results,
      },
      null,
      2,
    )}\n`,
  );
  for (const [leg, outcome] of Object.entries(results))
    expect(outcome, `browser plate 1 vs ${leg} OrcaSlicer`).not.toBe("FAIL");
});
