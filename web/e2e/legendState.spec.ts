import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { printf } from "../app/src/preview/toolPositionFormat";
import { test } from "./failureDiagnostics";
import { pixel } from "./pixels";
import { shownTab } from "./shownTab";

const INNER_POINT: [number, number] = [480, 184];
const TRAVEL_POINT: [number, number] = [584, 168];

async function settledPixel(page: Page, point: [number, number]) {
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect(shownTab(page).getByTestId("viewport")).not.toHaveAttribute("data-drawing");
  return pixel(page, point);
}

async function slicePlate(page: Page) {
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await expect(page.getByTestId("view-type")).toBeVisible();
}

test("hidden roles and options survive a reslice and a plate change, and Line Type restores roles", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);

  const legend = page.getByTestId("legend");
  const inner = legend.getByRole("button", { name: /Inner wall/ });
  const travel = legend.locator("[data-option=Travels]");
  await expect(inner).toHaveAttribute("aria-pressed", "true");
  await expect(travel).toHaveAttribute("aria-pressed", "false");
  const baseInner = await settledPixel(page, INNER_POINT);
  const baseTravel = await settledPixel(page, TRAVEL_POINT);

  await inner.click();
  await expect(inner).toHaveAttribute("aria-pressed", "false");
  await travel.click();
  await expect(travel).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => settledPixel(page, INNER_POINT)).not.toBe(baseInner);
  await expect.poll(() => settledPixel(page, TRAVEL_POINT)).not.toBe(baseTravel);
  const hiddenInner = await settledPixel(page, INNER_POINT);
  const shownTravel = await settledPixel(page, TRAVEL_POINT);

  await slicePlate(page);
  await expect(inner).toHaveAttribute("aria-pressed", "false");
  await expect(travel).toHaveAttribute("aria-pressed", "true");
  expect(await settledPixel(page, INNER_POINT), "Inner wall stays hidden after reslice").toBe(hiddenInner);
  expect(await settledPixel(page, TRAVEL_POINT), "Travel stays shown after reslice").toBe(shownTravel);

  const thumb = (id: number) =>
    page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });
  await thumb(2).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
  await slicePlate(page);
  await expect(inner).toHaveAttribute("aria-pressed", "false");
  await expect(travel).toHaveAttribute("aria-pressed", "true");
  expect(await settledPixel(page, INNER_POINT), "Inner wall stays hidden on plate 2").toBe(hiddenInner);
  expect(await settledPixel(page, TRAVEL_POINT), "Travel stays shown on plate 2").toBe(shownTravel);

  await thumb(1).click();
  await expect(page.getByTestId("slice-plate")).toHaveText("1");
  await expect(inner).toHaveAttribute("aria-pressed", "false");
  await expect(travel).toHaveAttribute("aria-pressed", "true");
  expect(await settledPixel(page, INNER_POINT), "Inner wall stays hidden back on plate 1").toBe(hiddenInner);
  expect(await settledPixel(page, TRAVEL_POINT), "Travel stays shown back on plate 1").toBe(shownTravel);

  const viewType = page.getByTestId("view-type");
  await viewType.selectOption("Speed");
  await expect(legend.locator("[data-option=Travels]")).toHaveAttribute("aria-pressed", "true");
  await viewType.selectOption("FeatureType");
  await expect(legend.getByRole("button", { name: /Inner wall/ })).toHaveAttribute("aria-pressed", "true");
  await expect(legend.locator("[data-option=Travels]")).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => settledPixel(page, INNER_POINT), "Line Type shows Inner wall again").toBe(baseInner);
  expect(await settledPixel(page, TRAVEL_POINT), "Line Type keeps Travel shown").toBe(shownTravel);
});

test("Filament Options stands below Time Estimation", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("ColorPrint");
  await expect(page.getByTestId("filament-legend")).toBeVisible();
  const headings = await page
    .getByTestId("slice-summary")
    .locator("h3, .legend-options-header")
    .evaluateAll((nodes) =>
      nodes.filter((node) => node.getBoundingClientRect().height > 0).map((node) => node.textContent?.trim() ?? ""),
    );
  expect(headings).toEqual(["G-code", "Time Estimation", "Options"]);
});

test("range rows print exact half ties as C printf does", async ({ page }) => {
  test.setTimeout(300_000);
  const files = unzipSync(readFileSync("../tests/parity/custom-gcode-overview/two-plates.3mf"));
  const path = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(files[path]));
  config.outer_wall_speed = "12.5";
  files[path] = strToU8(JSON.stringify(config));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles({
    name: "tie-speed.3mf",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(zipSync(files)),
  });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("Speed");
  const rows = page.getByTestId("legend").locator(".legend-range li");
  await expect(rows.last()).toHaveText(printf(12.5, 0));
});
