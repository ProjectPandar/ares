import { expect, type Page } from "@playwright/test";
import { shownTab } from "./shownTab";

export const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
export const settled = (page: Page) => expect(viewport(page)).not.toHaveAttribute("data-drawing");

export async function countColor(page: Page, target: number[], tolerance = 12) {
  await settled(page);
  return viewport(page)
    .locator("canvas")
    .evaluate(
      (canvas: HTMLCanvasElement, [color, tol]: [number[], number]) => {
        const context = document.createElement("canvas").getContext("2d")!;
        context.canvas.width = canvas.width;
        context.canvas.height = canvas.height;
        context.drawImage(canvas, 0, 0);
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        let count = 0;
        for (let index = 0; index < data.length; index += 4) {
          if (
            Math.abs(data[index] - color[0]) <= tol &&
            Math.abs(data[index + 1] - color[1]) <= tol &&
            Math.abs(data[index + 2] - color[2]) <= tol
          )
            count += 1;
        }
        return count;
      },
      [target, tolerance] as [number[], number],
    );
}
