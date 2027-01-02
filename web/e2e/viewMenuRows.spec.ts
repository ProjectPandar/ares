import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { canvas } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { project, setView } from "./groupTransformPointer";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (name: string) => readFileSync(`${root}tests/parity/plater-shading/${name}`);

async function viewMenu(page: Page) {
  await page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
  return page.getByRole("menu", { name: "View menu" });
}

async function countColor(page: Page, rgb: [number, number, number], center?: readonly [number, number, number]) {
  const at = center ? await project(page, center) : null;
  return canvas(page).evaluate(
    (node, { want, point }) => {
      const source = node as HTMLCanvasElement;
      const rect = source.getBoundingClientRect();
      const copy = document.createElement("canvas");
      copy.width = source.width;
      copy.height = source.height;
      const context = copy.getContext("2d")!;
      context.drawImage(source, 0, 0);
      const data = context.getImageData(0, 0, source.width, source.height).data;
      const scaleX = source.width / rect.width;
      const scaleY = source.height / rect.height;
      const radius = 35;
      const left = point ? Math.max(0, Math.floor((point[0] - radius) * scaleX)) : 0;
      const right = point ? Math.min(source.width, Math.ceil((point[0] + radius) * scaleX)) : source.width;
      const top = point ? Math.max(0, Math.floor((point[1] - radius) * scaleY)) : 0;
      const bottom = point ? Math.min(source.height, Math.ceil((point[1] + radius) * scaleY)) : source.height;
      let count = 0;
      for (let y = top; y < bottom; y++)
        for (let x = left; x < right; x++) {
          const i = (y * source.width + x) * 4;
          if (data[i] === want[0] && data[i + 1] === want[1] && data[i + 2] === want[2]) count++;
        }
      return count;
    },
    { want: rgb, point: at },
  );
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

async function pixel(page: Page, world: readonly [number, number, number]) {
  const at = await project(page, world);
  return canvas(page).evaluate((node, point) => {
    const source = node as HTMLCanvasElement;
    const rect = source.getBoundingClientRect();
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const x = Math.round((point[0] / rect.width) * source.width);
    const y = Math.round((point[1] / rect.height) * source.height);
    const data = context.getImageData(x, y, 1, 1).data;
    return [data[0], data[1], data[2]] as [number, number, number];
  }, at);
}

test("View menu Overhangs toggles the slope highlight on model parts", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "overhang-cube.3mf", fixture("overhang-cube.3mf"));
  await setView(page, "Bottom");
  const face = [107, 107, -0.3] as const;
  await expect.poll(() => pixel(page, face)).toEqual([192, 93, 62]);
  const menu = await viewMenu(page);
  const overhangs = menu.getByRole("menuitemcheckbox", { name: "Overhangs", exact: true });
  await expect(overhangs).toBeVisible({ timeout: 5000 });
  await overhangs.click();
  await expect(overhangs).toHaveAttribute("aria-checked", "true");
  await expect.poll(async () => pixel(page, face)).toEqual([175, 46, 31]);
  await overhangs.click();
  await expect.poll(async () => pixel(page, face)).toEqual([192, 93, 62]);
});

test("View menu Wireframe draws the mesh edges only in Prepare", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  const cube = [110, 110, 5] as const;
  await expect.poll(() => countColor(page, [242, 117, 78], cube)).toBe(0);
  const menu = await viewMenu(page);
  const wireframe = menu.getByRole("menuitemcheckbox", { name: "Wireframe", exact: true });
  await expect(wireframe).toBeVisible({ timeout: 5000 });
  await wireframe.click();
  await expect(wireframe).toHaveAttribute("aria-checked", "true");
  await expect.poll(() => countColor(page, [242, 117, 78], cube)).toBeGreaterThan(5);
  await wireframe.click();
  await expect.poll(() => countColor(page, [242, 117, 78], cube)).toBe(0);
});

test("View menu X-Ray replaces the shaded face with see-through coverage", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  const face = [110, 110, 9.9] as const;
  await expect.poll(() => pixel(page, face)).toEqual([199, 96, 64]);
  const menu = await viewMenu(page);
  const xray = menu.getByRole("menuitemcheckbox", { name: "X-Ray", exact: true });
  await expect(xray).toBeVisible({ timeout: 5000 });
  await xray.click();
  await expect(xray).toHaveAttribute("aria-checked", "true");
  await expect.poll(async () => pixel(page, face)).not.toEqual([199, 96, 64]);
  const shaded = await pixel(page, face);
  expect(shaded[0]).toBeLessThan(190);
  expect(shaded[0]).toBeGreaterThan(55);
  await xray.click();
  await expect.poll(() => pixel(page, face)).toEqual([199, 96, 64]);
});

test("View menu Labels shows the object name label in Prepare", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  await expect(page.locator(".object-label")).toHaveCount(0);
  const menu = await viewMenu(page);
  const labels = menu.getByRole("menuitemcheckbox", { name: "Labels", exact: true });
  await expect(labels).toBeVisible({ timeout: 5000 });
  await labels.click();
  await expect(labels).toHaveAttribute("aria-checked", "true");
  const label = page.locator(".object-label");
  await expect(label).toHaveCount(1);
  await expect(label).toBeVisible();
  await expect(label).toHaveText("Mirror");
  await labels.click();
  await expect(page.locator(".object-label")).toHaveCount(0);
});
