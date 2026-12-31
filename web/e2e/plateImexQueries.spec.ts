// The IMEX mode query follows plates only on an IDEX/IQEX printer; other printers compose once.
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { saveProjectFixture } from "./saveProjectFixture";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-imex-queries/`;
type Count = { imexQueries: number };
type Icon = { plate: number; action: string; tooltip: string };

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
      const state = { imexQueries: 0 };
      (window as unknown as { plateImexCount: Count }).plateImexCount = state;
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
      mode: "simple",
      installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
      developerMode: true,
    },
  );
}
const count = (page: Page) =>
  page.evaluate(() => (window as unknown as { plateImexCount: Count }).plateImexCount.imexQueries);
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];

async function open(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function toggleLock(page: Page) {
  const lock = page.getByRole("button", { name: "Lock plate 1", exact: true });
  const pressed = await lock.getAttribute("aria-pressed");
  await lock.click();
  await expect(lock).toHaveAttribute("aria-pressed", pressed === "true" ? "false" : "true");
}

test("a non-IDEX printer does not compose presets again on scene changes; IDEX does", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const p1s = `${artifacts}p1s.3mf`;
  writeFileSync(p1s, saveProjectFixture());
  await open(page, p1s);
  await expect.poll(() => count(page)).toBeGreaterThan(0);
  await page.waitForTimeout(300);
  const x1cBefore = await count(page);
  await toggleLock(page);
  await toggleLock(page);
  await toggleLock(page);
  await page.waitForTimeout(500);
  const x1cAfter = await count(page);
  expect(x1cAfter, `X1C queries before ${x1cBefore} after ${x1cAfter}`).toBe(x1cBefore);

  const idex = await page.context().newPage();
  await developerConfig(idex);
  await open(idex, `${root}tests/parity/imex-plate-routing/window-single-primary.3mf`);
  await expect.poll(async () => (await icons(idex)).some(({ action }) => action === "imexMode")).toBe(true);
  await idex.waitForTimeout(300);
  const idexBefore = await count(idex);
  await toggleLock(idex);
  await expect.poll(() => count(idex), { timeout: 5_000 }).toBeGreaterThan(idexBefore);
});
