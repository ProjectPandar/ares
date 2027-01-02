import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { project, setView } from "./groupTransformPointer";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const cube = fileURLToPath(new URL("../../tests/parity/stl-loaded-filament-ids-tower/cube20.stl", import.meta.url));
const prism = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
function blackPrism() {
  const entries = unzipSync(readFileSync(prism));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"]!)) as Record<string, unknown>;
  config.filament_colour = ["#000000"];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  return zipSync(entries) as Uint8Array<ArrayBuffer>;
}
const panel = (page: Page) => page.locator(".cut-panel");
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function setSecondCopy(page: Page) {
  await openApp(page);
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cube)));
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cube)));
  const x = page.getByLabel("Position X", { exact: true });
  await x.fill("165");
  await x.press("Enter");
  await setView(page, "Front");
}
async function pixel(page: Page, world: readonly [number, number, number]) {
  const point = await project(page, world);
  const canvas = viewport(page).locator("canvas");
  return canvas.evaluate((node, target) => {
    const rect = (node as HTMLCanvasElement).getBoundingClientRect();
    const copy = document.createElement("canvas");
    copy.width = (node as HTMLCanvasElement).width;
    copy.height = (node as HTMLCanvasElement).height;
    copy.getContext("2d")!.drawImage(node as HTMLCanvasElement, 0, 0);
    const x = Math.round((target[0] / rect.width) * copy.width);
    const y = Math.round((target[1] / rect.height) * copy.height);
    return Array.from(copy.getContext("2d")!.getImageData(x, y, 1, 1).data).slice(0, 3);
  }, point);
}
const same = (a: number[], b: number[]) => a.every((value, index) => Math.abs(value - b[index]) <= 6);

test("Cut shows only the edited instance, warns, and brings everything back on close", async ({ page }) => {
  test.setTimeout(180_000);
  await setSecondCopy(page);
  const other: [number, number, number] = [125, 125, 10];
  const shown = await pixel(page, other);
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect(page.getByText("Only the object being edited is visible.")).toBeVisible();
  await expect.poll(async () => same(await pixel(page, other), shown)).toBe(false);
  const before = await page
    .getByTestId("object-list")
    .locator(".object-row.object-nested[aria-selected='true']")
    .textContent();
  const box = (await viewport(page).locator("canvas").boundingBox())!;

  const point = await project(page, other);
  await page.mouse.click(box.x + point[0], box.y + point[1]);
  await expect(panel(page)).toBeVisible();
  expect(
    await page.getByTestId("object-list").locator(".object-row.object-nested[aria-selected='true']").textContent(),
  ).toBe(before);

  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByText("Only the object being edited is visible.")).toHaveCount(0);
  await expect.poll(async () => same(await pixel(page, other), shown)).toBe(true);
});

test("A single object has no edited-object warning", async ({ page }) => {
  await openApp(page);
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cube)));
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect(page.getByText("Only the object being edited is visible.")).toHaveCount(0);
});

test("Support painting draws the edited object in the neutral grey of the original", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cube)));
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  await setView(page, "Front");
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect(page.getByRole("region", { name: "Support Painting", exact: true })).toBeVisible();
  await expect
    .poll(async () => {
      const colour = await pixel(page, [125, 125, 10]);
      return Math.max(...colour) - Math.min(...colour) < 8 && Math.max(...colour) > 120;
    })
    .toBe(true);
});

test("Brim ears draws its own near-black colour without the rendering lift or brightening", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "cut-prism.3mf", blackPrism());
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  await setView(page, "Front");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Brim Ears", exact: true }).click();
  await expect(page.getByRole("region", { name: "Brim Ears", exact: true })).toBeVisible();
  await expect.poll(async () => Math.max(...(await pixel(page, [135.5, 136, 5])))).toBeLessThan(70);
});

test("A sunk object loses its below-bed geometry while a tool is open and keeps the bed contour", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cube)));
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  const z = page.getByLabel("Position Z", { exact: true });
  await z.fill("8");
  await z.press("Enter");
  await setView(page, "Front");
  const below: [number, number, number] = [125, 115, -1];
  const background: [number, number, number] = [125, 115, -15];
  const bg = await pixel(page, background);
  expect(same(await pixel(page, below), bg)).toBe(false);
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect(page.getByRole("region", { name: "Support Painting", exact: true })).toBeVisible();
  await expect.poll(async () => same(await pixel(page, below), bg)).toBe(true);
  const above = await pixel(page, [125, 115, 9]);
  expect(Math.max(...above) - Math.min(...above) < 8 && Math.max(...above) > 120).toBe(true);
  await setView(page, "Top");
  const hasCanvasColour = (mode: "orange" | "white") =>
    viewport(page)
      .locator("canvas")
      .evaluate((node, kind) => {
        const copy = document.createElement("canvas");
        copy.width = (node as HTMLCanvasElement).width;
        copy.height = (node as HTMLCanvasElement).height;
        copy.getContext("2d")!.drawImage(node as HTMLCanvasElement, 0, 0);
        const data = copy.getContext("2d")!.getImageData(0, 0, copy.width, copy.height).data;
        for (let i = 0; i < data.length; i += 4) {
          const [r, g, b] = [data[i], data[i + 1], data[i + 2]];
          if (
            kind === "orange" ? r > 120 && b < 0.25 * r && g > 0.25 * r && g < 0.75 * r : r > 235 && g > 235 && b > 235
          ) {
            return true;
          }
        }
        return false;
      }, mode);
  await expect.poll(async () => hasCanvasColour("orange")).toBe(true);
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => hasCanvasColour("orange")).toBe(false);
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect.poll(async () => hasCanvasColour("white")).toBe(true);
});
