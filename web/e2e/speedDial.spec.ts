import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { expect, type Page } from "@playwright/test";
import { seedFirstRun, test } from "./failureDiagnostics";
import { SPEED_DIAL_CATALOG } from "../app/src/speedDial/catalog";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/speed-dial/", import.meta.url));

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

const dialog = (page: Page) => page.getByTestId("speed-dial");
const input = (page: Page) => page.getByTestId("speed-dial-input");
const rows = (page: Page) => page.getByTestId("speed-dial-row");

async function openSpace(page: Page) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press("Space");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toBeFocused();
}

async function closeSpace(page: Page) {
  if (await dialog(page).count()) {
    await input(page).fill("");
    await page.keyboard.press("Escape");
  }
  await expect(dialog(page)).toHaveCount(0);
}

async function referencePayload() {
  const pool = SPEED_DIAL_CATALOG.map((action) => ({
    ...action,
    source: "OrcaSlicer",
    kind: "command" as const,
    mode: "simple",
  })).sort((a, b) => {
    if (a.title !== b.title) return a.title < b.title ? -1 : 1;
    if (a.source !== b.source) return a.source < b.source ? -1 : 1;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
  return {
    command: "list_actions",
    actions: pool.map((action) => ({
      id: action.id,
      title: action.title,
      source: action.source,
      group: action.group,
      kind: action.kind,
      input: action.input ?? "",
      icon: action.icon,
      mode: action.mode,
      desc: action.desc ?? "",
      wiki: false,
    })),
    favourites: [],
    recent: [],
    user_mode: "simple",
    tooltip_expanded: true,
  };
}

async function openReference(page: Page, query = "") {
  const payload = await referencePayload();
  await page.addInitScript((data) => {
    const host = window as unknown as { wx?: { postMessage: (text: string) => void } };
    host.wx = {
      postMessage(text: string) {
        const message = JSON.parse(text) as { command?: string };
        if (message.command === "request_actions") {
          (window as unknown as { HandleStudio: (value: unknown) => void }).HandleStudio(data);
        }
      },
    };
  }, payload);
  const url = pathToFileURL(
    fileURLToPath(new URL("../../OrcaSlicer/resources/web/dialog/SpeedDial/index.html", import.meta.url)),
  ).href;
  await page.setViewportSize({ width: 540, height: 700 });
  await page.goto(url);
  await expect(page.locator(".row").first()).toBeVisible();
  await page.addStyleTag({
    content:
      ":root{--orca-bg:#fff;--orca-fg:#181b20;--orca-muted:#5d646e;--orca-border:#e0e2e6;--orca-accent:#087e73;--orca-font:Arial,sans-serif}",
  });
  if (query) await page.locator("#q").fill(query);
  return page.locator(".launcher");
}

const rowTexts = (page: Page, selector: string) =>
  page
    .locator(selector)
    .evaluateAll((elements) =>
      elements.map((element) => (element as HTMLElement).innerText.replace(/\s+/g, " ").trim()),
    );

test("Space opens the Speed Dial on Prepare and Preview, runs a command, clears and closes", async ({ page }) => {
  await ready(page);
  await openSpace(page);
  await expect(rows(page).first()).toContainText("Cone");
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
  const reference = await browser.newPage({
    viewport: { width: 540, height: 700 },
    userAgent: "Mozilla/5.0 BBL-Slicer",
  });
  const app = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  await seedFirstRun(app);
  const result: Record<string, unknown> = {};

  for (const [state, query] of [
    ["empty", ""],
    ["typed", "export"],
  ] as const) {
    const launcher = await openReference(reference, query);
    const referenceRows = await rowTexts(reference, ".row");
    const referenceBox = (await launcher.boundingBox())!;
    await launcher.screenshot({ path: `${artifacts}original-${state}.png` });

    await ready(app);
    if ((await app.locator("html").getAttribute("data-theme")) === "dark") {
      await app.getByRole("button", { name: "Light theme", exact: true }).click();
    }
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
