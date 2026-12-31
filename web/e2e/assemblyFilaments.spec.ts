import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { enterAssembly, host, picks, tree } from "./assemblyPage";
import { pixel } from "./pixels";
import { shownTab } from "./shownTab";

const GAP = fileURLToPath(new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url));
const strip = (page: Page) => page.getByRole("toolbar", { name: "Filaments" });
async function probe(page: Page) {
  return JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!).probe as {
    objects: { id: number; filament: number | null; volumes: { effectiveFilament: number; type: string }[] }[];
  };
}

test("assembly filament strip assigns slots to objects, parts and keys and undo", async ({ page }) => {
  test.setTimeout(180_000);
  await enterAssembly(page, GAP);
  const buttons = strip(page).getByRole("button");
  await expect(buttons).toHaveCount(3);
  for (let index = 0; index < 3; index += 1) {
    const box = (await buttons.nth(index).boundingBox())!;
    expect([box.width, box.height]).toEqual([64, 48]);
    await expect(buttons.nth(index)).toContainText(String(index + 1));
    const swatch = (await page.getByTestId(`filament-swatch-${index + 1}`).evaluate((el) => {
      const style = getComputedStyle(el);
      return [style.backgroundColor, style.backgroundImage];
    })) as string[];
    const button = await buttons.nth(index).evaluate((el) => {
      const style = getComputedStyle(el);
      return [style.backgroundColor, style.backgroundImage];
    });
    expect(button).toEqual(swatch);
  }
  const before = await picks(page);
  await tree(page).locator('[data-object-id="10"]').click();
  await buttons.nth(1).click();
  await expect.poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.filament).toBe(2);
  await page.getByRole("combobox", { name: "Selection Mode", exact: true }).selectOption("part");
  const row = tree(page).locator('[data-object-id="10"]');
  await row.getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByRole("treeitem").filter({ hasText: "Part 1" }).first().click();
  await page.keyboard.press("3");
  await expect
    .poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.volumes[0]?.effectiveFilament)
    .toBe(3);
  await page.keyboard.press("Control+z");
  await expect
    .poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.volumes[0]?.effectiveFilament)
    .toBe(2);
  const canvas = (await host(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + 8, canvas.y + canvas.height - 8);
  const empty = await probe(page);
  await buttons.nth(1).click();
  expect(await probe(page)).toEqual(empty);
  await expect(shownTab(page).getByRole("button", { name: "Return", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(strip(page)).toHaveCount(0);
  expect(before.length).toBeGreaterThan(0);
  const mid = before.find((item) => item.object === 10) ?? before[0]!;
  expect(await pixel(page, [mid.x, mid.y])).toContain(",");
});
