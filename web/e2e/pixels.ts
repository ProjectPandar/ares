import { expect, type Page } from "@playwright/test";
import { viewport } from "./measureFixture";

export type Point = [number, number];

/** The drawn canvas's RGB at `point`. */
export async function pixel(page: Page, point: Point) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  return viewport(page).evaluate(async (container, [x, y]) => {
    const source = container.querySelector("canvas")!;
    const scale = source.width / container.clientWidth;
    const bitmap = await createImageBitmap(source, Math.round(x * scale), Math.round(y * scale), 1, 1);
    const canvas = new OffscreenCanvas(1, 1);
    const context = canvas.getContext("2d")!;
    context.drawImage(bitmap, 0, 0);
    return [...context.getImageData(0, 0, 1, 1).data.slice(0, 3)].join(",");
  }, point);
}
