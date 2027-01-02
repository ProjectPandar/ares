// IDEX/IQEX ghosts: head transform from the core follows the live instance matrix, hover names the
// routed filament, and clicking opens the picker for that head so another lane recolours it.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-imex-ghosts/`;
const source = `${root}tests/parity/imex-plate-routing/window-single-copy.3mf`;
const twoObjects = `${root}tests/parity/imex-plate-routing/window-copy.3mf`;
type Ghost = {
  plate: number;
  head: number;
  object: number;
  instance: number;
  filament: number | null;
  color: string | null;
  position: [number, number, number];
  center: [number, number, number];
  client: [number, number];
};

function patchedProject(path: string, changes: Record<string, unknown>) {
  const entries = unzipSync(readFileSync(source));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(settings, changes);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  writeFileSync(path, zipSync(entries));
}

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
      const state = { imexQueries: 0 };
      (window as unknown as { ghostProbe: typeof state }).ghostProbe = state;
      const post = Worker.prototype.postMessage as (
        this: Worker,
        message: unknown,
        options?: Transferable[] | StructuredSerializeOptions,
      ) => void;
      const spy = function (this: Worker, message: unknown, options?: Transferable[] | StructuredSerializeOptions) {
        if ((message as { kind?: string })?.kind === "platerPlateImexModes") state.imexQueries += 1;
        post.call(this, message, options);
      };
      Worker.prototype.postMessage = spy as typeof Worker.prototype.postMessage;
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
const ghosts = async (page: Page): Promise<Ghost[]> =>
  JSON.parse((await viewport(page).getAttribute("data-imex-ghosts")) ?? "[]") as Ghost[];
const queries = (page: Page) =>
  page.evaluate(() => (window as unknown as { ghostProbe: { imexQueries: number } }).ghostProbe.imexQueries);
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}
async function waitGhost(page: Page) {
  await expect.poll(async () => (await ghosts(page)).length).toBe(1);
  return (await ghosts(page))[0];
}

test("a ghost follows the object's move and live drag, and hover names its filament", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, source);
  const ghost = await waitGhost(page);
  expect(ghost).toMatchObject({ plate: 0, head: 1, filament: 2, color: "#2680DE" });
  expect(ghost.center[0] - ghost.position[0]).toBeCloseTo(0, 3);

  await page.mouse.move(ghost.client[0], ghost.client[1]);
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip).toBeVisible();
  await expect(tooltip).toContainText("T2 -> filament 2");
  await page.mouse.move(5, 5);
  await expect(tooltip).toHaveCount(0);

  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const original = Number(await positionX.inputValue());
  await positionX.fill(String(original + 10));
  await positionX.press("Enter");
  await expect.poll(async () => (await waitGhost(page)).center[0]).toBeCloseTo(ghost.center[0] + 10, 1);

  const before = await waitGhost(page);
  const beforeQueries = await queries(page);
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  // A non-painting tool keeps picking enabled until a gizmo drag starts (GLCanvas3D.cpp:8288).
  await page.mouse.move(before.client[0], before.client[1]);
  await expect(page.getByRole("tooltip")).toContainText("T2 -> filament 2");
  const shown = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    center: [number, number];
    x: [number, number];
  };
  const canvas = viewport(page).locator("canvas");
  const box = (await canvas.boundingBox())!;
  const [gx, gy] = [box.x + shown.x[0], box.y + shown.x[1]];
  const [dx, dy] = [shown.x[0] - shown.center[0], shown.x[1] - shown.center[1]];
  await page.mouse.move(gx, gy);
  await page.mouse.down();
  await page.mouse.move(gx + 0.5 * dx, gy + 0.5 * dy, { steps: 10 });
  await expect(page.getByRole("tooltip")).toHaveCount(0);
  await expect.poll(async () => Math.abs((await waitGhost(page)).center[0] - before.center[0])).toBeGreaterThan(1);
  const dragged = await waitGhost(page);
  expect(await queries(page), "no IMEX query while the button is down").toBe(beforeQueries);
  const preview = JSON.parse((await canvas.getAttribute("data-drag-matrix"))!) as number[];
  expect(dragged.center[0] - before.center[0]).toBeCloseTo(preview[12] - before.position[0] + 200, 0);
  await page.mouse.up();
  await expect.poll(async () => (await waitGhost(page)).center[0]).toBeCloseTo(dragged.center[0], 1);
});

test("clicking a two-lane ghost opens the picker for its head and recolours the ghost", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}two-lane-ghost.3mf`;
  patchedProject(input, { physical_extruder_map: ["1", "1"] });
  await developerConfig(page);
  await openProject(page, input);
  const ghost = await waitGhost(page);
  expect(ghost).toMatchObject({ plate: 0, head: 1, filament: 1, color: "#E53131" });
  await page.mouse.move(ghost.client[0], ghost.client[1]);
  await expect(page.getByRole("tooltip")).toContainText("T2 -> filament 1");
  await page.mouse.click(ghost.client[0], ghost.client[1]);
  const dialog = page.getByRole("dialog", { name: "Filaments per head", exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("group", { name: "T2", exact: true })).toBeVisible();
  await expect(dialog.getByRole("group", { name: "T1", exact: true })).toHaveCount(0);
  await dialog.getByRole("radio", { name: "T2 filament 2", exact: true }).click();
  await expect.poll(async () => (await waitGhost(page)).filament).toBe(2);
  const recoloured = await waitGhost(page);
  expect(recoloured.color).toBe("#2680DE");
  await page.mouse.move(5, 5);
  await page.mouse.move(recoloured.client[0], recoloured.client[1]);
  await expect(page.getByRole("tooltip")).toContainText("T2 -> filament 2");
});

test("a real object in front of a ghost wins the pick", async ({ page }) => {
  test.setTimeout(300_000);
  await developerConfig(page);
  await openProject(page, twoObjects);
  await expect.poll(async () => (await ghosts(page)).length).toBe(2);
  const behind = (await ghosts(page)).find((ghost) => ghost.object === 3)!;
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const positionY = page.getByRole("textbox", { name: "Position Y", exact: true });
  const sizeZ = page.getByRole("textbox", { name: "Size Z", exact: true });
  await positionX.fill(behind.center[0].toFixed(2));
  await positionX.press("Enter");
  await positionY.fill(behind.center[1].toFixed(2));
  await positionY.press("Enter");
  await sizeZ.fill("20");
  await sizeZ.press("Enter");
  await page.getByTestId("object-list").getByRole("treeitem").nth(2).click();
  await expect(page.getByTestId("object-list").getByRole("treeitem").nth(2)).toHaveAttribute("aria-selected", "true");
  await page.mouse.move(behind.client[0], behind.client[1]);
  await expect(page.getByRole("tooltip")).toHaveCount(0);
  await page.mouse.click(behind.client[0], behind.client[1]);
  await expect(page.getByTestId("object-list").getByRole("treeitem").nth(1)).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("dialog", { name: "Filaments per head", exact: true })).toHaveCount(0);
});
