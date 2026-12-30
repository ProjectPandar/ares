import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/fix-model-info/non-round.3mf";

async function openPreferences(page: Page) {
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  return dialog;
}

async function chooseOutput(page: Page, label: string) {
  await page.getByRole("button", { name: "Output options", exact: true }).click();
  await page
    .getByRole("menu", { name: "Output options", exact: true })
    .getByRole("menuitemradio", { name: label, exact: true })
    .click();
}

test("Remember last print action restores the chosen Output action after reload", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const preferences = await openPreferences(page);
  const remember = preferences.getByRole("checkbox", { name: "Remember last print action", exact: true });
  await expect(remember).not.toBeChecked();
  await expect(remember).toHaveAttribute(
    "title",
    "If enabled, OrcaSlicer will remember the last selected option in the print button's dropdown (e.g. Print, Export plate sliced file, Export G-code file) and use it as the default on next startup.",
  );
  await remember.check();
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);

  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const output = page.getByRole("navigation").getByRole("group", { name: "Output", exact: true });
  await expect(output.getByRole("button", { name: "Export G-code file", exact: true })).toBeVisible();
  await chooseOutput(page, "Print plate");
  await expect(output.getByRole("button", { name: "Print plate", exact: true })).toBeVisible();
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config") ?? "null"));
  expect(stored.preferences.rememberPrintAction).toBe(true);
  expect(stored.lastPrintAction).toBe("print_plate");

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(output.getByRole("button", { name: "Print plate", exact: true })).toBeVisible();
});

test("without Remember last print action the chosen Output action is not restored", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript((config) => {
    localStorage.setItem("ares.config", JSON.stringify(config));
  }, FIRST_RUN_CONFIG);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await chooseOutput(page, "Print plate");
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config") ?? "null"));
  expect(stored.lastPrintAction).toBeUndefined();
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(
    page.getByRole("navigation").getByRole("group", { name: "Output", exact: true }).getByRole("button", {
      name: "Export G-code file",
      exact: true,
    }),
  ).toBeVisible();
});
