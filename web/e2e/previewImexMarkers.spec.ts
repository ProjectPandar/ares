// Preview IDEX/IQEX secondary carriage markers and colours (`GCodeViewer.cpp:2199-2395`).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { saveProjectFixture } from "./saveProjectFixture";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/preview-imex-markers/`;
const fixture = (name: string) => `${root}tests/parity/imex-plate-routing/${name}`;
const COPY = fixture("window-single-copy.3mf");
const MIRROR = fixture("window-single-mirror.3mf");
type Marker = {
  role: "primary" | "secondary";
  head: number;
  filament: number | null;
  color: string;
  opacity: number;
  position: [number, number, number];
  mirrorX?: boolean;
  mirrorY?: boolean;
  xTerm?: number;
  yTerm?: number;
  boxOffsetX?: number;
  boxOffsetY?: number;
  priBoxOffsetX?: number;
  priBoxOffsetY?: number;
  boxWx?: number;
  boxWy?: number;
};
type Box = {
  role: "primary" | "secondary";
  head: number;
  color: string;
  opacity: number;
  min: [number, number, number];
  max: [number, number, number];
};

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      theme: "light",
      mode: "advanced",
      installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
      developerMode: true,
    },
  );
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const markers = async (page: Page): Promise<Marker[]> =>
  JSON.parse((await viewport(page).getAttribute("data-imex-markers")) ?? "[]") as Marker[];
const boxes = async (page: Page): Promise<Box[]> =>
  JSON.parse((await viewport(page).getAttribute("data-imex-boxes")) ?? "[]") as Box[];
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}
async function sliceAndPreview(page: Page, path: string) {
  await openProject(page, path);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
}
async function moveMiddle(page: Page) {
  const slider = page.getByRole("slider", { name: "Moves" });
  await expect(slider).toBeVisible({ timeout: 60_000 });
  const max = Number(await slider.getAttribute("aria-valuemax"));
  expect(max).toBeGreaterThan(2);
  await slider.fill(String(Math.floor(max / 2)));
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
}
async function expectPlacement(page: Page, mirror: boolean) {
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(2);
  const [primary, secondary] = await markers(page);
  expect(primary.role).toBe("primary");
  expect(secondary.role).toBe("secondary");
  expect(secondary.head).toBe(1);
  expect(secondary.mirrorX).toBe(mirror);
  expect(secondary.mirrorY).toBe(false);
  const expectedX = secondary.mirrorX ? secondary.xTerm! - primary.position[0] : primary.position[0] + secondary.xTerm!;
  const expectedY = secondary.mirrorY ? secondary.yTerm! - primary.position[1] : primary.position[1] + secondary.yTerm!;
  expect(Math.abs(secondary.position[0] - expectedX)).toBeLessThan(1e-4);
  expect(Math.abs(secondary.position[1] - expectedY)).toBeLessThan(1e-4);
  expect(secondary.position[2]).toBeCloseTo(primary.position[2], 6);
  return { primary, secondary };
}

