// Per-head filament picker: temporary right-click menu entry, rows, chosen mark, save/undo/reopen.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-modes/`;
const source = `${root}tests/parity/imex-plate-routing/window-single-copy.3mf`;
type Icon = { plate: number; action: string; x: number; y: number; tooltip: string };

function twoLaneProject(path: string) {
  const entries = unzipSync(readFileSync(source));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  settings.physical_extruder_map = ["0", "0"];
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
      mode: "advanced",
      installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
      developerMode: true,
    },
  );
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];
async function openProject(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).toBeVisible();
}
async function openFilaments(page: Page) {
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "imexMode")).toBe(true);
  const item = (await icons(page)).find(({ plate, action }) => plate === 0 && action === "imexMode")!;
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + item.x, box.y + item.y, { button: "right" });
  const menu = page.getByRole("menu", { name: "IDEX/IQEX mode", exact: true });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Filaments per head…", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filaments per head", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("per-head filament map opens from the mode menu, marks the routed filament and saves", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const input = `${artifacts}two-lane-copy.3mf`;
  twoLaneProject(input);
  await developerConfig(page);
  await openProject(page, input);
  const dialog = await openFilaments(page);
  await expect(dialog.getByRole("group", { name: "T1", exact: true })).toBeVisible();
  const first = dialog.getByRole("radio", { name: "T1 filament 1", exact: true });
  const second = dialog.getByRole("radio", { name: "T1 filament 2", exact: true });
  await expect(first).toHaveAttribute("aria-checked", "true");
  await expect(second).toHaveAttribute("aria-checked", "false");
  await page.screenshot({ path: `${artifacts}head-filaments-default.png` });

  await second.click();
  await expect(second).toHaveAttribute("aria-checked", "true");
  await expect(first).toHaveAttribute("aria-checked", "false");
  await expect(page.locator(".titlebar-title")).toHaveText("*two-lane-copy.3mf - Ares");
  await page.screenshot({ path: `${artifacts}head-filaments-second.png` });

  const saved = `${artifacts}head-filaments-saved.3mf`;
  await downloadProjectFile(page, saved);
  const entries = unzipSync(readFileSync(saved));
  const model = strFromU8(entries["Metadata/model_settings.config"]);
  expect(model).toContain('<metadata key="imex_parallel_mode" value="copy"');
  expect(model).toContain('<metadata key="imex_head_filament_map" value="0:2"');

  const afterSave = await openFilaments(page);
  const undoneFirst = afterSave.getByRole("radio", { name: "T1 filament 1", exact: true });
  const undoneSecond = afterSave.getByRole("radio", { name: "T1 filament 2", exact: true });
  await expect(undoneSecond).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Control+z");
  await expect(undoneFirst).toHaveAttribute("aria-checked", "true");
  await expect(undoneSecond).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Control+Shift+z");
  await expect(undoneSecond).toHaveAttribute("aria-checked", "true");

  const reopened = await context.newPage();
  await developerConfig(reopened);
  await openProject(reopened, saved);
  const reopenedDialog = await openFilaments(reopened);
  await expect(reopenedDialog.getByRole("radio", { name: "T1 filament 2", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await reopenedDialog.getByRole("radio", { name: "T1 filament 1", exact: true }).click();
  await expect(reopenedDialog.getByRole("radio", { name: "T1 filament 1", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  const reset = `${artifacts}head-filaments-reset.3mf`;
  await downloadProjectFile(reopened, reset);
  const resetModel = strFromU8(unzipSync(readFileSync(reset))["Metadata/model_settings.config"]);
  expect(resetModel).not.toContain("imex_head_filament_map");
});
