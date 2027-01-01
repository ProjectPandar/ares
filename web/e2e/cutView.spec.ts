import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project } from "./groupTransformPointer";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = fileURLToPath(new URL("../../tests/parity/stl-loaded-filament-ids-tower/cube20.stl", import.meta.url));
const panel = (page: Page) => page.locator(".cut-panel");
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function openCut(page: Page) {
  await openApp(page);
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(fixture)));
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect(page.locator("[data-cut-plane]").first()).toBeVisible();
}

async function pixel(page: Page, world: readonly [number, number, number]) {
  const at = await project(page, world);
  const canvas = viewport(page).locator("canvas");
  return canvas.evaluate((node, point) => {
    const rect = (node as HTMLCanvasElement).getBoundingClientRect();
    const data = (node as HTMLCanvasElement).getContext("webgl2") ? null : null;
    void (node as HTMLCanvasElement).getContext("2d");
    void data;
    const copy = document.createElement("canvas");
    copy.width = (node as HTMLCanvasElement).width;
    copy.height = (node as HTMLCanvasElement).height;
    copy.getContext("2d")!.drawImage(node as HTMLCanvasElement, 0, 0);
    const x = Math.round((point[0] / rect.width) * copy.width);
    const y = Math.round((point[1] / rect.height) * copy.height);
    const rgba = copy.getContext("2d")!.getImageData(x, y, 1, 1).data;
    void rect;
    return [rgba[0], rgba[1], rgba[2]] as [number, number, number];
  }, at);
}

const cyan = ([r, g, b]: readonly number[]) => g > r + 25 && b > r + 25;
const magenta = ([r, g, b]: readonly number[]) => r > g + 25 && b > g + 25;

test("Cut view splits the object into cyan above and magenta below, flips, and restores the filament colour", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openCut(page);
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const above: [number, number, number] = [x - 3.5, y - 4, z + 3];
  const below: [number, number, number] = [x - 3.5, y - 4, z - 3];
  await expect.poll(async () => cyan(await pixel(page, above))).toBe(true);
  await expect.poll(async () => magenta(await pixel(page, below))).toBe(true);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  const grabbers = JSON.parse(
    (await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!,
  ) as {
    center: [number, number];
  };
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + grabbers.center[0], box.y + grabbers.center[1]);
  await expect
    .poll(async () => {
      const raw = await page.locator("[data-cut-connectors]").first().getAttribute("data-cut-connectors");
      return raw ? (JSON.parse(raw) as { connectors: unknown[] }).connectors.length : 0;
    })
    .toBe(1);
  await panel(page).getByRole("button", { name: "Flip cut plane", exact: true }).click();
  await panel(page).getByRole("button", { name: "Confirm connectors", exact: true }).click();
  await expect.poll(async () => magenta(await pixel(page, above))).toBe(true);
  await expect.poll(async () => cyan(await pixel(page, below))).toBe(true);
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await expect.poll(async () => cyan(await pixel(page, above))).toBe(false);
  await expect.poll(async () => magenta(await pixel(page, below))).toBe(false);
});

test("Connector editing hides the half towards the camera and shows the background", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page);
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const above: [number, number, number] = [x, y, z + 4];
  const background = await pixel(page, [x + 30, y + 30, z + 4]);
  await expect.poll(async () => cyan(await pixel(page, above))).toBe(true);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect
    .poll(async () => {
      const color = await pixel(page, above);
      return (
        Math.abs(color[0] - background[0]) + Math.abs(color[1] - background[1]) + Math.abs(color[2] - background[2])
      );
    })
    .toBeLessThan(80);
});

const white = ([r, g, b]: readonly number[]) =>
  r > 225 && g > 225 && b > 225 && Math.max(r, g, b) - Math.min(r, g, b) < 18;
const grey = ([r, g, b]: readonly number[]) => Math.abs(r - g) < 12 && Math.abs(g - b) < 12 && r >= 15 && r <= 200;

test("Cut view draws the white ring and only fills the section while editing connectors", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page);
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const ring: [number, number, number] = [x - 10.2, y, z];
  const inside: [number, number, number] = [x - 8, y - 8, z];
  await expect.poll(async () => white(await pixel(page, ring)), { message: "ring before editing" }).toBe(true);
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "no grey before editing" }).toBe(false);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "grey while editing" }).toBe(true);
  await expect.poll(async () => white(await pixel(page, ring)), { message: "ring while editing" }).toBe(true);
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  if ((await panel(page).count()) > 0) {
    await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  }
  await expect(panel(page)).toHaveCount(0);
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "grey after close" }).toBe(false);
});