test("copy and mirror markers follow the plan terms, recolour in Filament view and disappear on another printer", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await sliceAndPreview(page, COPY);
  // Fresh load: the slider is at the end and the marker has not been latched.
  expect(await markers(page)).toEqual([]);
  await moveMiddle(page);
  const { primary, secondary } = await expectPlacement(page, false);
  expect(primary.color).toBe("#FFFFFF");
  expect(secondary.color).toBe("#F0E442");
  expect(primary.opacity).toBeCloseTo(0.65, 6);
  expect(secondary.opacity).toBeCloseTo(0.65, 6);

  await page.getByRole("combobox", { name: "View type" }).selectOption("ColorPrint");
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect.poll(async () => (await markers(page))[0]?.color, { timeout: 30_000 }).toBe("#E53131");
  expect((await markers(page))[1].color).toBe("#2680DE");
  await page.getByRole("combobox", { name: "View type" }).selectOption("FeatureType");
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect.poll(async () => (await markers(page))[0]?.color, { timeout: 30_000 }).toBe("#FFFFFF");
  expect((await markers(page))[1].color).toBe("#F0E442");

  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("option", { name: "Bambu Lab P1S", exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(0);
  await expect.poll(async () => (await boxes(page)).length, { timeout: 30_000 }).toBe(0);

  const mirror = await context.newPage();
  await developerConfig(mirror);
  await sliceAndPreview(mirror, MIRROR);
  await moveMiddle(mirror);
  const placed = await expectPlacement(mirror, true);
  expect(placed.primary.color).toBe("#FFFFFF");
  expect(placed.secondary.color).toBe("#F0E442");
});

test("translucent toolpaths hide every IMEX marker", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}translucent-copy.3mf`;
  const entries = unzipSync(readFileSync(COPY));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  settings.filament_colour = ["#E5313180", "#2680DE80"];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(input, zipSync(entries));
  await developerConfig(page);
  await sliceAndPreview(page, input);
  await moveMiddle(page);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(2);
  await page.getByRole("combobox", { name: "View type" }).selectOption("ColorPrint");
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(0);
  await page.getByRole("combobox", { name: "View type" }).selectOption("FeatureType");
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(2);
});

test("clearance boxes follow the plan and toggle from the View menu", async ({ page, context }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, COPY);
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  const prepareMenu = page.getByRole("menu", { name: "Menu", exact: true });
  await expect(prepareMenu.getByRole("menuitem", { name: "View", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await sliceAndPreview(page, COPY);
  await moveMiddle(page);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(2);
  await expect.poll(async () => (await boxes(page)).length, { timeout: 30_000 }).toBe(2);
  const [primary, secondary] = await markers(page);
  const [primaryBox, secondaryBox] = await boxes(page);
  expect(primaryBox.role).toBe("primary");
  expect(secondaryBox.role).toBe("secondary");
  const [wx, wy] = [primary.boxWx!, primary.boxWy!];
  const height = Math.max(wx, wy);
  const cases = [
    [primaryBox, primary, primary.priBoxOffsetX!, primary.priBoxOffsetY!],
    [secondaryBox, secondary, secondary.boxOffsetX!, secondary.boxOffsetY!],
  ] as const;
  for (const [box, marker, offsetX, offsetY] of cases) {
    expect(box.min[0]).toBeCloseTo(marker.position[0] + offsetX, 5);
    expect(box.min[1]).toBeCloseTo(marker.position[1] + offsetY, 5);
    expect(box.min[2]).toBeCloseTo(marker.position[2], 5);
    expect(box.max[0] - box.min[0]).toBeCloseTo(wx, 5);
    expect(box.max[1] - box.min[1]).toBeCloseTo(wy, 5);
    expect(box.max[2] - box.min[2]).toBeCloseTo(height, 5);
    expect(box.color).toBe(marker.color);
    expect(box.opacity).toBeCloseTo(0.65, 6);
  }

  const openViewMenu = async () => {
    await page.getByRole("button", { name: "Menu", exact: true }).click();
    const menu = page.getByRole("menu", { name: "Menu", exact: true });
    await menu.getByRole("menuitem", { name: "View", exact: true }).click();
    const view = page.getByRole("menu", { name: "View", exact: true });
    return view.getByRole("menuitemcheckbox", { name: "Show IDEX/IQEX Toolhead Boxes", exact: true });
  };
  let row = await openViewMenu();
  await expect(row).toHaveAttribute("aria-checked", "true");
  await row.click();
  await expect.poll(async () => (await boxes(page)).length, { timeout: 30_000 }).toBe(0);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(2);
  expect(
    await page.evaluate(
      () => (JSON.parse(localStorage.getItem("ares.config")!) as Record<string, unknown>).showImexToolheadBoxes,
    ),
  ).toBe(false);
  row = await openViewMenu();
  await expect(row).toHaveAttribute("aria-checked", "false");
  await row.click();
  await expect.poll(async () => (await boxes(page)).length, { timeout: 30_000 }).toBe(2);

  // A zero clearance suppresses every box while the markers stay.
  const zero = `${artifacts}zero-clearance-copy.3mf`;
  const entries = unzipSync(readFileSync(COPY));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  settings.imex_nozzle_clearance_y = "0";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(zero, zipSync(entries));
  const page2 = await context.newPage();
  await developerConfig(page2);
  await sliceAndPreview(page2, zero);
  await moveMiddle(page2);
  await expect.poll(async () => (await markers(page2)).length, { timeout: 30_000 }).toBe(2);
  expect(await boxes(page2)).toEqual([]);
});

test("Primary, firmware-managed and non-IMEX Preview keep only the default primary marker and no boxes", async ({
  page,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await sliceAndPreview(page, fixture("window-single-primary.3mf"));
  await moveMiddle(page);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(1);
  let [primary] = await markers(page);
  expect(primary.role).toBe("primary");
  expect(primary.head).toBe(-1);
  expect(primary.color).toBe("#FFFFFF");
  expect(primary.opacity).toBeCloseTo(0.5, 6);
  expect(await boxes(page)).toEqual([]);

  const firmware = `${artifacts}firmware-copy.3mf`;
  const entries = unzipSync(readFileSync(COPY));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  settings.imex_firmware_managed_zones = "1";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(firmware, zipSync(entries));
  await sliceAndPreview(page, firmware);
  await moveMiddle(page);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(1);
  [primary] = await markers(page);
  expect(primary.role).toBe("primary");
  expect(primary.head).toBe(-1);
  expect(primary.color).toBe("#FFFFFF");
  expect(primary.opacity).toBeCloseTo(0.5, 6);
  expect(await boxes(page)).toEqual([]);

  const p1s = `${artifacts}p1s.3mf`;
  writeFileSync(p1s, saveProjectFixture());
  await sliceAndPreview(page, p1s);
  await moveMiddle(page);
  await expect.poll(async () => (await markers(page)).length, { timeout: 30_000 }).toBe(1);
  [primary] = await markers(page);
  expect(primary.role).toBe("primary");
  expect(primary.head).toBe(-1);
  expect(primary.color).toBe("#FFFFFF");
  expect(primary.opacity).toBeCloseTo(0.5, 6);
  expect(await boxes(page)).toEqual([]);
});
