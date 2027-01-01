// IDEX/IQEX pre-slice warnings (`Plater.cpp:13650-13880`).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/imex-warnings/`;
const source = `${root}tests/parity/imex-plate-routing/window-single-primary.3mf`;
const TITLE = "IDEX/IQEX Parallel Mode Warning";
const BED_CONFLICT =
  "Bed temperature conflict: T1 (PLA) sets the bed to 55℃ — T2 (ABS) requires 90℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.";
const TYPE_MISMATCH =
  "Filament type mismatch: T1 uses PLA and T2 uses ABS. These materials have incompatible requirements and are not designed to print together.";
type Icon = { plate: number; action: string; x: number; y: number; tooltip?: string };

function warningFixture(name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const project = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  project.filament_type = ["PLA", "ABS"];
  project.hot_plate_temp = ["55", "90"];
  project.hot_plate_temp_initial_layer = ["55", "90"];
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(project));
  for (const [index, type] of ["PLA", "ABS"].entries()) {
    const key = `Metadata/filament_settings_${index + 1}.config`;
    if (!entries[key]) continue;
    const filament = JSON.parse(strFromU8(entries[key])) as Record<string, unknown>;
    filament.filament_type = [type];
    filament.hot_plate_temp = [index === 0 ? "55" : "90"];
    filament.hot_plate_temp_initial_layer = [index === 0 ? "55" : "90"];
    entries[key] = strToU8(JSON.stringify(filament));
  }
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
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
      installedPrinters: {
        BBL: { "Bambu Lab P1S": ["0.4"], "Bambu Lab X1 Carbon": ["0.4"] },
        Vivedino: { "Xplorer IDEX": ["0.4"], "Xplorer IQEX": ["0.4"] },
      },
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
async function clickMode(page: Page, plate: number, menu: "copy" | "mirror" | null) {
  await expect
    .poll(async () => (await icons(page)).some((item) => item.plate === plate && item.action === "imexMode"))
    .toBe(true);
  const item = (await icons(page)).find((entry) => entry.plate === plate && entry.action === "imexMode")!;
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  if (menu === null) {
    await page.mouse.click(box.x + item.x, box.y + item.y);
    return;
  }
  await page.mouse.click(box.x + item.x, box.y + item.y, { button: "right" });
  const popup = page.getByRole("menu", { name: "IDEX/IQEX mode", exact: true });
  await expect(popup).toBeVisible();
  await popup.getByRole("menuitemradio", { name: menu, exact: true }).click();
  await expect(popup).toHaveCount(0);
}
const tooltip = async (page: Page, plate: number) =>
  (await icons(page)).find((entry) => entry.plate === plate && entry.action === "imexMode")?.tooltip;

test("Slice plate warns once, No returns to Prepare, Yes slices and the checkbox keeps the printer switch off", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await developerConfig(page);
  await openProject(page, warningFixture("pla-abs.3mf"));
  await clickMode(page, 0, null);
  await expect
    .poll(async () => await tooltip(page, 0))
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");

  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  let dialog = page.getByRole("dialog", { name: TITLE, exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(dialog).toContainText("Plate 1 has IDEX/IQEX parallel mode active with the following concerns:");
  await expect(dialog).toContainText(BED_CONFLICT);
  await expect(dialog).toContainText(TYPE_MISMATCH);
  await expect(dialog).toContainText("Continue slicing?");
  const checkbox = dialog.getByRole("checkbox", { name: "Don't show these warnings again", exact: true });
  await expect(checkbox).not.toBeChecked();
  await expect(dialog.getByRole("button", { name: "Yes", exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");

  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  dialog = page.getByRole("dialog", { name: TITLE, exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await dialog.getByRole("checkbox", { name: "Don't show these warnings again", exact: true }).check();
  await dialog.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByRole("dialog", { name: TITLE, exact: true })).toHaveCount(0);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(settings).toBeVisible();
  await settings.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  await expect(settings.getByRole("checkbox", { name: "Pre-slice warnings", exact: true })).not.toBeChecked();
});

test("Slice all puts all warned plates in one question with Plate 1 and Plate 2", async ({ page }) => {
  test.setTimeout(300_000);
  await developerConfig(page);
  await openProject(page, warningFixture("pla-abs-two.3mf"));
  await clickMode(page, 0, null);
  await expect
    .poll(async () => await tooltip(page, 0))
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Duplicate Current Plate", exact: true }).click();
  await expect(page.getByRole("treeitem", { name: /^Plate 2\b/ })).toBeVisible({ timeout: 60_000 });
  await clickMode(page, 1, "copy");
  await expect
    .poll(async () => await tooltip(page, 1))
    .toBe("IDEX/IQEX mode: copy (left-click to cycle, right-click for menu)");

  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slicing options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Slice all", exact: true }).click();
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: TITLE, exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(dialog).toContainText("The following IDEX/IQEX parallel mode concerns were detected:");
  const text = await dialog.innerText();
  expect(text).toContain("Plate 1:");
  expect(text).toContain("Plate 2:");
  expect(text.match(/Filament type mismatch/g)).toHaveLength(2);
  expect(text.match(/Bed temperature conflict/g)).toHaveLength(2);
  await dialog.getByRole("checkbox", { name: "Don't show these warnings again", exact: true }).check();
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(settings).toBeVisible();
  await settings.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  await expect(settings.getByRole("checkbox", { name: "Pre-slice warnings", exact: true })).not.toBeChecked();
});

test("Slice plate and Ctrl+R open Preview while the slice reply is still held", async ({ page }) => {
  test.setTimeout(300_000);
  await developerConfig(page);
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await openProject(page, source);
  const nav = page.getByRole("navigation");
  await holdReplies(page);
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect.poll(() => heldReplies(page)).toBeGreaterThan(0);
  await expect(page.getByTestId("status")).toContainText("Slicing", { timeout: 30_000 });
  await releaseReplies(page);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await holdReplies(page);
  await page.keyboard.press("Control+r");
  await expect(page).toHaveURL(/#\/preview$/);
  await expect.poll(() => heldReplies(page)).toBeGreaterThan(0);
  await releaseReplies(page);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
});

test("an X1C slice asks no plateImexModes query when the page already knows it is not IDEX/IQEX", async ({ page }) => {
  test.setTimeout(300_000);
  await developerConfig(page);
  await page.addInitScript(() => {
    const state = { queries: 0 };
    (window as unknown as { imexSliceCount: typeof state }).imexSliceCount = state;
    const post = Worker.prototype.postMessage as (
      this: Worker,
      message: unknown,
      options?: Transferable[] | StructuredSerializeOptions,
    ) => void;
    Worker.prototype.postMessage = function (
      this: Worker,
      message: unknown,
      options?: Transferable[] | StructuredSerializeOptions,
    ) {
      if ((message as { kind?: string } | null)?.kind === "platerPlateImexModes") state.queries += 1;
      post.call(this, message, options);
    } as typeof Worker.prototype.postMessage;
  });
  await openProject(page, `${root}tests/parity/mixed-filament-runtime/physical-control.3mf`);
  const count = () =>
    page.evaluate(() => (window as unknown as { imexSliceCount: { queries: number } }).imexSliceCount.queries);
  await expect.poll(count).toBeGreaterThan(0);
  await page.waitForTimeout(500);
  const before = await count();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  expect(await count(), "plateImexModes requests during an X1C slice").toBe(before);
});
