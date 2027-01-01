import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { fileURLToPath } from "node:url";
import { hold } from "./touch";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Anycubic models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function rowCenter(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first();
  const box = (await row.boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

test("long press on an object row opens the object menu", async ({ page }) => {
  await openProject(page);
  await hold(page, await rowCenter(page), 900);
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(menu).toBeVisible();
  await page.screenshot({ path: "target/web-e2e/long-press/object-row.png" });
  await menu.getByRole("menuitem", { name: "Clone", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Clone", exact: true })).toBeVisible();
});

test("long press on the cube and on the bed opens their menus", async ({ page }) => {
  await openProject(page);
  const sidebar = page.getByTestId("sidebar");
  if ((await sidebar.getAttribute("data-open")) === "true")
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await expect(sidebar).toHaveAttribute("data-open", "false");
  const canvas = page.getByTestId("viewport").first().locator("canvas");
  const box = (await canvas.boundingBox())!;
  await hold(page, { x: box.x + box.width / 2, y: box.y + box.height / 2 }, 900);
  const objectMenu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(objectMenu).toBeVisible();
  await page.screenshot({ path: "target/web-e2e/long-press/cube.png" });
  await page.keyboard.press("Escape");
  await expect(objectMenu).toHaveCount(0);
  await hold(page, { x: box.x + box.width * 0.15, y: box.y + box.height * 0.8 }, 900);
  await expect(page.getByRole("menu").first()).toBeVisible();
  await page.screenshot({ path: "target/web-e2e/long-press/bed.png" });
});
