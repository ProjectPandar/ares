import { expect, type Page } from "@playwright/test";
import { viewport } from "./measureFixture";

export type Point = [number, number];

/** The drawn canvas's RGB at `point`. */
export async function pixel(page: Page, point: Point) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  return viewport(page).evaluate(async (container, [x, y]) => {
    const image = new Image();
    image.src = container.querySelector("canvas")!.toDataURL("image/png");
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const scale = image.width / container.clientWidth;
    return [...context.getImageData(Math.round(x * scale), Math.round(y * scale), 1, 1).data.slice(0, 3)].join(",");
  }, point);
}
