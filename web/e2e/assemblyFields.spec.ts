import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { host, tree } from "./assemblyPage";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";
import { downloadProjectFile } from "./projectDownload";

const TWO_GAP = fileURLToPath(
  new URL("../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf", import.meta.url),
);
const field = (page: Page, name: string) => page.getByRole("textbox", { name, exact: true });
const row = (page: Page, name: string) => page.getByRole("group", { name, exact: true });

async function type(page: Page, name: string, value: string) {
  await field(page, name).fill(value);
  await field(page, name).press("Enter");
}

/** The `<assemble_item>` and `<item>` transforms of a saved project by object id. */
function transforms(path: string) {
  const files = unzipSync(readFileSync(path));
  const read = (name: string, tag: string, id: string): Record<string, number[]> =>
    Object.fromEntries(
      strFromU8(files[name]!)
        .split(`<${tag} `)
        .slice(1)
        .map((item) => [
          item.split(`${id}="`)[1]!.split('"')[0]!,
          item
            .split('transform="')[1]!
            .split('"')[0]!
            .split(" ")
            .map((value) => Number(Number(value).toFixed(4))),
        ]),
    );
  return {
    assemble: read("Metadata/model_settings.config", "assemble_item", "object_id"),
    build: read("3D/3dmodel.model", "item", "objectid"),
  };
}

test("the Position and Rotate fields of the assembly view show and change only the assembly", async ({
  page,
}, info) => {
  test.setTimeout(240_000);
  await openProject(page, TWO_GAP);
  const before = info.outputPath("before.3mf");
  await downloadProjectFile(page, before);
  await tree(page).locator("[data-object-id]").first().click();
  const prepare = await field(page, "Position X").inputValue();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect(field(page, "Position X")).toHaveValue("115.00");
  await expect(field(page, "Rotate (absolute) Z")).toHaveValue("0.00");
  for (const name of ["Scale", "Size"]) await expect(row(page, name)).toHaveCount(0);
  await type(page, "Position X", "125");
  await expect(field(page, "Position X")).toHaveValue("125.00");
  await type(page, "Rotate (absolute) Z", "90");
  await expect(field(page, "Rotate (absolute) Z")).toHaveValue("90.00");

  await page.getByRole("button", { name: "Return", exact: true }).click();
  await expect(field(page, "Position X")).toHaveValue(prepare);
  await expect(field(page, "Rotate (absolute) Z")).toHaveValue("0.00");
  for (const name of ["Scale", "Size"]) await expect(row(page, name)).toBeVisible();
  const after = info.outputPath("after.3mf");
  await downloadProjectFile(page, after);
  const [old, now] = [before, after].map(transforms);
  expect(now!.build).toEqual(old!.build);
  expect(now!.assemble["6"]).toEqual(old!.assemble["6"]);
  expect(now!.assemble["4"]!.slice(0, 9)).toEqual([0, 1, 0, -1, 0, 0, 0, 0, 1]);
  expect(now!.assemble["4"]![9]).toBeCloseTo(125, 1);
});

test("the group fields of the assembly view move only the assembly", async ({ page }, info) => {
  test.setTimeout(240_000);
  await openProject(page, TWO_GAP);
  const before = info.outputPath("before.3mf");
  await downloadProjectFile(page, before);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  const rows = tree(page).locator("[data-object-id]");
  await rows.first().click();
  await rows.last().click({ modifiers: ["ControlOrMeta"] });
  await expect(row(page, "Translate")).toBeVisible();
  for (const name of ["Scale", "Size"]) await expect(row(page, name)).toHaveCount(0);
  await type(page, "Translate X", "10");
  await page.getByRole("button", { name: "Return", exact: true }).click();
  const after = info.outputPath("after.3mf");
  await downloadProjectFile(page, after);
  const [old, now] = [before, after].map(transforms);
  expect(now!.build).toEqual(old!.build);
  for (const id of ["4", "6"]) expect(now!.assemble[id]![9]! - old!.assemble[id]![9]!).toBeCloseTo(10, 1);
});

test("the selected object corner lines are yellow in the assembly view", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page, TWO_GAP);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await tree(page).locator("[data-object-id]").first().click();
  await expect(row(page, "Rotate (absolute)")).toBeVisible();
  const count = (rgb: [number, number, number]) =>
    host(page)
      .locator("canvas")
      .evaluate((node, want) => {
        const source = node as HTMLCanvasElement;
        const copy = document.createElement("canvas");
        copy.width = source.width;
        copy.height = source.height;
        const context = copy.getContext("2d")!;
        context.drawImage(source, 0, 0);
        const data = context.getImageData(0, 0, source.width, source.height).data;
        let total = 0;
        for (let i = 0; i < data.length; i += 4)
          if (data[i] === want[0] && data[i + 1] === want[1] && data[i + 2] === want[2]) total++;
        return total;
      }, rgb);
  await expect.poll(() => count([255, 255, 0])).toBeGreaterThan(0);
  await expect.poll(() => count([255, 255, 255])).toBe(0);
});

