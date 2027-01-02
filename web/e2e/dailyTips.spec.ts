import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const pictures = fileURLToPath(new URL("../../target/web-e2e/daily-tips/", import.meta.url));
const number = (page: Page) => page.getByTestId("daily-tip-page");
async function openTips(page: Page) {
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Show Tip of the Day", exact: true }).click();
  const tips = page.getByRole("dialog", { name: "Daily Tips", exact: true });
  await expect(tips).toBeVisible();
  return tips;
}
async function start(page: Page) {
  mkdirSync(pictures, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}
test("the tip of the day wraps, links the wiki and keeps its place", async ({ page }) => {
  await start(page);
  const tips = await openTips(page);
  await expect(number(page)).toHaveText(/^\d+\/37$/);
  const next = tips.getByRole("button", { name: "Next tip", exact: true });
  const first = Number((await number(page).textContent())!.split("/")[0]);
  for (let index = first; index < 37; index += 1) await next.click();
  await expect(number(page)).toHaveText("37/37");
  await expect(tips.getByText("Avoid warping", { exact: true })).toBeVisible();
  await expect(tips.getByRole("link", { name: "Wiki" })).toHaveCount(0);
  await next.click();
  await expect(number(page)).toHaveText("1/37");
  await expect(tips.getByText("Precise wall", { exact: true })).toBeVisible();
  await expect(tips).toContainText("precise wall can improve precision");
  await expect(tips.getByRole("link", { name: "Wiki", exact: true })).toHaveAttribute(
    "href",
    "https://www.orcaslicer.com/wiki/quality_settings_precision#precise-wall",
  );
  await page.screenshot({ path: `${pictures}window.png` });
  await tips.getByRole("button", { name: "Previous tip", exact: true }).click();
  await expect(number(page)).toHaveText("37/37");
  await tips.getByRole("button", { name: "Close", exact: true }).click();
  await expect(tips).toHaveCount(0);
  await openTips(page);
  await expect(number(page)).toHaveText("37/37");
  await page.keyboard.press("Escape");
  await expect(tips).toHaveCount(0);
});
test("the tips window is dragged at its title bar", async ({ page }) => {
  await start(page);
  const tips = await openTips(page);
  const before = (await tips.boundingBox())!;
  await page.mouse.move(before.x + 120, before.y + 20);
  await page.mouse.down();
  await page.mouse.move(before.x + 240, before.y + 80, { steps: 4 });
  await page.mouse.up();
  const after = (await tips.boundingBox())!;
  expect([Math.round(after.x - before.x), Math.round(after.y - before.y)]).toEqual([120, 60]);
});
test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });
  test("the tips window fits the screen", async ({ page }) => {
    await start(page);
    const tips = await openTips(page);
    const box = (await tips.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
    expect(box.y + box.height).toBeLessThanOrEqual(844);
    for (const name of ["Previous tip", "Next tip"]) {
      const arrow = (await tips.getByRole("button", { name, exact: true }).boundingBox())!;
      expect(Math.min(arrow.width, arrow.height)).toBeGreaterThanOrEqual(44);
    }
    await page.screenshot({ path: `${pictures}phone.png` });
  });
});
test("a stored shown list draws only the missing tip", async ({ page }) => {
  await page.addInitScript(
    (shown) => {
      const config = JSON.parse(localStorage.getItem("ares.config") ?? "{}");
      config.preferences = { ...(config.preferences ?? {}), shownTips: shown };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    [...Array(37).keys()].filter((index) => index !== 12),
  );
  await start(page);
  await openTips(page);
  await expect(number(page)).toHaveText("13/37");
});
