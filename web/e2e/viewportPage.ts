import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { shownTab } from "./shownTab";

export const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
export const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
export const canvas = (page: Page) => viewport(page).locator("canvas");
export async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}
export async function load(page: Page, path: string | { name: string; buffer: Buffer }) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(
      typeof path === "string" ? fixture(path) : { name: path.name, mimeType: "model/3mf", buffer: path.buffer },
    );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await settled(page);
}

/** Clicks the canvas zoom button (plate view, then selection or bed) and optionally a view key. */
export async function zoomFrame(page: Page, key?: string) {
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  if (key) await page.keyboard.press(key);
  await settled(page);
}
