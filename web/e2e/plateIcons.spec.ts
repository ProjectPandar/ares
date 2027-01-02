// Plate icon column and name edit icon (`PartPlate::render_icons`, PartPlate.cpp:2586-2755).
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { saveProjectFixture } from "./saveProjectFixture";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-icons/`;
const INSTALLED = { BBL: { "Bambu Lab P1S": ["0.4"], "Bambu Lab H2D": ["0.4"] } };
type Icon = { plate: number; action: string; id: number; x: number; y: number; tooltip: string };

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, mode: "advanced", installedPrinters: INSTALLED, developerMode: true },
  );
}
async function openFixture(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const settled = (page: Page) => expect(viewport(page)).not.toHaveAttribute("data-drawing");
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];
async function icon(page: Page, plate: number, action: string) {
  await expect
    .poll(async () => (await icons(page)).some((item) => item.plate === plate && item.action === action))
    .toBe(true);
  return (await icons(page)).find((item) => item.plate === plate && item.action === action)!;
}
async function point(page: Page, plate: number, action: string) {
  const item = await icon(page, plate, action);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  return { x: box.x + item.x, y: box.y + item.y, item };
}
async function clickIcon(page: Page, plate: number, action: string) {
  const at = await point(page, plate, action);
  await page.mouse.click(at.x, at.y);
}
async function hoverIcon(page: Page, plate: number, action: string) {
  const at = await point(page, plate, action);
  await page.mouse.move(at.x, at.y);
  return at.item;
}

async function pixelAtPoint(page: Page, x: number, y: number) {
  await settled(page);
  const canvas = viewport(page).locator("canvas");
  const box = (await canvas.boundingBox())!;
  return canvas.evaluate(
    (element: HTMLCanvasElement, [px, py, width]: [number, number, number]) => {
      const scale = element.width / width;
      const context = document.createElement("canvas").getContext("2d")!;
      context.canvas.width = element.width;
      context.canvas.height = element.height;
      context.drawImage(element, 0, 0);
      const data = context.getImageData(Math.round(px * scale), Math.round(py * scale), 1, 1).data;
      return [...data.slice(0, 3)] as [number, number, number];
    },
    [x, y, box.width] as [number, number, number],
  );
}

test("plate icons draw the source column and name edit icon, hover tooltips, dark theme and Preview", async ({
  page,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}icons.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  const list = await icons(page);
  expect(
    list
      .filter(({ plate }) => plate === 0)
      .map(({ action }) => action)
      .sort(),
  ).toEqual(["arrange", "delete", "lock", "moveFront", "orient", "rename", "settings"]);
  await page.screenshot({ path: `${artifacts}icons-default.png` });
  const hovered = await hoverIcon(page, 0, "delete");
  expect(hovered.tooltip).toBe("Remove current plate (if not last one)");
  await expect(page.getByRole("tooltip")).toHaveText("Remove current plate (if not last one)");
  await page.screenshot({ path: `${artifacts}icons-hover.png` });
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: `${artifacts}icons-dark.png` });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(viewport(page)).not.toHaveAttribute("data-plate-icons");
  await page.screenshot({ path: `${artifacts}icons-preview.png` });
});

test("plate icon clicks run the existing page functions and lock shows the lock texture", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}actions.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);

  await hoverIcon(page, 0, "lock");
  await expect(page.getByRole("tooltip")).toHaveText("Lock current plate");
  await clickIcon(page, 0, "lock");
  await expect(page.getByRole("button", { name: "Lock plate 1" })).toHaveAttribute("aria-pressed", "true");
  await expect.poll(async () => (await hoverIcon(page, 0, "lock")).tooltip).toBe("Unlock current plate");
  await page.screenshot({ path: `${artifacts}icons-locked.png` });
  await clickIcon(page, 0, "lock");
  await expect(page.getByRole("button", { name: "Lock plate 1" })).toHaveAttribute("aria-pressed", "false");

  await clickIcon(page, 0, "rename");
  const nameDialog = page.getByRole("dialog", { name: "Edit Plate Name", exact: true });
  await expect(nameDialog).toBeVisible();
  await nameDialog.getByLabel("Plate name").fill("Icon Plate");
  await nameDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(nameDialog).toHaveCount(0);
  await expect(page.getByRole("treeitem", { name: /Plate 1 \(Icon Plate\)/ })).toBeVisible();
  await page.screenshot({ path: `${artifacts}icons-renamed.png` });

  await clickIcon(page, 0, "settings");
  const settings = page.getByRole("dialog", { name: "Plate Settings", exact: true });
  await expect(settings).toBeVisible();
  await settings.locator("header button.close").click();
  await expect(settings).toHaveCount(0);

  await clickIcon(page, 0, "arrange");
  await expect(page.getByTestId("status")).not.toContainText("Arrange failed", { timeout: 60_000 });
  await clickIcon(page, 0, "orient");
  await expect(page.getByTestId("status")).not.toContainText("Orient failed", { timeout: 60_000 });

  // Delete is drawn on a lone plate but only removes when another plate exists.
  await clickIcon(page, 0, "delete");
  await expect(page.getByRole("treeitem", { name: /^Plate 1\b/ })).toBeVisible();
  await page.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(page.getByRole("treeitem", { name: /^Plate 2\b/ })).toBeVisible({ timeout: 60_000 });
  await expect.poll(async () => (await icons(page)).some(({ plate }) => plate === 1)).toBe(true);
  await clickIcon(page, 1, "delete");
  await expect(page.getByRole("treeitem", { name: /^Plate 2\b/ })).toHaveCount(0);
});

test("H2D adds the filament grouping icon and opens the grouping dialog", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}h2d-icons.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Bambu Lab H2D", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "filamentMap")).toBe(true);
  expect(
    (await icons(page))
      .filter(({ plate }) => plate === 0)
      .map(({ action }) => action)
      .sort(),
  ).toEqual(["arrange", "delete", "filamentMap", "lock", "moveFront", "orient", "rename", "settings"]);
  await page.screenshot({ path: `${artifacts}icons-h2d.png` });
  await clickIcon(page, 0, "filamentMap");
  await expect(page.getByRole("dialog", { name: "Filament grouping", exact: true })).toBeVisible();
  await page.screenshot({ path: `${artifacts}icons-filament-map.png` });
});

test("move front puts the clicked plate first and undo restores the old order", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}move-front.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  await expect(page.getByRole("treeitem", { name: /Plate 1 \(Bracket plate\)/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /Plate 2 \(Shim plate\)/ })).toBeVisible();
  await page
    .getByRole("treeitem", { name: /Plate 2 \(Shim plate\)/ })
    .locator(".object-name")
    .click();
  await shownTab(page)
    .getByTestId("view-toolbar")
    .getByRole("button", { name: "Fit camera to scene or selected object." })
    .click();
  await settled(page);
  await clickIcon(page, 1, "moveFront");
  await expect(page.getByRole("treeitem", { name: /Plate 1 \(Shim plate\)/ })).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("treeitem", { name: /Plate 2 \(Bracket plate\)/ })).toBeVisible();
  await page.screenshot({ path: `${artifacts}icons-moved-front.png` });
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("treeitem", { name: /Plate 1 \(Bracket plate\)/ })).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("treeitem", { name: /Plate 2 \(Shim plate\)/ })).toBeVisible();
});

test("hovering the empty bed draws no frames and icon hover draws only when the icon changes", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}hover-frames.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  await settled(page);
  await expect.poll(async () => (await icons(page)).length).toBeGreaterThan(0);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.evaluate(() => {
    const element = document.querySelector('[data-testid="viewport"]')!;
    (window as unknown as { hoverDraws: number }).hoverDraws = 0;
    new MutationObserver(() => {
      if (element.hasAttribute("data-drawing")) (window as unknown as { hoverDraws: number }).hoverDraws += 1;
    }).observe(element, { attributes: true, attributeFilter: ["data-drawing"] });
  });
  const draws = () => page.evaluate(() => (window as unknown as { hoverDraws: number }).hoverDraws);
  await page.mouse.move(box.x + box.width * 0.35, box.y + box.height * 0.75);
  await page.mouse.move(box.x + box.width * 0.36, box.y + box.height * 0.75);
  expect(await draws()).toBe(0);
  const deletePoint = await point(page, 0, "delete");
  await page.mouse.move(deletePoint.x, deletePoint.y);
  await expect.poll(draws).toBe(1);
  await page.mouse.move(deletePoint.x + 1, deletePoint.y + 1);
  expect(await draws()).toBe(1);
  const orientPoint = await point(page, 0, "orient");
  await page.mouse.move(orientPoint.x, orientPoint.y);
  await expect.poll(draws).toBe(2);
});

test("an icon without its texture is invisible instead of a white square", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/files/images/plate_close.svg", async (route) => {
    await gate;
    await route.continue();
  });
  await developerConfig(page);
  const path = `${artifacts}icon-missing.3mf`;
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  const at = await icon(page, 0, "delete");
  const pixel = await pixelAtPoint(page, at.x, at.y);
  expect(
    pixel.every((value) => Math.abs(value - 231) <= 2),
    `icon pixel ${pixel.join(",")}`,
  ).toBe(true);
  release();
});
