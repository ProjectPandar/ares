import { mkdirSync, writeFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { seedFirstRun, test } from "./failureDiagnostics";
import { SPEED_DIAL_CATALOG } from "../app/src/speedDial/catalog";
import {
  artifacts,
  closeSpace,
  dialog,
  input,
  openReference,
  openSpace,
  patchSpeedDial,
  ready,
  rowTexts,
  rows,
  runLauncherCommand,
  speedDialProbe,
  storedSpeedDial,
} from "./speedDialSupport";

test("favourites pin, unpin, reorder, full flash, Alt+digit and ares.config persistence", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await openSpace(page);
  await input(page).fill("Preferences");
  await page.keyboard.press("Control+b");
  await expect(page.getByTestId("speed-dial-favourite")).toHaveCount(1);
  await expect(page.getByTestId("speed-dial-favourite")).toHaveAttribute("data-id", "open_preferences");
  expect(await storedSpeedDial(page)).toMatchObject({
    enabled: true,
    recentCount: 5,
    favourites: ["open_preferences"],
    tooltipExpanded: true,
  });
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);

  await page.reload();
  await ready(page);
  await openSpace(page);
  await expect(page.getByTestId("speed-dial-favourite")).toHaveCount(1);
  await page.keyboard.press("Alt+1");
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(preferences).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);
  const afterRun = (await storedSpeedDial(page)) as { stats: Record<string, { count: number; last: number }> };
  expect(afterRun.stats.open_preferences?.count).toBe(1);
  expect(afterRun.stats.open_preferences?.last).toBeGreaterThan(0);

  // The row pin button pins; the tile context menu reorders and unpins.
  await openSpace(page);
  await input(page).fill("Mode: Advanced");
  await page.locator('[data-testid="speed-dial-row"][data-id="mode_advanced"] [data-testid="speed-dial-pin"]').click();
  await expect(page.getByTestId("speed-dial-favourite")).toHaveCount(2);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await openSpace(page);
  await page.getByTestId("speed-dial-favourite").nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Favorite" });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: "Move right" })).toBeDisabled();
  await menu.getByRole("menuitem", { name: "Move left" }).click();
  await expect(menu).toHaveCount(0);
  expect((await storedSpeedDial(page))?.favourites).toEqual(["mode_advanced", "open_preferences"]);
  await page.getByTestId("speed-dial-favourite").nth(0).click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Unpin" }).click();
  await expect(menu).toHaveCount(0);
  expect((await storedSpeedDial(page))?.favourites).toEqual(["open_preferences"]);
  await input(page).fill("Preferences");
  await page.keyboard.press("Control+b");
  await expect(page.getByTestId("speed-dial-favourite")).toHaveCount(0);
  expect((await storedSpeedDial(page))?.favourites).toEqual([]);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  // Full bar: the eleventh pin flashes the original hint and leaves ten stored.
  await patchSpeedDial(page, { favourites: SPEED_DIAL_CATALOG.slice(0, 10).map((entry) => entry.id) });
  await page.reload();
  await ready(page);
  await openSpace(page);
  await input(page).fill("About OrcaSlicer");
  await page.locator('[data-testid="speed-dial-row"][data-id="help_about"] [data-testid="speed-dial-pin"]').click();
  await expect(page.getByTestId("speed-dial-flash")).toHaveText("Favorites are full (10 max)");
  const stored = await storedSpeedDial(page);
  expect(Array.isArray(stored?.favourites)).toBe(true);
  expect((stored!.favourites as string[]).length).toBe(10);
  await closeSpace(page);
});

