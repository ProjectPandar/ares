import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const views = (page: Page) => page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true });
const row = (page: Page, id: string) => views(page).locator(`[data-shortcut="${id}"]`);
const stored = (page: Page) =>
  page.evaluate(() => (JSON.parse(localStorage.getItem("ares.config") ?? "{}").shortcuts ?? {}) as unknown);

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("editor pages, conflict question, reset and unbound overrides", async ({ page }) => {
  await ready(page);
  await page.keyboard.press("?");
  const dialog = views(page);
  for (const tab of ["Global", "Prepare", "Painting", "Objects list", "Preview"])
    await expect(dialog.getByRole("tab", { name: tab, exact: true })).toBeVisible();
  await expect(dialog.getByRole("tab", { name: "Prepare", exact: true })).toHaveAttribute("aria-selected", "true");
  mkdirSync(fileURLToPath(new URL("../../target/web-e2e/shortcuts/", import.meta.url)), { recursive: true });
  await page.screenshot({
    path: fileURLToPath(new URL("../../target/web-e2e/shortcuts/editor-page.png", import.meta.url)),
  });
  await expect(row(page, "Arrange").locator("kbd")).toHaveText("A");
  await expect(row(page, "Arrange").getByRole("button", { name: "Reset Arrange all objects" })).toHaveCount(0);

  await row(page, "Arrange").getByRole("button", { name: "Edit Arrange all objects" }).click();
  let capture = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await expect(capture.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await page.keyboard.press("q");
  await expect(capture.getByRole("status")).toHaveText(
    "Already assigned to Auto orient all/selected objects. Press OK to reassign it.",
  );
  await capture.getByRole("button", { name: "OK", exact: true }).click();
  let question = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await expect(question).toContainText(
    "Q is assigned to Auto orient all/selected objects. Reassign it to Arrange all objects?",
  );
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(row(page, "Arrange").locator("kbd")).toHaveText("A");

  await row(page, "Arrange").getByRole("button", { name: "Edit Arrange all objects" }).click();
  capture = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await page.keyboard.press("q");
  await capture.getByRole("button", { name: "OK", exact: true }).click();
  question = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await question.getByRole("button", { name: "OK", exact: true }).click();
  await expect(row(page, "Arrange").locator("kbd")).toHaveText("Q");
  await expect(row(page, "Orient").locator("kbd")).toHaveText("Unbound");
  expect(await stored(page)).toEqual({ arrange: "Q", orient: "none" });

  await row(page, "Orient").getByRole("button", { name: "Edit Auto orient all/selected objects" }).click();
  capture = page.getByRole("dialog", { name: "Auto orient all/selected objects", exact: true });
  await page.keyboard.press("a");
  await capture.getByRole("button", { name: "OK", exact: true }).click();
  await expect(row(page, "Orient").locator("kbd")).toHaveText("A");

  await row(page, "Arrange").getByRole("button", { name: "Reset Arrange all objects" }).click();
  question = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await expect(question).toContainText(
    "The default A is assigned to Auto orient all/selected objects. Reassign it to Arrange all objects?",
  );
  await question.getByRole("button", { name: "OK", exact: true }).click();
  await expect(row(page, "Arrange").locator("kbd")).toHaveText("A");
  await expect(row(page, "Arrange").getByRole("button", { name: "Reset Arrange all objects" })).toHaveCount(0);
  await expect(row(page, "Orient").locator("kbd")).toHaveText("Unbound");
  expect(await stored(page)).toEqual({ orient: "none" });

  await row(page, "Orient").getByRole("button", { name: "Reset Auto orient all/selected objects" }).click();
  await expect(row(page, "Orient").locator("kbd")).toHaveText("Q");
  await expect(row(page, "Orient").getByRole("button", { name: "Reset Auto orient all/selected objects" })).toHaveCount(
    0,
  );
  expect(await stored(page)).toEqual({});
});

test("capture rejects typing global keys and step chords, browser note, unbind persists and Reset clears", async ({
  page,
}) => {
  await ready(page);
  await page.keyboard.press("?");
  await views(page).getByRole("tab", { name: "Global", exact: true }).click();
  const preferenceRow = row(page, "Preferences");
  await expect(preferenceRow.locator("kbd")).toHaveText("Ctrl+P");
  await expect(preferenceRow).toContainText("The browser may use this key itself");
  await preferenceRow.getByRole("button", { name: "Edit Preferences" }).click();
  const capture = page.getByRole("dialog", { name: "Preferences", exact: true });
  await page.keyboard.press("b");
  await expect(capture.getByRole("status")).toContainText("A key that types a character cannot be a global shortcut.");
  await expect(capture.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await page.keyboard.press("Control+Alt+p");
  await expect(capture.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  await capture.getByRole("button", { name: "Unbind", exact: true }).click();
  await expect(preferenceRow.locator("kbd")).toHaveText("Unbound");
  expect(await stored(page)).toEqual({ preferences: "none" });

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Keyboard Shortcuts" }).click();
  await expect(views(page).getByRole("tab", { name: "Global", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(row(page, "Preferences").locator("kbd")).toHaveText("Unbound");
  await row(page, "Preferences").getByRole("button", { name: "Reset Preferences" }).click();
  await expect(row(page, "Preferences").locator("kbd")).toHaveText("Ctrl+P");
  expect(await stored(page)).toEqual({});

  await views(page).getByRole("tab", { name: "Prepare", exact: true }).click();
  await row(page, "Arrange").getByRole("button", { name: "Edit Arrange all objects" }).click();
  const stepCapture = page.getByRole("dialog", { name: "Arrange all objects", exact: true });
  await page.keyboard.press("Shift+ArrowLeft");
  await expect(stepCapture.getByRole("status")).toHaveText(
    "Shift and Ctrl with this key belong to Move selection 10mm in negative X direction and cannot be assigned.",
  );
  await expect(stepCapture.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(stepCapture).toHaveCount(0);
  await expect(views(page)).toBeVisible();
});
