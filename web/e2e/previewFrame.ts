import { expect, type Page } from "@playwright/test";
import { project } from "./groupTransformPointer";
import { canvas, viewport } from "./groupTransformSupport";

export type Rgb = [number, number, number];

export async function observeDrawings(page: Page) {
  await page.evaluate(() => {
    const state = { drawn: 0 };
    (window as unknown as { previewDrawState: typeof state }).previewDrawState = state;
    const count = (view: HTMLElement) => {
      if (!view.hasAttribute("data-drawing") && view.closest(".tab-pane:not([hidden])")) state.drawn += 1;
    };
    for (const view of document.querySelectorAll<HTMLElement>("[data-testid=viewport]")) {
      new MutationObserver(() => count(view)).observe(view, {
        attributes: true,
        attributeFilter: ["data-drawing"],
      });
    }
  });
}

const drawnFrames = (page: Page) =>
  page.evaluate(() => (window as unknown as { previewDrawState: { drawn: number } }).previewDrawState.drawn);

export const settle = async (page: Page) =>
  expect.poll(async () => (await viewport(page).getAttribute("data-drawing")) === null).toBe(true);

export async function waitForFrame(page: Page, action: () => Promise<void>) {
  await page.evaluate(() => {
    (window as unknown as { previewDrawState: { drawn: number } }).previewDrawState.drawn = 0;
  });
  await action();
  await expect.poll(() => drawnFrames(page)).toBeGreaterThan(0);
  await settle(page);
}

export async function pixelAtWorld(page: Page, world: readonly [number, number, number]): Promise<Rgb> {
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
    return [data[0], data[1], data[2]] as Rgb;
  }, at);
}

/** The most common bright red-dominant toolpath colour within `radius` CSS pixels of a world point. */
export async function toolpathColourNear(
  page: Page,
  world: readonly [number, number, number],
  radius = 24,
): Promise<Rgb> {
  const at = await project(page, world);
  return canvas(page).evaluate(
    (node, input) => {
      const source = node as HTMLCanvasElement;
      const gl = source.getContext("webgl2");
      gl?.finish();
      if (gl) gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
      const rect = source.getBoundingClientRect();
      const copy = document.createElement("canvas");
      copy.width = source.width;
      copy.height = source.height;
      const context = copy.getContext("2d")!;
      context.drawImage(source, 0, 0);
      const cx = Math.round((input.point[0] / rect.width) * source.width);
      const cy = Math.round((input.point[1] / rect.height) * source.height);
      const r = Math.max(1, Math.round((input.radius / rect.width) * source.width));
      const x = Math.max(0, cx - r);
      const y = Math.max(0, cy - r);
      const data = context.getImageData(x, y, 2 * r + 1, 2 * r + 1).data;
      const counts = new Map<string, { rgb: Rgb; count: number }>();
      for (let index = 0; index < data.length; index += 4) {
        const red = data[index];
        const green = data[index + 1];
        const blue = data[index + 2];
        if (!(red > 150 && red > green + 40 && Math.abs(green - blue) <= 4)) continue;
        const key = `${red},${green},${blue}`;
        const entry = counts.get(key);
        if (entry) entry.count += 1;
        else counts.set(key, { rgb: [red, green, blue], count: 1 });
      }
      let best: Rgb = [0, 0, 0];
      let score = 0;
      for (const entry of counts.values()) {
        if (entry.count > score) {
          score = entry.count;
          best = entry.rgb;
        }
      }
      return best;
    },
    { point: at, radius },
  );
}
