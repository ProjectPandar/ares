import { fileURLToPath } from "node:url";
import { expect, type Page, type Locator } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

async function chooseCutFile(input: Locator, file: string) {
  await input.evaluate((element) => {
    (element as HTMLInputElement).value = "";
  });
  await input.setInputFiles(file);
}

async function ready(page: Page) {
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function importFirstCut(page: Page, input: Locator, file: string) {
  await chooseCutFile(input, file);
  await expect(page.getByRole("dialog", { name: "Drop project file" })).toHaveCount(0);
  await ready(page);
}

async function importAnotherCut(page: Page, input: Locator, file: string) {
  await chooseCutFile(input, file);
  const dialog = page.getByRole("dialog", { name: "Drop project file" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await ready(page);
}

test("loading a cut object with connectors shows the UpdatedItemsInfo notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFirstCut(
    page,
    page.getByTestId("import-input"),
    `${repositoryRoot}tests/parity/split-painting/meta-part-parts-native.3mf`,
  );
  const notice = page.getByTestId("updated-items-notice");
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await expect(notice).toHaveAttribute("data-level", "print-info");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
});

test("a cut object without connectors does not show the notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFirstCut(
    page,
    page.getByTestId("import-input"),
    `${repositoryRoot}tests/parity/window-export/cut-connectors.3mf`,
  );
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
  await importFirstCut(page, input, file);
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await importAnotherCut(page, input, file);
  await expect(notice).toContainText("2 objects were loaded as parts of cut object.");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await importAnotherCut(page, input, file);
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await page.clock.fastForward(10_001);
  await expect(notice).toHaveCount(0);
  await importAnotherCut(page, input, file);
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
});
