// IDEX/IQEX plate mode icon, tooltip, badge, click cycle/right-click menu and save/reopen.
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { saveProjectFixture } from "./saveProjectFixture";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-modes/`;
const fixture = (path: string) => `${root}tests/parity/${path}`;
const IDEX_SINGLE = fixture("imex-plate-routing/window-single-primary.3mf");
const IDEX_PROCESS = fixture("imex-plate-routing/process-copy.3mf");
const IDEX_CONFLICT = fixture("imex-plate-routing/idex-primary-two-colours-standard.3mf");
const WARNING =
  "Warning: this plate uses a parallel IDEX/IQEX mode with multi-material objects. Proceed with caution — verify your G-code handles this combination correctly.";
type Icon = { plate: number; action: string; id: number; x: number; y: number; tooltip: string };

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      mode: "advanced",
      installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
      developerMode: true,
    },
  );
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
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
async function clickIcon(page: Page, plate: number, action: string, button: "left" | "right" = "left") {
  const at = await point(page, plate, action);
  await page.mouse.click(at.x, at.y, { button });
  return at.item;
}
async function hoverIcon(page: Page, plate: number, action: string) {
  const at = await point(page, plate, action);
  await page.mouse.move(at.x, at.y);
  return at.item;
}
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}

test("plate mode icon shows only on IDEX, cycles modes, menus, badges, undo and save/reopen", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const p1s = `${artifacts}p1s.3mf`;
  writeFileSync(p1s, saveProjectFixture());
  await openProject(page, p1s);
  await expect.poll(async () => (await icons(page)).length).toBeGreaterThan(0);
  expect((await icons(page)).some(({ action }) => action === "imexMode")).toBe(false);
  await expect(page.getByRole("tooltip")).toHaveCount(0);

  const idex = await context.newPage();
  await developerConfig(idex);
  await openProject(idex, IDEX_SINGLE);
  await expect(idex.locator(".titlebar-title")).toHaveText("window-single-primary.3mf - Ares");
  const actionList = (await icons(idex)).filter(({ plate }) => plate === 0);
  expect(actionList.map(({ action }) => action).sort()).toEqual([
    "arrange",
    "delete",
    "imexMode",
    "lock",
    "moveFront",
    "orient",
    "rename",
    "settings",
  ]);
  const imex = await icon(idex, 0, "imexMode");
  expect(imex.id).toBe(9);
  const moveFront = await icon(idex, 0, "moveFront");
  expect(imex.y).toBeGreaterThan(moveFront.y);
  const plain = await hoverIcon(idex, 0, "imexMode");
  expect(plain.tooltip).toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");
  await expect(idex.getByRole("tooltip")).toHaveText(
    "IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)",
  );

  await clickIcon(idex, 0, "imexMode");
  await expect
    .poll(async () => (await hoverIcon(idex, 0, "imexMode")).tooltip)
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");
  await expect(idex.locator(".titlebar-title")).toHaveText("*window-single-primary.3mf - Ares");
  await idex.keyboard.press("Control+z");
  await expect
    .poll(async () => (await hoverIcon(idex, 0, "imexMode")).tooltip)
    .toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");
  await expect(idex.locator(".titlebar-title")).toHaveText("window-single-primary.3mf - Ares");

  await clickIcon(idex, 0, "imexMode");
  await expect
    .poll(async () => (await icons(idex)).find(({ action }) => action === "imexMode")?.tooltip)
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");
  await clickIcon(idex, 0, "imexMode");
  await expect
    .poll(async () => (await icons(idex)).find(({ action }) => action === "imexMode")?.tooltip)
    .toBe("IDEX/IQEX mode: mirror (left-click to cycle, right-click for menu)");
  await clickIcon(idex, 0, "imexMode");
  await expect
    .poll(async () => (await icons(idex)).find(({ action }) => action === "imexMode")?.tooltip)
    .toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");

  await idex.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(idex.getByRole("treeitem", { name: /^Plate 2\b/ })).toBeVisible({ timeout: 60_000 });
  await expect
    .poll(async () => (await icons(idex)).some(({ plate, action }) => plate === 1 && action === "imexMode"))
    .toBe(true);
  await clickIcon(idex, 1, "imexMode", "right");
  const menu = idex.getByRole("menu", { name: "IDEX/IQEX mode", exact: true });
  await expect(menu).toBeVisible();
  await expect(idex.getByRole("menu", { name: "Default menu", exact: true })).toHaveCount(0);
  await expect(idex.getByRole("menu", { name: "Plate menu", exact: true })).toHaveCount(0);
  await expect(idex.getByRole("treeitem", { name: /^Plate 2\b/ })).toHaveAttribute("aria-selected", "true");
  await expect(menu.getByRole("menuitemradio", { name: "Primary", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await menu.getByRole("menuitemradio", { name: "mirror", exact: true }).click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => (await hoverIcon(idex, 1, "imexMode")).tooltip)
    .toBe("IDEX/IQEX mode: mirror (left-click to cycle, right-click for menu)");
  await idex.keyboard.press("Control+z");
  await expect
    .poll(async () => (await hoverIcon(idex, 1, "imexMode")).tooltip)
    .toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");
  await expect(idex.getByRole("treeitem", { name: /^Plate 2\b/ })).toBeVisible();

  await clickIcon(idex, 0, "imexMode");
  await clickIcon(idex, 0, "imexMode");
  await expect
    .poll(async () => (await icons(idex)).find(({ plate, action }) => plate === 0 && action === "imexMode")?.tooltip)
    .toBe("IDEX/IQEX mode: mirror (left-click to cycle, right-click for menu)");
  const saved = `${artifacts}saved-modes.3mf`;
  await downloadProjectFile(idex, saved);
  const reopened = await context.newPage();
  await developerConfig(reopened);
  await openProject(reopened, saved);
  await expect
    .poll(async () => (await hoverIcon(reopened, 0, "imexMode")).tooltip)
    .toBe("IDEX/IQEX mode: mirror (left-click to cycle, right-click for menu)");
});

test("plate mode tooltip names the process preset and the badge adds the warning after an empty line", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openProject(page, IDEX_PROCESS);
  const at = await point(page, 0, "imexMode");
  await page.mouse.move(at.x, at.y);
  const processTip = "IDEX/IQEX mode: Primary (process preset: copy) (left-click to cycle, right-click for menu)";
  await expect(page.getByRole("tooltip")).toHaveText(processTip);
  expect((await icons(page)).find(({ plate, action }) => plate === 0 && action === "imexMode")?.tooltip).toBe(
    processTip,
  );
  await page.screenshot({ path: `${artifacts}icon-process-tooltip.png` });

  const conflict = await context.newPage();
  await developerConfig(conflict);
  await openProject(conflict, IDEX_CONFLICT);
  const initial = await hoverIcon(conflict, 0, "imexMode");
  expect(initial.tooltip).toBe("IDEX/IQEX mode: Primary (left-click to cycle, right-click for menu)");
  await conflict.mouse.move(0, 0);
  await conflict.screenshot({ path: `${artifacts}icon-no-badge.png` });
  await clickIcon(conflict, 0, "imexMode");
  const badged = await hoverIcon(conflict, 0, "imexMode");
  const base = "IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)";
  expect(badged.tooltip).toBe(`${base}\n\n${WARNING}`);
  await expect(conflict.getByRole("tooltip")).toContainText("Warning: this plate uses a parallel IDEX/IQEX mode");
  expect(await conflict.getByRole("tooltip").textContent()).toBe(`${base}\n\n${WARNING}`);
  await conflict.screenshot({ path: `${artifacts}icon-badge.png` });
});
