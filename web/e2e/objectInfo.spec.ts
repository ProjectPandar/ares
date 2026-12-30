import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { fitObjects, fixture, selectBoth, viewport } from "./measureFixture";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

async function load(page: Page, fixturePath: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixturePath}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("object info is a closable PrintInfo that lasts past ten seconds and returns on selection", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.clock.install();
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}tests/parity/fix-model-info/non-round.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const info = page.getByTestId("object-info-notice");
  await expect(info).toBeVisible();
  await expect(info).toHaveAttribute("data-level", "print-info");
  await expect(info).toHaveAttribute("data-warning", "false");
  await expect(info).toHaveAttribute("role", "status");
  await page.clock.fastForward(11_000);
  await expect(info).toBeVisible();
  await info.getByRole("button", { name: "Close", exact: true }).click();
  await expect(info).toHaveCount(0);
  await page.getByTestId("object-list").getByRole("treeitem").first().click();
  await expect(info).toBeVisible();
});

test("object info is hidden in Preview and the assembly view, then shown again in Prepare", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, "tests/parity/fix-model-info/non-round.3mf");
  const info = page.getByTestId("object-info-notice");
  await expect(info).toBeVisible();
  const text = await info.locator(".notification-body p").innerText();
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/\/preview$/);
  await expect(info).toBeHidden();
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await expect(page).toHaveURL(/\/prepare$/);
  await expect(info).toBeVisible();
  await expect(info.locator(".notification-body p")).toHaveText(text);

  await openApp(page);
  await importAppFixture(page, "assemble.3mf", new Uint8Array(fixture()));
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await selectBoth(page);
  await fitObjects(page);
  await expect(info).toBeVisible();
  await page.keyboard.press("y");
  await expect(page.getByRole("region", { name: "Assemble", exact: true })).toBeVisible();
  await expect(info).toBeHidden();
  await page
    .getByRole("region", { name: "Assemble", exact: true })
    .getByRole("button", { name: "Done", exact: true })
    .click();
  await expect(page.getByRole("region", { name: "Assemble", exact: true })).toHaveCount(0);
  await expect(info).toBeVisible();
});

test("a fully selected multi-copy object shows no object info, but one copy shows its size", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, "tests/parity/fix-model-info/three-instance.3mf");
  const info = page.getByTestId("object-info-notice");
  await expect(info).toHaveCount(0);
  await page.getByRole("button", { name: "Toggle parts" }).click();
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "Instance 1" }).click();
  await expect(info).toBeVisible();
  await expect(info).toContainText("Object name: cut-prism.stl");
  await expect(info).toContainText("Size: ");
});

test("object info formats inches when use_inches is enabled", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(
    (config) => {
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, useInches: true },
  );
  await load(page, "tests/parity/fix-model-info/non-round.3mf");
  const info = page.getByTestId("object-info-notice");
  await expect(info).toBeVisible();
  await expect(info).toContainText("Size: 0.486024 x 0.486024 x 0.486024 in\n");
  await expect(info).toContainText("Volume: 0.114808 in³\n");
  await expect(info).not.toContainText(" mm");
});
