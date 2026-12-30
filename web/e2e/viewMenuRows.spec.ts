import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { canvas } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (name: string) => readFileSync(`${root}tests/parity/plater-shading/${name}`);

async function viewMenu(page: Page) {
  await page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
  return page.getByRole("menu", { name: "View menu" });
}

async function countColor(page: Page, rgb: [number, number, number]) {
  return canvas(page).evaluate((node, want) => {
    const source = node as HTMLCanvasElement;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const data = context.getImageData(0, 0, source.width, source.height).data;
    let count = 0;
    for (let i = 0; i < data.length; i += 4)
      if (data[i] === want[0] && data[i + 1] === want[1] && data[i + 2] === want[2]) count++;
    return count;
  }, rgb);
}

test("View menu Outline toggles the 252 outline pixels", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).waitFor({ state: "visible" });
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(() => countColor(page, [252, 252, 252])).toBeLessThan(20);
  const menu = await viewMenu(page);
  const outline = menu.getByRole("menuitemcheckbox", { name: "Outline", exact: true });
  await outline.click();
  await expect(outline).toHaveAttribute("aria-checked", "true");
  await expect.poll(() => countColor(page, [252, 252, 252])).toBeGreaterThan(80);
  await outline.click();
  await expect.poll(() => countColor(page, [252, 252, 252])).toBeLessThan(20);
});
