import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { enterAssembly, host, picks, tree } from "./assemblyPage";
import { pixel } from "./pixels";
import { shownTab } from "./shownTab";
import { expectNoOverlap } from "./touch";

const GAP = fileURLToPath(new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url));
const strip = (page: Page) => page.getByRole("toolbar", { name: "Filaments" });
async function probe(page: Page) {
  return JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!).probe as {
    objects: {
      id: number;
      filament: number | null;
      volumes: { effectiveFilament: number; filament?: number | null; type: string }[];
    }[];
  };
}

test("assembly filament strip assigns slots to objects, parts and keys and undo", async ({ page }) => {
  test.setTimeout(180_000);
  await enterAssembly(page, GAP);
  const buttons = strip(page).getByRole("button");
  await expect(buttons).toHaveCount(3);
  const empty = await probe(page);
  await buttons.nth(1).click();
  expect(await probe(page)).toEqual(empty);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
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
  const part = before.find((item) => item.object === 10) ?? before[0]!;
  const beforeColour = await pixel(page, [part.x, part.y]);
  await tree(page).locator('[data-object-id="10"]').click();
  await buttons.nth(1).click();
  await expect.poll(() => pixel(page, [part.x, part.y])).not.toBe(beforeColour);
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
  await page.keyboard.press("Escape");
  const beforeEmpty = await probe(page);
  await buttons.nth(1).click();
  expect(await probe(page)).toEqual(beforeEmpty);
  await expect(page.locator(".notifications")).toBeHidden();
  await expect(shownTab(page).getByRole("button", { name: "Return", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(strip(page)).toHaveCount(0);
  await expect(page.getByText("A prime tower requires that all objects have the same layer height")).toBeVisible();
});

test("Prepare digit keys assign slots and the strip follows added slots and overflow", async ({ page }) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(GAP);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await tree(page).locator('[data-object-id="10"]').click();
  await page.keyboard.press("2");
  await expect.poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.filament).toBe(2);
  await page.keyboard.press("1");
  await expect.poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.filament).toBe(1);
  await page.keyboard.press("2");
  await page.keyboard.press("1");
  await page.keyboard.press("0");
  await page.waitForTimeout(700);
  await expect.poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.filament).toBe(2);
  await tree(page).locator('[data-object-id="10"]').getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByRole("treeitem").filter({ hasText: "Part 1" }).first().click();
  await page.keyboard.press("0");
  await expect
    .poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.volumes[0]?.filament ?? null)
    .toBe(2);
  await expect
    .poll(async () => (await probe(page)).objects.find(({ id }) => id === 10)?.volumes[0]?.effectiveFilament)
    .toBe(2);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(strip(page).getByRole("button")).toHaveCount(3);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(strip(page).getByRole("button")).toHaveCount(4);
  await page.setViewportSize({ width: 280, height: 640 });
  await expect(page.getByRole("button", { name: "Next filaments" })).toBeVisible();
  const before = await strip(page).evaluate((el) => el.scrollLeft);
  await page.getByRole("button", { name: "Next filaments" }).click();
  expect(await strip(page).evaluate((el) => el.scrollLeft)).toBeGreaterThan(before);
  await page.setViewportSize({ width: 1200, height: 850 });
  await expect(page.getByRole("button", { name: "Next filaments" })).toHaveCount(0);
});

test("assembly controls keep apart at desktop and phone widths", async ({ page }) => {
  test.setTimeout(180_000);
  await enterAssembly(page, GAP);
  for (const size of [
    { width: 1200, height: 850 },
    { width: 390, height: 844 },
  ]) {
    const previous = (await host(page).locator("canvas").boundingBox())!.width;
    await page.setViewportSize(size);
    await expect.poll(async () => (await host(page).locator("canvas").boundingBox())!.width).not.toBe(previous);
    await expectNoOverlap(
      page,
      ["menu/toolbar"],
      [
        { id: "return", selector: ".viewport .assemble-return" },
        { id: "menu", selector: size.width <= 640 ? ".panel-toggle" : ".viewport .canvas-toolbar-menu" },
        { id: "strip", selector: ".viewport .assembly-filaments" },
        { id: "bar", selector: ".viewport .assembly-control" },
        { id: "cube", selector: ".viewport .view-cube-nav" },
        { id: "toolbar", selector: ".viewport .canvas-toolbar" },
      ],
    );
    const back = page.getByRole("button", { name: "Return", exact: true });
    const box = (await back.boundingBox())!;
    const hit = await page.evaluate(
      ([x, y]) => {
        const element = document.elementFromPoint(x, y);
        return element?.closest("button")?.textContent?.trim() ?? null;
      },
      [box.x + box.width / 2, box.y + box.height / 2],
    );
    expect(hit, `Return is on top at ${size.width}`).toBe("Return");
  }
});
