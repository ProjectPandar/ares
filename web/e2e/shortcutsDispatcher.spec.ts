import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

type KeySpec = { key: string; code: string; ctrlKey?: boolean };

async function dispatchKey(page: Page, spec: KeySpec) {
  return page.evaluate((values) => {
    const event = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: values.key,
      code: values.code,
      ctrlKey: values.ctrlKey ?? false,
    });
    document.body.dispatchEvent(event);
    return event.defaultPrevented;
  }, spec);
}

test("the shortcut dispatcher prevents default only for a matched available action", async ({ page }) => {
  await ready(page);
  expect(await dispatchKey(page, { key: "g", code: "KeyG", ctrlKey: true })).toBe(false);
  expect(await dispatchKey(page, { key: "r", code: "KeyR", ctrlKey: true })).toBe(false);
  expect(await dispatchKey(page, { key: "?", code: "Slash" })).toBe(true);
  await expect(page.getByRole("dialog", { name: "Keyboard Shortcuts" })).toBeVisible();
  await page.keyboard.press("Escape");
  expect(await dispatchKey(page, { key: "o", code: "KeyO", ctrlKey: true })).toBe(true);
});
