import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

const dome = fileURLToPath(new URL("../../tests/parity/object-layer-profiles/dome.3mf", import.meta.url));
const profileMember = "Metadata/layer_heights_profile.txt";

function profile(path: string) {
  const member = unzipSync(readFileSync(path))[profileMember];
  return member && strFromU8(member);
}

async function save(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
  return profile(path);
}

function layerSchedule(path: string) {
  return readFileSync(path, "utf8").match(/^;(?:Z|HEIGHT):[^\r\n]+/gm);
}

async function slice(page: Page, info: TestInfo, name: string) {
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const pending = page.waitForEvent("download");
  await nav.getByRole("button", { name: "Export G-code file", exact: true }).click();
  const path = info.outputPath(`${name}.gcode`);
  await (await pending).saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
  return layerSchedule(path);
}

test("adapt, smooth and reset the selected object's saved and sliced layer heights", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });

  const fixedSchedule = await slice(page, info, "fixed");
  expect(fixedSchedule?.length).toBeGreaterThan(0);
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await expect(toggle).toBeEnabled();
  await toggle.click();
  await expect(page.getByLabel("Quality / Speed")).toHaveValue("0.5");
  await expect(page.getByLabel("Radius")).toHaveValue("5");
  await expect(page.getByRole("checkbox", { name: "Keep min" })).not.toBeChecked();
  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(status).toHaveText("Ready to slice");
  const adaptive = await save(page, info, "adaptive");
  expect(adaptive).toMatch(/^object_id=1\|0\.000000;0\.300000;/);

  await page.getByRole("button", { name: "Smooth", exact: true }).click();
  const smooth = await save(page, info, "smooth");
  expect(smooth).toMatch(/^object_id=1\|0\.000000;0\.300000;/);
  expect(smooth).not.toEqual(adaptive);
  const smoothSchedule = await slice(page, info, "smooth");
  expect(smoothSchedule).toHaveLength(54);
  expect(smoothSchedule).not.toEqual(fixedSchedule);

  if (process.env.ARES_E2E_LAYER_HEIGHT_GUI) {
    expect(adaptive).toBe(profile(join(process.env.ARES_E2E_LAYER_HEIGHT_GUI, "dome-q050.3mf")));
    expect(smooth).toBe(profile(join(process.env.ARES_E2E_LAYER_HEIGHT_GUI, "dome-q050-smooth.3mf")));
  }
  const core = process.env.ARES_E2E_LAYER_HEIGHT_CORE;
  if (core) {
    expect(adaptive).toBe(readFileSync(join(core, "adaptive.txt"), "utf8"));
    expect(smooth).toBe(readFileSync(join(core, "smooth.txt"), "utf8"));
    expect(smoothSchedule).toEqual(layerSchedule(join(core, "smooth.gcode")));
  }

  if (!(await page.getByRole("button", { name: "Reset", exact: true }).isVisible())) await toggle.click();
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(status).toHaveText("Ready to slice");
  expect(await save(page, info, "reset")).toBeUndefined();
  expect(await slice(page, info, "reset")).toEqual(fixedSchedule);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(status).toHaveText("Ready to slice");
  expect(await save(page, info, "undo-reset")).toBe(smooth);
});
