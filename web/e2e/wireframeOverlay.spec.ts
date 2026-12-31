import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { brightenColor } from "../app/src/viewport/gouraud";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const wireframe = async (page: Page) => {
  const raw = await shownTab(page).getByTestId("viewport").getAttribute("data-wireframe");
  return raw ? (JSON.parse(raw) as { show: boolean; meshes: number; colorPainting: boolean }) : null;
};

test("Ctrl+Shift+Enter toggles the volume wireframe in Prepare only and resets on reload", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cut-prism.3mf", new Uint8Array(readFileSync(fixture)));
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? 0).toBeGreaterThan(0);
  expect((await wireframe(page))?.show).toBe(true);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  expect((await wireframe(page))?.show).toBe(false);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? 0).toBeGreaterThan(0);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  expect((await wireframe(page))?.show).toBe(false);
});

test("Dragging an object moves its wireframe lines with it", async ({ page }) => {
  test.setTimeout(180_000);
  const cube = fileURLToPath(new URL("../../tests/parity/plater-shading/one-cube.3mf", import.meta.url));
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", new Uint8Array(readFileSync(cube)));
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.keyboard.press("Control+Shift+Enter");
  const viewport = shownTab(page).getByTestId("viewport");
  await expect
    .poll(async () => {
      const raw = await viewport.getAttribute("data-wireframe");
      return raw ? (JSON.parse(raw) as { meshes: number }).meshes : 0;
    })
    .toBeGreaterThan(0);
  const canvas = viewport.locator("canvas");
  const wireColor = brightenColor([242 / 255, 117 / 255, 78 / 255, 1])
    .slice(0, 3)
    .map((value) => Math.round(value * 255));
  const centroid = async () =>
    canvas.evaluate((node, want) => {
      const source = node as HTMLCanvasElement;
      const copy = document.createElement("canvas");
      copy.width = source.width;
      copy.height = source.height;
      const context = copy.getContext("2d")!;
      context.drawImage(source, 0, 0);
      const data = context.getImageData(0, 0, source.width, source.height).data;
      let x = 0;
      let y = 0;
      let count = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (data[i] === want[0] && data[i + 1] === want[1] && data[i + 2] === want[2]) {
          x += (i / 4) % source.width;
          y += Math.floor(i / 4 / source.width);
          count += 1;
        }
      }
      return count ? [x / count, y / count] : null;
    }, wireColor);
  await expect.poll(async () => (await centroid()) !== null).toBe(true);
  const before = (await centroid())!;
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true }).click();
  await expect
    .poll(async () => {
      const raw = await viewport.getAttribute("data-gizmo");
      return raw ? (JSON.parse(raw) as { center?: number[] }).center?.length : 0;
    })
    .toBe(2);
  const center = (JSON.parse((await viewport.getAttribute("data-gizmo"))!) as { center: [number, number] }).center;
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + center[0], box.y + center[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + center[0] - 110, box.y + center[1], { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => (await wireframe(page))?.meshes ?? 0).toBeGreaterThan(0);
  await expect
    .poll(async () => {
      const after = await centroid();
      return after ? Math.hypot(after[0] - before[0], after[1] - before[1]) : 0;
    })
    .toBeGreaterThan(5);
});