test("recents, frequency order, detail fold, recent count and the keyboard switch persist", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await runLauncherCommand(page, "Mode: Advanced");
  await page.waitForTimeout(1100);
  await runLauncherCommand(page, "Preferences");
  await page.keyboard.press("Escape");
  await openSpace(page);
  await expect(dialog(page)).toHaveAttribute("data-settings-ready", "true");
  await expect(page.locator(".sd-section").first()).toHaveText("Recent");
  await expect(rows(page).nth(0)).toHaveAttribute("data-id", "open_preferences");
  await expect(rows(page).nth(1)).toHaveAttribute("data-id", "mode_advanced");
  await input(page).fill("Preferences");
  await expect(page.getByTestId("speed-dial-detail")).toBeVisible();
  await expect(page.getByTestId("speed-dial-detail")).toContainText("Open the Preferences dialog.");
  await page.getByRole("button", { name: "Hide details" }).click();
  await expect(page.getByTestId("speed-dial-detail")).not.toContainText("Open the Preferences dialog.");
  expect((await storedSpeedDial(page))?.tooltipExpanded).toBe(false);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  await page.reload();
  await ready(page);
  await openSpace(page);
  await input(page).fill("Preferences");
  await expect(page.getByTestId("speed-dial-detail")).toBeVisible();
  await expect(page.getByTestId("speed-dial-detail")).not.toContainText("Open the Preferences dialog.");
  await page.getByRole("button", { name: "Show details" }).click();
  await expect(page.getByTestId("speed-dial-detail")).toContainText("Open the Preferences dialog.");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  // recentCount is read from the same section: one recent leaves Mode: Advanced in its group.
  await patchSpeedDial(page, { recentCount: 1 });
  await page.reload();
  await ready(page);
  await openSpace(page);
  await expect(rows(page).nth(0)).toHaveAttribute("data-id", "open_preferences");
  await expect(rows(page).nth(1)).toHaveAttribute("data-id", "add_primitive_cone");
  await closeSpace(page);

  // Frequency order with the 30-day half-life: Mode: Expert outranks Mode: Simple in the Mode group.
  const now = Math.floor(Date.now() / 1000);
  await patchSpeedDial(page, {
    recentCount: 0,
    stats: { mode_expert: { count: 4, last: now }, mode_simple: { count: 1, last: now - 60 * 86400 } },
  });
  await page.reload();
  await ready(page);
  await openSpace(page);
  await expect(dialog(page)).toHaveAttribute("data-settings-ready", "true");
  await page.getByTestId("speed-dial-list").evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  const modeRows = page.locator('[data-testid="speed-dial-row"][data-id^="mode_"]');
  await expect(modeRows).toHaveCount(3);
  await expect(modeRows.nth(0)).toHaveAttribute("data-id", "mode_expert");
  await expect(modeRows.nth(1)).toHaveAttribute("data-id", "mode_simple");
  await expect(modeRows.nth(2)).toHaveAttribute("data-id", "mode_advanced");
  await closeSpace(page);

  // The keyboard switch is read; the menu entry still opens when it is off.
  await patchSpeedDial(page, { enabled: false });
  await page.reload();
  await ready(page);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press("Space");
  await expect(dialog(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Open Speed Dial" }).click();
  await expect(dialog(page)).toBeVisible();
  await closeSpace(page);
});

test("reference page and Ares show the same favourites and recent state", async ({ browser }) => {
  mkdirSync(artifacts, { recursive: true });
  const now = Math.floor(Date.now() / 1000);
  const favourites = ["open_preferences", "mode_advanced"];
  const app = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  await seedFirstRun(app);
  await app.addInitScript(
    (data) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!) as Record<string, unknown>;
      config.speedDial = {
        enabled: true,
        recentCount: 5,
        favourites: data.favourites,
        stats: data.stats,
        tooltipExpanded: data.tooltipExpanded,
      };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      favourites,
      stats: { open_preferences: { count: 1, last: now }, mode_advanced: { count: 1, last: now - 60 } },
      tooltipExpanded: false,
    },
  );
  await app.goto("/?probes=1");
  await expect(app.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  if ((await app.locator("html").getAttribute("data-theme")) === "dark") {
    await app.getByRole("button", { name: "Light theme", exact: true }).click();
  }
  await openSpace(app);
  await expect(dialog(app)).toHaveAttribute("data-settings-ready", "true");
  const probe = await speedDialProbe(app);
  const reference = await browser.newPage({
    viewport: { width: 540, height: 700 },
    userAgent: "Mozilla/5.0 BBL-Slicer",
  });
  const launcher = await openReference(reference, "", {
    pool: probe.actions,
    favourites: probe.favourites,
    recent: probe.recent,
    userMode: probe.userMode,
    tooltipExpanded: probe.tooltipExpanded,
  });
  const referenceRows = await rowTexts(reference, ".row");
  const referenceBox = (await launcher.boundingBox())!;
  await launcher.screenshot({ path: `${artifacts}original-s2.png` });
  const appRows = await rowTexts(app, '[data-testid="speed-dial-row"]');
  const appBox = (await dialog(app).boundingBox())!;
  await dialog(app).screenshot({ path: `${artifacts}ares-s2.png` });
  expect(appRows).toEqual(referenceRows);
  expect(appBox.width).toBe(referenceBox.width);
  expect(await app.getByTestId("speed-dial-favourite").count()).toBe(2);
  writeFileSync(
    `${artifacts}s2-result.json`,
    `${JSON.stringify({ referenceBox, appBox, rowCount: appRows.length }, null, 2)}\n`,
  );
  await closeSpace(app);
  await reference.close();
  await app.close();
});
