import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Canvas toolbar" });

async function open(page: Page, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("canvas toolbar buttons are 36 px pictures in the original order with hover pictures", async ({ page }) => {
  await open(page, 1568, 900);
  const names = ["Section view button", "View menu", "Fit camera to scene or selected object."];
  const buttons = names.map((name) => toolbar(page).getByRole("button", { name, exact: true }));
  const boxes = [];
  for (const button of buttons) {
    await expect(button).toBeVisible();
    boxes.push((await button.boundingBox())!);
  }
  const tops = boxes.map((box) => box.y);
  expect(tops).toEqual([...tops].sort((a, b) => a - b));
  for (const button of buttons) {
    expect((await button.boundingBox())!.width).toBe(36);
    expect((await button.boundingBox())!.height).toBe(36);
    const image = button.locator("img:visible").first();
    const imageBox = (await image.boundingBox())!;
    expect(imageBox.width).toBe(36);
    expect(imageBox.height).toBe(36);
    expect(
      await button.evaluate((el) => {
        const style = getComputedStyle(el);
        return [style.borderTopWidth, style.backgroundColor];
      }),
    ).toEqual(["0px", "rgba(0, 0, 0, 0)"]);
    await button.hover();
    expect(await button.locator("img:visible").first().getAttribute("src")).toContain("_hover");
    await page.mouse.move(0, 0);
    expect(await button.locator("img:visible").first().getAttribute("src")).not.toContain("_hover");
  }
});

test("view menu fits the window and is anchored to the menu button at three widths", async ({ page }) => {
  for (const [width, height] of [
    [1568, 900],
    [1024, 700],
    [320, 640],
  ] as const) {
    await open(page, width, height);
    await toolbar(page).getByRole("button", { name: "View menu", exact: true }).click();
    const menu = page.getByRole("menu", { name: "View menu" });
    await expect(menu).toBeVisible();
    const menuBox = (await menu.boundingBox())!;
    const buttonBox = (await toolbar(page).getByRole("button", { name: "View menu", exact: true }).boundingBox())!;
    expect(menuBox.x).toBeGreaterThanOrEqual(0);
    expect(menuBox.y).toBeGreaterThanOrEqual(0);
    expect(menuBox.x + menuBox.width).toBeLessThanOrEqual(width);
    expect(menuBox.y + menuBox.height).toBeLessThanOrEqual(height);
    expect(Math.abs(menuBox.x - buttonBox.x)).toBeLessThanOrEqual(1);
    expect(Math.abs(menuBox.y + menuBox.height - (buttonBox.y + buttonBox.height))).toBeLessThanOrEqual(1);
    const rows = menu.getByRole("menuitemcheckbox");
    await expect(rows).toHaveCount(11);
    for (const row of await rows.all()) {
      await row.scrollIntoViewIfNeeded();
      if (await row.isEnabled()) await row.click({ trial: true });
      else await expect(row).toBeVisible();
    }
  }
});
