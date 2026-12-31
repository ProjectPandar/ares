import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const MIXED = `${repositoryRoot}tests/parity/mixed-filament-runtime/alternating.3mf`;

const status = (page: Page) => page.getByTestId("status");
const dialog = (page: Page) => page.getByRole("dialog", { name: "Publish 3MF..." });
const warning = (page: Page) => page.getByRole("dialog", { name: "Warning", exact: true });
const checkbox = (page: Page, name: string) => dialog(page).getByRole("checkbox", { name, exact: true });

function patchedFixture(info: TestInfo, name: string, edits: (config: Record<string, unknown>) => void) {
  const entries = unzipSync(readFileSync(MIXED));
  const member = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[member]!)) as Record<string, unknown>;
  edits(config);
  entries[member] = strToU8(JSON.stringify(config));
  const out = info.outputPath(name);
  writeFileSync(out, zipSync(entries));
  return out;
}

async function setTheme(page: Page, theme: "light" | "dark") {
  if (theme === "light") await page.getByRole("button", { name: "Light theme", exact: true }).click();
  else if (await page.getByRole("button", { name: "Dark theme", exact: true }).count())
    await page.getByRole("button", { name: "Dark theme", exact: true }).click();
}

async function openPublish(page: Page, fixture: string, theme?: "light" | "dark") {
  await installPrinters(page, "Bambu Lab X1 Carbon");
  if (theme) await setTheme(page, theme);
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
}

async function openMixed(page: Page, fixture: string, theme?: "light" | "dark") {
  await openPublish(page, fixture, theme);
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "1 (50%) + 2 (50%)", exact: true }).click();
}

test("mixed page draws a ratio bar with both percentages", async ({ page }) => {
  test.setTimeout(120_000);
  await openMixed(page, MIXED);
  const preview = dialog(page).locator('[data-kind="ratio"]');
  await expect(preview).toBeVisible();
  await expect(preview.getByText("50%", { exact: true })).toHaveCount(2);
});

test("gradient mixed page draws the gradient curve", async ({ page }, info) => {
  test.setTimeout(120_000);
  const gradientFixture = patchedFixture(info, "gradient.3mf", (config) => {
    config.filament_mixed_gradient = ["0", "0", "1"];
    config.filament_mixed_gradient_range = ["", "", "0.2,0.8"];
  });
  await openPublish(page, gradientFixture);
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "1 → 2", exact: true }).click();
  const gradient = dialog(page).locator('[data-kind="gradient"]');
  await expect(gradient).toBeVisible();
  await expect(gradient.locator("svg")).toBeVisible();
  const samples = (await gradient.getAttribute("data-samples"))!.split(",").map(Number);
  expect(samples).toHaveLength(257);
  const d = await gradient.locator('path[data-curve="a"]').getAttribute("d");
  const points = [...d!.matchAll(/[ML](-?[0-9.]+),(-?[0-9.]+)/g)].map((match) => [Number(match[1]), Number(match[2])]);
  expect(points).toHaveLength(257);
  for (const index of [0, 1, 64, 128, 255, 256]) {
    expect(points[index]![0]).toBeCloseTo(20 + (index / 256) * 224, 2);
    expect(points[index]![1]).toBeCloseTo(12 + (1 - samples[index]!) * 156, 2);
  }
});

test("three component mixed page draws the triangle weights", async ({ page }, info) => {
  test.setTimeout(120_000);
  const fixture = patchedFixture(info, "triangle.3mf", (config) => {
    config.filament_mixed_components = ["", "", "1,2,1"];
    config.filament_mixed_sublayer_ratios = ["", "", "0.4,0.3,0.3"];
  });
  await openPublish(page, fixture);
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await dialog(page)
    .getByRole("tab", { name: /^1 \(40%\) \+ 2 \(30%\) \+ 1 \(30%\)$/, exact: true })
    .click();
  const preview = dialog(page).locator('[data-kind="triangle"]');
  await expect(preview).toBeVisible();
  await expect(preview.getByText("40%", { exact: true })).toBeVisible();
  await expect(preview.getByText("30%", { exact: true })).toHaveCount(2);
});

test("warning dialog lists disabled and material-not-published components and focuses Cancel", async ({ page }) => {
  test.setTimeout(180_000);
  await openMixed(page, MIXED);
  await checkbox(page, "Enable").check();
  await dialog(page).getByRole("tab", { name: "Bambu PLA Basic", exact: true }).first().click();
  await checkbox(page, "Enable").uncheck();
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning(page)).toBeVisible();
  await expect(warning(page)).toContainText("Some mixed filaments rely on filaments that will not be published:");
  await expect(warning(page)).toContainText("which is not enabled.");
  await expect(warning(page).getByTitle("Filament 3 (mixed)", { exact: true })).toBeVisible();
  await expect(warning(page).getByTitle("Filament 1", { exact: true })).toBeVisible();
  const cancel = warning(page).getByRole("button", { name: "Cancel", exact: true });
  await expect(cancel).toBeFocused();
  await cancel.click();
  await expect(warning(page)).toHaveCount(0);
  await expect(dialog(page)).toBeVisible();
  await checkbox(page, "Enable").check();
  await checkbox(page, "Full Publish").uncheck();
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning(page)).toBeVisible();
  await expect(warning(page)).toContainText(
    "To publish a mixed filament, enable every filament it uses and choose Full Publish or check its Type requirement.",
  );
  await expect(warning(page)).toContainText("whose material will not be published.");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    warning(page).getByRole("button", { name: "Publish anyway", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("alternating.published.3mf");
  await expect(warning(page)).toHaveCount(0);
  await expect(dialog(page)).toHaveCount(0);
});

for (const theme of ["light", "dark"] as const) {
  test(`warning follows the ${theme} theme and Escape closes the warning then the dialog`, async ({ page }) => {
    test.setTimeout(180_000);
    await openMixed(page, MIXED, theme);
    await checkbox(page, "Enable").check();
    await dialog(page).getByRole("tab", { name: "Bambu PLA Basic", exact: true }).first().click();
    await checkbox(page, "Enable").uncheck();
    await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
    await expect(warning(page)).toBeVisible();
    const colors = (locator: ReturnType<typeof dialog>) =>
      locator.evaluate((element) => {
        const css = getComputedStyle(element);
        return { background: css.backgroundColor, color: css.color };
      });
    expect(await colors(warning(page))).toEqual(await colors(dialog(page)));
    await page.keyboard.press("Escape");
    await expect(warning(page)).toHaveCount(0);
    await expect(dialog(page)).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
  });
}
