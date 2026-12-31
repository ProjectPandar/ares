// The Mixed Filament row fades vertically once `filament_mixed_gradient` is on
// (Plater.cpp:4538-4560, FilamentBitmapUtils.cpp:286-298).
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const SOURCE = fileURLToPath(new URL("../../tests/parity/mixed-filament-runtime/alternating.3mf", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/gradient-swatches/", import.meta.url));

function fixture(name: string, gradient: boolean, range = "") {
  const entries = unzipSync(readFileSync(SOURCE));
  const member = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[member]!)) as Record<string, unknown>;
  config.filament_mixed_gradient = ["0", "0", gradient ? "1" : "0"];
  config.filament_mixed_gradient_range = ["", "", range];
  entries[member] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("filament-swatch-3")).toBeVisible();
}

async function rowStyle(page: Page) {
  return page.getByTestId("filament-swatch-3").evaluate((element) => {
    const style = getComputedStyle(element);
    return { backgroundImage: style.backgroundImage, backgroundColor: style.backgroundColor, color: style.color };
  });
}

test("the mixed slot row turns into a vertical fade when gradient is switched on", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await installPrinters(page, "Bambu Lab X1 Carbon");

  await open(page, fixture("mixed-gradient-off.3mf", false));
  const before = await rowStyle(page);
  expect(before.backgroundImage).toBe("none");
  expect(before.backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
  await page.getByTestId("sidebar").screenshot({ path: `${artifacts}mixed-gradient-off.png` });

  await open(page, fixture("mixed-gradient-on.3mf", true));
  const after = await rowStyle(page);
  expect(after.backgroundImage).toMatch(/^linear-gradient\(to top, rgb\(/);
  expect(after.backgroundImage).not.toBe(before.backgroundImage);
  expect(after.color).toBe("rgb(50, 58, 61)");
  const components = page.getByRole("region", { name: "Mixed Filament" }).locator(".mixed-filament-components");
  await expect(components).toHaveText("1 → 2");
  await expect(components).not.toContainText("%");
  await expect(components).toHaveAttribute("title", "1 (50%) → 2 (50%)");
  await page.getByTestId("sidebar").screenshot({ path: `${artifacts}mixed-gradient-on.png` });

  await open(page, fixture("mixed-gradient-reversed.3mf", true, "0.2,0.8"));
  const reversed = page.getByRole("region", { name: "Mixed Filament" }).locator(".mixed-filament-components");
  await expect(reversed).toHaveText("2 → 1");
  await expect(reversed).not.toContainText("%");
  await expect(reversed).toHaveAttribute("title", "2 (50%) → 1 (50%)");
});
