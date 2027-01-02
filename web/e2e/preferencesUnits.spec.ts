import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const MM_TO_IN = 0.0393700787;

async function openPreferences(page: Page) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function setUnits(page: Page, label: "Metric (mm, g)" | "Imperial (in, oz)") {
  const dialog = await openPreferences(page);
  const units = dialog.getByRole("combobox", { name: "Units" });
  await expect(units).toBeVisible();
  await units.selectOption({ label });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("Units uses W38's stored useInches key and persists across reload", async ({ page }) => {
  await ready(page);
  let dialog = await openPreferences(page);
  const units = dialog.getByRole("combobox", { name: "Units" });
  await expect(units).toHaveValue("0");
  await expect(units.locator("option:checked")).toHaveText("Metric (mm, g)");
  await units.selectOption({ label: "Imperial (in, oz)" });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  const config = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!) as Record<string, unknown>);
  expect(config.useInches).toBe(true);
  expect((config.preferences as Record<string, unknown> | undefined)?.useInches).toBeUndefined();
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  dialog = await openPreferences(page);
  await expect(dialog.getByRole("combobox", { name: "Units" })).toHaveValue("1");
  await expect(dialog.getByRole("combobox", { name: "Units" }).locator("option:checked")).toHaveText(
    "Imperial (in, oz)",
  );
});

test("move and size fields and the cut tool follow Units", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const sizeX = page.getByRole("textbox", { name: "Size X", exact: true });
  await expect(sizeX).toBeVisible();
  const mmPosition = Number(await positionX.inputValue());
  const mmSize = Number(await sizeX.inputValue());
  await setUnits(page, "Imperial (in, oz)");
  await expect(positionX).toHaveValue((mmPosition * MM_TO_IN).toFixed(2));
  await expect(sizeX).toHaveValue((mmSize * MM_TO_IN).toFixed(2));
  await expect(page.getByRole("group", { name: "Position" }).getByText("in", { exact: true }).first()).toBeVisible();
  await expect(page.getByRole("group", { name: "Size" }).getByText("in", { exact: true }).first()).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Rotate (relative)" }).getByText("°", { exact: true }).first(),
  ).toBeVisible();
  await expect(page.getByRole("group", { name: "Scale" }).getByText("%", { exact: true }).first()).toBeVisible();
  await positionX.fill("2");
  await positionX.press("Enter");
  await expect(positionX).toHaveValue("2.00");
  await setUnits(page, "Metric (mm, g)");
  await expect(positionX).toHaveValue("50.80");
  await expect(sizeX).toHaveValue(mmSize.toFixed(2));

  await setUnits(page, "Imperial (in, oz)");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  const panel = page.locator(".cut-panel");
  await expect(panel).toBeVisible();
  const position = panel.getByLabel("Cut position", { exact: true });
  await expect(position).toBeVisible();
  await expect(panel.locator(".cut-unit")).toHaveText("in");
  await expect(panel.locator(".cut-size")).toContainText(" in");
  // Inside the 12 mm prism: the original refuses a plane outside the object (`GLGizmoCut.cpp:1908-1919`).
  await position.fill("0.2");
  await position.blur();
  await expect(position).toHaveValue("0.20");
  await setUnits(page, "Metric (mm, g)");
  await expect(panel.locator(".cut-unit")).toHaveText("mm");
  await expect(position).toHaveValue("5.08");
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
});

test("preview filament usage follows Units", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const estimation = page.getByTestId("legend-estimation");
  await expect(estimation).toContainText("Total Filament:");
  await expect(estimation).toContainText(" m  ");
  await expect(estimation).toContainText("g");
  await expect(page.locator(".legend-roles")).toContainText("m");
  await setUnits(page, "Imperial (in, oz)");
  await expect(estimation).toContainText(" in  ");
  await expect(estimation).toContainText(" oz");
  await expect(page.locator(".legend-roles")).toContainText("in");
  await expect(page.locator(".legend-roles")).toContainText("oz");
  await expect(page.locator(".slice-result-brief")).toContainText(" in / ");
});
