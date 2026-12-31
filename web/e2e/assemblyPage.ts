import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { openProject } from "./mixedFilamentProject";
import { shownTab } from "./shownTab";

export const PAIR = fileURLToPath(new URL("../../tests/parity/assembly-view/multi-selection.3mf", import.meta.url));
export const ASSEMBLED = fileURLToPath(
  new URL("../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf", import.meta.url),
);

export const host = (page: Page) => shownTab(page).getByTestId("viewport");
const frame = (page: Page) => shownTab(page).locator(".viewport").first();
export const tree = (page: Page) => page.getByTestId("object-list");
export const selection = async (page: Page) =>
  JSON.parse((await frame(page).getAttribute("data-selection")) ?? "[]") as { object: number; volume?: number }[];
export const picks = async (page: Page) =>
  JSON.parse((await host(page).getAttribute("data-pick-points")) ?? "[]") as {
    object: number;
    volume: number;
    x: number;
    y: number;
    selected: boolean;
  }[];
export async function enterAssembly(page: Page, project = PAIR) {
  await openProject(page, project);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect(host(page)).not.toHaveAttribute("data-drawing");
  await expect.poll(async () => (await picks(page)).length, { timeout: 20_000 }).toBeGreaterThan(0);
}
export async function clickPart(page: Page, volume: number, modifiers?: ("Alt" | "Control" | "Shift")[]) {
  const box = (await host(page).locator("canvas").boundingBox())!;
  const point = (await picks(page)).find((item) => item.volume === volume);
  if (!point) throw new Error("part " + volume + " not drawn");
  for (const key of modifiers ?? []) await page.keyboard.down(key);
  await page.mouse.click(box.x + point.x, box.y + point.y);
  for (const key of modifiers ?? []) await page.keyboard.up(key);
}
