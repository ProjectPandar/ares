// IDEX/IQEX zone overlays in Prepare: drawn rectangles match the core zone layout, and a collision
// still shows the reserved-zone placement error.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-imex-zones/`;
const source = `${root}tests/parity/imex-plate-routing/window-single-primary.3mf`;
type Zone = {
  plate: number;
  kind: "copy" | "mirror" | "collision" | "margin";
  min: [number, number];
  max: [number, number];
};
type Icon = { plate: number; action: string; x: number; y: number };

function handCalculatedBed(path: string) {
  const entries = unzipSync(readFileSync(source));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(settings, {
    imex_tools_per_gantry: "2",
    imex_gantry_count: "1",
    imex_tool_layout: "front-left",
    imex_nozzle_clearance_x: "5",
    imex_nozzle_clearance_y: "0",
    imex_carriage_margin: "2",
    imex_viz_theme: "standard",
  });
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(path, zipSync(entries));
}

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
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];
const drawnZones = async (page: Page): Promise<Zone[]> =>
  JSON.parse((await viewport(page).getAttribute("data-imex-zones")) ?? "[]") as Zone[];
async function clickIcon(page: Page) {
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "imexMode")).toBe(true);
  const item = (await icons(page)).find(({ plate, action }) => plate === 0 && action === "imexMode")!;
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + item.x, box.y + item.y);
}
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}

test("zone overlays draw the core's copy and mirror rectangles and keep the collision error", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}hand-calculated.3mf`;
  handCalculatedBed(input);
  await developerConfig(page);
  await openProject(page, input);
  await expect(viewport(page)).toHaveAttribute("data-imex-theme", "standard");
  await expect.poll(async () => await drawnZones(page)).toEqual([]);

  await clickIcon(page);
  await expect
    .poll(async () => await drawnZones(page))
    .toEqual([{ plate: 0, kind: "copy", min: [210, 0], max: [410, 400] }]);
  await page.screenshot({ path: `${artifacts}copy.png` });

  await clickIcon(page);
  await expect
    .poll(async () => await drawnZones(page))
    .toEqual([
      { plate: 0, kind: "mirror", min: [210, 0], max: [410, 400] },
      { plate: 0, kind: "collision", min: [205, 0], max: [210, 400] },
      { plate: 0, kind: "margin", min: [203, 0], max: [205, 400] },
    ]);
  await page.screenshot({ path: `${artifacts}mirror.png` });

  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.fill("207");
  await positionX.press("Enter");
  const error = page.getByTestId("slice-warning").filter({ hasText: "Cannot slice: an object overlaps" });
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Error:\nCannot slice: an object overlaps an area reserved for IDEX/IQEX parallel printing (a secondary zone, or a carriage clearance strip inside the primary zone).",
  );
  await expect(page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
});

test("Preview draws the IMEX zone overlays for the current plate", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}preview-hand-calculated.3mf`;
  handCalculatedBed(input);
  await developerConfig(page);
  await openProject(page, input);
  await clickIcon(page);
  await expect
    .poll(async () => await drawnZones(page))
    .toEqual([{ plate: 0, kind: "copy", min: [210, 0], max: [410, 400] }]);

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  await expect(viewport(page)).toHaveAttribute("data-imex-theme", "standard");
  await expect
    .poll(async () => await drawnZones(page))
    .toEqual([{ plate: 0, kind: "copy", min: [210, 0], max: [410, 400] }]);
});
