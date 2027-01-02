import { mkdirSync, writeFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { seedFirstRun, test } from "./failureDiagnostics";
import {
  artifacts,
  closeSpace,
  dialog,
  input,
  openReference,
  openSpace,
  ready,
  rowTexts,
  rows,
  speedDialProbe,
} from "./speedDialSupport";

test("Space opens the Speed Dial on Prepare and Preview, runs a command, clears and closes", async ({ page }) => {
  await ready(page);
  await openSpace(page);
  await expect(rows(page).first()).toContainText("3DBenchy");
  await input(page).fill("Preferences");
  await expect(page.getByTestId("speed-dial-count")).toHaveText("Matching actions: 1");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText("Preferences");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(preferences).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);

  // Ghost completion accepts with Tab, then Escape clears and the next Escape closes.
  await openSpace(page);
  await input(page).fill("Prefere");
  await expect(page.locator(".sd-ghost-suffix")).toHaveText("nces");
  await page.keyboard.press("Tab");
  await expect(input(page)).toHaveValue("Preferences");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toHaveValue("");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);

  // Clear button and keyboard arrows.
  await openSpace(page);
  await input(page).fill("export");
  await page.getByTestId("speed-dial-clear").click();
  await expect(input(page)).toHaveValue("");
  await expect(input(page)).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowUp");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await closeSpace(page);

  // Help menu entry opens the same launcher.
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Open Speed Dial" }).click();
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toBeFocused();
  await closeSpace(page);

  // Preview also opens with Space.
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview/);
  await openSpace(page);
  await closeSpace(page);
});

test("focused text, number, button and open dialog keep Space away from the Speed Dial", async ({ page }) => {
  await ready(page);

  // A text field: Ctrl+F opens settings search with its input focused.
  await page.keyboard.press("Control+f");
  const search = page.getByTestId("settings-search-input");
  await expect(search).toBeFocused();
  await page.keyboard.press("Space");
  await expect(dialog(page)).toHaveCount(0);
  await expect(search).toHaveValue(" ");
  await page.keyboard.press("Escape");

  // A number field in Preferences, and the open dialog itself.
  await page.keyboard.press("Control+p");
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(preferences).toBeVisible();
  await expect(preferences).toHaveAttribute("open", "");
  const number = preferences.getByRole("spinbutton", { name: "STEP importing: linear deflection" });
  await number.focus();
  await expect(number).toBeFocused();
  await page.keyboard.press("Space");
  await expect(dialog(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);

  // A focused button keeps Space (here the Help button opens its own menu).
  const help = page.getByRole("button", { name: "Help", exact: true });
  await help.focus();
  await page.keyboard.press("Space");
  await expect(page.getByRole("menu", { name: "Help" })).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  await page.keyboard.press("Escape");

  // Another open dialog: Keyboard Shortcuts.
  await page.keyboard.press("?");
  const shortcuts = page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true });
  await expect(shortcuts).toBeVisible();
  await expect(shortcuts).toHaveAttribute("open", "");
  await page.keyboard.press("Space");
  await expect(dialog(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(shortcuts).toHaveCount(0);
});

test("reference page and Ares page show the same rows, order, texts and heights", async ({ browser }) => {
  mkdirSync(artifacts, { recursive: true });
  const app = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  await seedFirstRun(app);
  await app.goto("/?probes=1");
  await expect(app.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  if ((await app.locator("html").getAttribute("data-theme")) === "dark") {
    await app.getByRole("button", { name: "Light theme", exact: true }).click();
  }
  await openSpace(app);
  await expect(dialog(app)).toHaveAttribute("data-settings-ready", "true");
  const probe = await speedDialProbe(app);
  await closeSpace(app);
  const reference = await browser.newPage({
    viewport: { width: 540, height: 700 },
    userAgent: "Mozilla/5.0 BBL-Slicer",
  });
  const result: Record<string, unknown> = {};

  for (const [state, query] of [
    ["empty", ""],
    ["typed", "export"],
  ] as const) {
    const launcher = await openReference(reference, query, {
      pool: probe.actions,
      favourites: probe.favourites,
      recent: probe.recent,
      userMode: probe.userMode,
      tooltipExpanded: probe.tooltipExpanded,
    });
    const referenceRows = await rowTexts(reference, ".row");
    const referenceBox = (await launcher.boundingBox())!;
    await launcher.screenshot({ path: `${artifacts}original-${state}.png` });

    await openSpace(app);
    if (query) await input(app).fill(query);
    const appRows = await rowTexts(app, '[data-testid="speed-dial-row"]');
    const appBox = (await dialog(app).boundingBox())!;
    await dialog(app).screenshot({ path: `${artifacts}ares-${state}.png` });

    expect(appRows, `${state}: row texts in order`).toEqual(referenceRows);
    expect(appBox.width, `${state}: width`).toBe(referenceBox.width);
    const referenceHeight = await reference
      .locator(".row")
      .first()
      .evaluate((element) => element.getBoundingClientRect().height);
    const appHeight = await rows(app)
      .first()
      .evaluate((element) => element.getBoundingClientRect().height);
    expect(appHeight).toBe(referenceHeight);
    result[state] = {
      referenceBox,
      appBox,
      referenceRowHeight: referenceHeight,
      appRowHeight: appHeight,
      rowCount: appRows.length,
    };
    await closeSpace(app);
  }
  writeFileSync(`${artifacts}result.json`, `${JSON.stringify(result, null, 2)}\n`);
  await reference.close();
  await app.close();
});

test("phone width: the Help menu opens the Speed Dial with 44px rows and unchanged zoom", async ({ page }) => {
  await ready(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Open Speed Dial" }).click();
  await expect(dialog(page)).toBeVisible();
  expect(await input(page).evaluate((element) => getComputedStyle(element).fontSize)).toBe("16px");
  const row = await rows(page).first().boundingBox();
  expect(row?.height).toBeGreaterThanOrEqual(44);
  const box = (await dialog(page).boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});
