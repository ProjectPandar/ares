import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";
import { discardProject } from "./projectDrop";
import { shownTab } from "./shownTab";
import { pixel } from "./pixels";
import { readFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";

const MULTI = fileURLToPath(
  new URL("../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf", import.meta.url),
);
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const PAIR = fileURLToPath(new URL("../../tests/parity/assembly-view/multi-selection.3mf", import.meta.url));
const ASSEMBLED = fileURLToPath(
  new URL("../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf", import.meta.url),
);

test("assembled project draws parts at assembleTransform and Return restores plater controls", async ({ page }) => {
  await openProject(page, ASSEMBLED);
  const button = page.getByRole("button", { name: "Assembly View", exact: true });
  await expect(button).toBeEnabled();
  await button.click();
  await expect(page.getByRole("button", { name: "Return", exact: true })).toBeVisible();
  await expect(page.getByTestId("plater-toolbar")).toHaveCount(0);
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  const assembly = JSON.parse((await page.getByTestId("viewport").first().getAttribute("data-assembly")) ?? "[]");
  const xml = strFromU8(unzipSync(readFileSync(ASSEMBLED))["Metadata/model_settings.config"]);
  const expected = [...xml.matchAll(/<assemble_item[^>]*transform="([^"]+)"/g)].map((match) => {
    const values = match[1]
      .split(/\s+/)
      .map(Number)
      .map((value) => Number(value.toFixed(5)));
    return [
      values[0],
      values[1],
      values[2],
      0,
      values[3],
      values[4],
      values[5],
      0,
      values[6],
      values[7],
      values[8],
      0,
      values[9],
      values[10],
      values[11],
      1,
    ];
  });
  expect(assembly.length).toBe(expected.length);
  for (const [index, part] of assembly.entries()) {
    expect(part.matrix.map((value: number) => Number(value.toFixed(5)))).toEqual(expected[index]);
  }
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(page.getByTestId("plater-toolbar")).toBeVisible();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeEnabled();
});

test("Assembly View fits the parts with filament colour and Return restores the Prepare camera", async ({ page }) => {
  test.setTimeout(120_000);
  await openProject(page, MULTI);
  const prepareCamera = await host(page).getAttribute("data-camera");
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect.poll(async () => (await picks(page)).length, { timeout: 20_000 }).toBe(3);
  const box = (await host(page).locator("canvas").boundingBox())!;
  const points = await picks(page);
  for (const point of points) {
    expect(point.x).toBeGreaterThan(0);
    expect(point.x).toBeLessThan(box.width);
    expect(point.y).toBeGreaterThan(0);
    expect(point.y).toBeLessThan(box.height);
  }
  const swatch = page.locator(".filament-swatch").first();
  const colour = await swatch.evaluate((element) => {
    const channels = getComputedStyle(element).backgroundColor.match(/\d+/g)!;
    return channels.slice(0, 3).join(",");
  });
  for (const point of points) {
    await expect
      .poll(async () => {
        const drawn = (await pixel(page, [point.x, point.y])).split(",").map(Number);
        const expected = colour.split(",").map(Number);
        return drawn.every((channel, index) => Math.abs(channel - expected[index]) <= 25);
      })
      .toBe(true);
  }
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "off");
  await expect
    .poll(async () => {
      const now = JSON.parse((await host(page).getAttribute("data-camera"))!) as {
        position: number[];
        target: number[];
        zoom: number;
      };
      const before = JSON.parse(prepareCamera!) as { position: number[]; target: number[]; zoom: number };
      return [now.position, now.target, now.zoom]
        .flat(2)
        .every(
          (value, index) => Math.abs(value - [before.position, before.target, before.zoom].flat(2)[index]!) < 1e-6,
        );
    })
    .toBe(true);
});

test("two-part object enables Assembly View", async ({ page }) => {
  await openProject(page, MULTI);
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeEnabled();
});

test("a single cube does not enable Assembly View", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByRole("button", { name: "Assembly View", exact: true })).toBeDisabled();
});

test("New Project switches Assembly View off", async ({ page }) => {
  await openProject(page, MULTI);
  await tree(page).locator("[data-object-id]").first().click();
  await page.keyboard.press("Control+k");
  await page.getByRole("dialog", { name: "Clone" }).getByRole("button", { name: "OK", exact: true }).click();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await discardProject(page);
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
});

test("Delete All switches Assembly View off", async ({ page }) => {
  await openProject(page, MULTI);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "on");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete All", exact: true }).click();
  await expect(page.getByTestId("viewport").first()).toHaveAttribute("data-assemble-view", "off");
});

const host = (page: import("@playwright/test").Page) => shownTab(page).getByTestId("viewport");
const frame = (page: import("@playwright/test").Page) => shownTab(page).locator(".viewport").first();
const tree = (page: import("@playwright/test").Page) => page.getByTestId("object-list");
const selection = async (page: import("@playwright/test").Page) =>
  JSON.parse((await frame(page).getAttribute("data-selection")) ?? "[]") as { object: number; volume?: number }[];
const picks = async (page: import("@playwright/test").Page) =>
  JSON.parse((await host(page).getAttribute("data-pick-points")) ?? "[]") as {
    object: number;
    volume: number;
    x: number;
    y: number;
    selected: boolean;
  }[];