test("the assembly View menu disables Prepare-only rows and restores them after Return", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page, TWO_GAP);
  const open = () =>
    page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await open();
  const menu = page.getByRole("menu", { name: "View menu" });
  for (const name of ["3D Navigator", "Axes", "Gridlines", "Overhangs", "Labels", "Focus mode", "Center of mass"])
    await expect(menu.getByRole("menuitemcheckbox", { name, exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await open();
  for (const name of ["3D Navigator", "Axes", "Gridlines", "Overhangs", "Labels", "Focus mode", "Center of mass"])
    await expect(menu.getByRole("menuitemcheckbox", { name, exact: true })).toBeEnabled();
});

test("the assembly view shows Move, Rotate and Color Painting and moves in the assembly frame", async ({
  page,
}, info) => {
  test.setTimeout(240_000);
  await openProject(page, TWO_GAP);
  const before = info.outputPath("before.3mf");
  await downloadProjectFile(page, before);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await tree(page).locator("[data-object-id]").first().click();
  const gizmos = page.getByRole("toolbar", { name: "Gizmos" });
  await expect(gizmos.getByRole("button")).toHaveCount(3);
  for (const name of ["Move", "Rotate", "Color Painting"])
    await expect(gizmos.getByRole("button", { name, exact: true })).toBeVisible();
  await gizmos.getByRole("button", { name: "Move", exact: true }).click();
  await expect(gizmos.getByRole("button", { name: "Move", exact: true })).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("r");
  await expect(gizmos.getByRole("button", { name: "Rotate", exact: true })).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("m");
  await expect(gizmos.getByRole("button", { name: "Move", exact: true })).toHaveAttribute("aria-pressed", "true");
  const raw = await host(page).getAttribute("data-gizmo");
  const shown = JSON.parse(raw!) as { x: [number, number]; y: [number, number]; center: [number, number] };
  const box = (await host(page).locator("canvas").boundingBox())!;
  const [gx, gy] = [box.x + shown.x[0], box.y + shown.x[1]];
  const [dx, dy] = [shown.x[0] - shown.center[0], shown.x[1] - shown.center[1]];
  await page.mouse.move(gx, gy);
  await page.mouse.down();
  await page.mouse.move(gx + 0.8 * dx, gy + 0.8 * dy, { steps: 10 });
  await page.mouse.up();
  await page.getByRole("button", { name: "Return", exact: true }).click();
  const after = info.outputPath("after.3mf");
  await downloadProjectFile(page, after);
  const [old, now] = [before, after].map(transforms);
  expect(now!.build).toEqual(old!.build);
  const firstId = Object.keys(old!.assemble)[0]!;
  const moved = now!.assemble[firstId]!;
  expect(moved[9]!).toBeGreaterThan(old!.assemble[firstId]![9]!);
  expect(moved[10]).toBeCloseTo(old!.assemble[firstId]![10]!, 3);
  expect(moved[11]).toBeCloseTo(old!.assemble[firstId]![11]!, 3);
});

test("the assembly tool row keeps Color Painting and the bar, and stays beside the strip", async ({ page }) => {
  test.setTimeout(180_000);
  const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
  await openProject(page, CUBE);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await tree(page).locator("[data-object-id]").first().click();
  const gizmos = page.getByRole("toolbar", { name: "Gizmos" });
  await expect(gizmos.getByRole("button")).toHaveCount(3);
  await expect(gizmos.getByRole("button", { name: "Color Painting", exact: true })).toBeDisabled();
  await gizmos.getByRole("button", { name: "Move", exact: true }).click();
  await expect(page.getByRole("spinbutton", { name: "Explosion Ratio", exact: true })).toBeVisible();
  const strip = (await page.getByRole("toolbar", { name: "Filaments" }).boundingBox())!;
  const tools = (await gizmos.boundingBox())!;
  expect(tools.x).toBeGreaterThanOrEqual(strip.x + strip.width);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(async () => (await host(page).locator("canvas").boundingBox())!.width).toBe(390);
  for (const button of await gizmos.getByRole("button").all()) {
    const box = (await button.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
  }
  const slots = page.getByRole("toolbar", { name: "Filaments" });
  const stripBox = (await slots.boundingBox())!;
  for (const button of await slots.getByRole("button").all()) {
    const box = (await button.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(stripBox.x - 0.5);
    expect(box.x + box.width).toBeLessThanOrEqual(stripBox.x + stripBox.width + 0.5);
  }
});

test("Measure and Assembly require explosion ratio 1 in the assembly view", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page, TWO_GAP);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await tree(page).locator("[data-object-id]").first().click();
  const gizmos = page.getByRole("toolbar", { name: "Gizmos" });
  const measure = gizmos.getByRole("button", { name: "Measure", exact: true });
  const assembly = gizmos.getByRole("button", { name: "Assembly", exact: true });
  await expect(measure).toBeEnabled();
  await expect(assembly).toBeEnabled();
  const ratio = page.getByRole("spinbutton", { name: "Explosion Ratio", exact: true });
  await ratio.fill("2");
  await ratio.press("Enter");
  await expect(measure).toBeDisabled();
  await expect(assembly).toBeDisabled();
  await page.keyboard.press("u");
  await page.keyboard.press("y");
  await expect(host(page)).not.toHaveAttribute("data-gizmo");
  await ratio.fill("1");
  await ratio.press("Enter");
  await expect(measure).toBeEnabled();
  await measure.click();
  await expect(measure).toHaveAttribute("aria-pressed", "true");
  await ratio.fill("2");
  await ratio.press("Enter");
  await expect(measure).toHaveAttribute("aria-pressed", "false");
  await expect(measure).toBeDisabled();
  await ratio.fill("1");
  await ratio.press("Enter");
  await expect(measure).toBeEnabled();
});
