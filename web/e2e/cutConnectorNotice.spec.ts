import { fileURLToPath } from "node:url";
import { expect, type Page, type Locator } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

async function importCut(page: Page, input: Locator, file: string) {
  await input.evaluate((element) => {
    (element as HTMLInputElement).value = "";
  });
  await input.setInputFiles(file);
  const dialog = page.getByRole("dialog", { name: "Drop project file" });
  await dialog.waitFor({ state: "visible", timeout: 5_000 }).catch(() => {});
  if (await dialog.isVisible()) await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("loading a cut object with connectors shows the UpdatedItemsInfo notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${repositoryRoot}tests/parity/split-painting/meta-part-parts-native.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const notice = page.getByTestId("updated-items-notice");
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await expect(notice).toHaveAttribute("data-level", "print-info");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
});

test("a cut object without connectors does not show the notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${repositoryRoot}tests/parity/window-export/cut-connectors.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("updated-items-notice")).toHaveCount(0);
});

test("two cut objects loaded within the notice time count up and reset after closing or fading", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.clock.install();
  const file = `${repositoryRoot}tests/parity/split-painting/meta-part-parts-native.3mf`;
  const notice = page.getByTestId("updated-items-notice");
  const input = page.getByTestId("import-input");
  const drop = () => importCut(page, input, file);
  await drop();
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await drop();
  await expect(notice).toContainText("2 objects were loaded as parts of cut object.");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await drop();
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await page.clock.fastForward(10_001);
  await expect(notice).toHaveCount(0);
  await drop();
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
});