async function enterAssembly(page: import("@playwright/test").Page) {
  await openProject(page, PAIR);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect(host(page)).not.toHaveAttribute("data-drawing");
  await expect.poll(async () => (await picks(page)).length, { timeout: 20_000 }).toBeGreaterThan(0);
}
async function clickPart(
  page: import("@playwright/test").Page,
  volume: number,
  modifiers?: ("Alt" | "Control" | "Shift")[],
) {
  const box = (await host(page).locator("canvas").boundingBox())!;
  const point = (await picks(page)).find((item) => item.volume === volume);
  if (!point) throw new Error("part " + volume + " not drawn");
  for (const key of modifiers ?? []) await page.keyboard.down(key);
  await page.mouse.click(box.x + point.x, box.y + point.y);
  for (const key of modifiers ?? []) await page.keyboard.up(key);
}

test("mode Object selects the whole object and mode Part selects the clicked part", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await clickPart(page, 511);
  await expect.poll(() => selection(page)).toEqual([{ object: 500 }]);
  const objectRow = tree(page).locator('[data-object-id="500"]');
  await expect(objectRow).toHaveAttribute("aria-selected", "true");
  await expect
    .poll(async () => (await picks(page)).filter((item) => item.object === 500).every((item) => item.selected))
    .toBe(true);
  await page.getByRole("combobox", { name: "Selection Mode", exact: true }).selectOption("part");
  await clickPart(page, 511);
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
  await expect
    .poll(async () =>
      [
        ...new Set(
          (await picks(page)).filter((item) => item.object === 500).map((item) => item.volume + ":" + item.selected),
        ),
      ].sort(),
    )
    .toEqual(["511:true", "512:false", "513:false"]);
});

test("Alt + click takes the other kind; an empty click and Esc clear", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await clickPart(page, 511, ["Alt"]);
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
  await page.getByRole("combobox", { name: "Selection Mode", exact: true }).selectOption("part");
  await clickPart(page, 511, ["Alt"]);
  await expect.poll(() => selection(page)).toEqual([{ object: 500 }]);
  const box = (await host(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + 8, box.y + 8);
  await expect.poll(() => selection(page)).toEqual([]);
  await clickPart(page, 511);
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
  await page.keyboard.press("Escape");
  await expect.poll(() => selection(page)).toEqual([]);
});

test("Shift + drag selects by box, Ctrl+A selects the plate, Ctrl + click toggles", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  const box = (await host(page).locator("canvas").boundingBox())!;
  await page.keyboard.down("Shift");
  const points = await picks(page);
  const xs = points.map((item) => item.x);
  const ys = points.map((item) => item.y);
  const x0 = box.x + Math.max(5, Math.min(...xs) - 30);
  const y0 = box.y + Math.max(5, Math.min(...ys) - 30);
  const x1 = box.x + Math.min(box.width - 5, Math.max(...xs) + 30);
  const y1 = box.y + Math.min(box.height - 5, Math.max(...ys) + 30);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  await page.mouse.move(x1, y1, { steps: 5 });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await selection(page)).length).toBeGreaterThan(1);
  const boxed = await selection(page);
  expect(boxed.some((item) => item.object === 500)).toBe(true);
  expect(new Set(boxed.map((item) => item.object)).size).toBeGreaterThan(1);
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await page.keyboard.press("Control+a");
  const objectIds = await tree(page)
    .locator("[data-object-id]")
    .evaluateAll((rows) => rows.map((row) => Number(row.getAttribute("data-object-id"))));
  await expect
    .poll(async () => (await selection(page)).map((item) => item.object).sort((a, b) => a - b))
    .toEqual(objectIds.sort((a, b) => a - b));
  await page.getByRole("combobox", { name: "Selection Mode", exact: true }).selectOption("part");
  await clickPart(page, 511);
  await clickPart(page, 513, ["Control"]);
  await expect
    .poll(async () => (await selection(page)).map((item) => item.volume).sort((a, b) => a! - b!))
    .toEqual([511, 513]);
  await clickPart(page, 513, ["Control"]);
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
});

test("selection comes along from Prepare and goes back with Return", async ({ page }) => {
  test.setTimeout(120_000);
  await openProject(page, PAIR);
  const partsRow = tree(page).locator('[data-object-id="500"]');
  await partsRow.getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByRole("treeitem").filter({ hasText: "Part1" }).click();
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect.poll(async () => (await picks(page)).find((item) => item.volume === 511)?.selected).toBe(true);
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "off");
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511 }]);
  await expect(tree(page).getByRole("treeitem").filter({ hasText: "Part1" })).toHaveAttribute("aria-selected", "true");
});

test("a row chosen in the object list is drawn as selected in the assemble view", async ({ page }) => {
  test.setTimeout(120_000);
  await openProject(page, PAIR);
  await tree(page).locator('[data-object-id="500"]').getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByRole("treeitem").filter({ hasText: "Part1" }).click();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect
    .poll(async () =>
      [
        ...new Set(
          (await picks(page)).filter((item) => item.object === 500).map((item) => item.volume + ":" + item.selected),
        ),
      ].sort(),
    )
    .toEqual(["511:true", "512:false", "513:false"]);
});

test("the selection bar is hidden while a painting tool is open", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await tree(page).locator('[data-object-id="500"]').click();
  await page.keyboard.press("n");
  await expect(page.getByRole("heading", { name: "Color Painting", exact: true })).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Selection Mode", exact: true })).toHaveCount(0);
  await page.keyboard.press("n");
  await expect(page.getByRole("heading", { name: "Color Painting", exact: true })).toHaveCount(0);
  await expect(page.getByRole("combobox", { name: "Selection Mode", exact: true })).toBeVisible();
});
