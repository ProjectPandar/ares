// A catalog change must drop cached selected-filament facts so the next rule call refetches them.
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const CUBE = `${root}tests/parity/cube10.stl`;
const artifacts = `${root}target/web-e2e/settings-rules-catalog/`;

function filamentPreset(name: string, kind: "PETG" | "PLA"): string {
  mkdirSync(artifacts, { recursive: true });
  const path = `${artifacts}${name.replaceAll(" ", "-")}.json`;
  writeFileSync(
    path,
    JSON.stringify({
      filament_settings_id: [name],
      from: "User",
      inherits: `Generic ${kind} @System`,
      is_custom_defined: "0",
      name,
      version: "2.4.0.2",
    }),
  );
  return path;
}

async function installRequestCount(page: Page) {
  await page.addInitScript(() => {
    const counts = ((window as unknown as { ruleRequests: { cacheProbe: number } }).ruleRequests = { cacheProbe: 0 });
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: unknown[]) {
      const record = message as { kind?: string; names?: string[]; keys?: string[] };
      if (
        record?.kind === "catalogPresetValues" &&
        record.names?.includes("Cache Probe") &&
        record.keys?.includes("filament_type") &&
        record.keys?.includes("filament_soluble")
      ) {
        counts.cacheProbe += 1;
      }
      return post.apply(this, [message, ...rest] as Parameters<Worker["postMessage"]>);
    };
  });
}

async function expertMode(page: Page) {
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
}

test("a catalog change refreshes the cached selected filament facts", async ({ page }) => {
  test.setTimeout(300_000);
  await installRequestCount(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  const presetOptions = async (button: ReturnType<Page["locator"]>, name: string) => {
    await button.click();
    const list = page.getByRole("listbox", { name, exact: true });
    await expect(list).toBeVisible();
    const names = await list.getByRole("option").allTextContents();
    await page.keyboard.press("Escape");
    return names;
  };
  const filament1 = page.getByRole("button", { name: "Filament 1 preset", exact: true });
  await page.getByTestId("preset-import-input").setInputFiles(filamentPreset("Cache Probe", "PETG"));
  await expect.poll(() => presetOptions(filament1, "Filament 1 preset"), { timeout: 30_000 }).toContain("Cache Probe");
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  const filament2 = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await expect(filament2).toBeVisible({ timeout: 60_000 });
  await filament2.click();
  await page
    .getByRole("listbox", { name: "Filament 2 preset", exact: true })
    .getByRole("option", { name: "Cache Probe", exact: true })
    .click();
  await expect(filament2).toHaveText("Cache Probe");

  const process = page.getByTestId("process-settings");
  const field = (key: string) => process.locator(`[data-option="${key}"]`);
  const dialog = page.getByTestId("config-rules-dialog");
  await process.getByRole("tab", { name: "Support", exact: true }).click();
  await field("enable_support").check();
  const support = field("support_filament");
  await support.click();
  await page.getByRole("menuitemradio", { name: /^Filament 2: PETG$/ }).click();
  await expect(dialog).toBeVisible({ timeout: 10_000 });
  await expect(dialog.locator(".notice")).toContainText("Non-soluble support materials are not recommended");
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const baseline = await page.evaluate(
    () => (window as unknown as { ruleRequests: { cacheProbe: number } }).ruleRequests.cacheProbe,
  );
  expect(baseline).toBeGreaterThan(0);

  await page.getByTestId("preset-import-input").setInputFiles(filamentPreset("Cache Marker", "PLA"));
  await expect.poll(() => presetOptions(filament1, "Filament 1 preset"), { timeout: 30_000 }).toContain("Cache Marker");
  await expect
    .poll(
      () =>
        page.evaluate(() => (window as unknown as { ruleRequests: { cacheProbe: number } }).ruleRequests.cacheProbe),
      { timeout: 10_000 },
    )
    .toBeGreaterThan(baseline);
});
