import { fileURLToPath, pathToFileURL } from "node:url";
import { expect, type Page } from "@playwright/test";
import { SPEED_DIAL_CATALOG, type SpeedDialCatalogEntry } from "../app/src/speedDial/catalog";

export const artifacts = fileURLToPath(new URL("../../target/web-e2e/speed-dial/", import.meta.url));

export async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

export const dialog = (page: Page) => page.getByTestId("speed-dial");
export const input = (page: Page) => page.getByTestId("speed-dial-input");
export const rows = (page: Page) => page.getByTestId("speed-dial-row");

export async function openSpace(page: Page) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press("Space");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toBeFocused();
}

export async function closeSpace(page: Page) {
  if (await dialog(page).count()) {
    await input(page).fill("");
    await page.keyboard.press("Escape");
  }
  await expect(dialog(page)).toHaveCount(0);
}

export async function runLauncherCommand(page: Page, query: string) {
  await openSpace(page);
  await input(page).fill(query);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
}

const poolEntries = () =>
  (SPEED_DIAL_CATALOG as readonly SpeedDialCatalogEntry[])
    .map((action) => ({
      ...action,
      source: "OrcaSlicer",
      kind: "command",
      mode: "simple",
      input: action.input ?? "",
      desc: action.desc ?? "",
      wiki: false,
    }))
    .sort((a, b) => {
      if (a.title !== b.title) return a.title < b.title ? -1 : 1;
      if (a.source !== b.source) return a.source < b.source ? -1 : 1;
      return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
    });

export interface ReferenceOptions {
  pool?: readonly unknown[];
  favourites?: string[];
  recent?: readonly (string | unknown)[];
  tooltipExpanded?: boolean;
  userMode?: string;
}

export async function referencePayload(options: ReferenceOptions = {}) {
  const pool = options.pool ? [...options.pool] : poolEntries();
  const recent = (options.recent ?? [])
    .map((entry) =>
      typeof entry === "string" ? pool.find((action) => (action as { id?: string }).id === entry) : entry,
    )
    .filter(Boolean);
  return {
    command: "list_actions",
    actions: pool,
    favourites: options.favourites ?? [],
    recent,
    user_mode: options.userMode ?? "simple",
    tooltip_expanded: options.tooltipExpanded ?? true,
  };
}

export async function openReference(page: Page, query = "", options: ReferenceOptions = {}) {
  const payload = await referencePayload(options);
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

export const rowTexts = (page: Page, selector: string) =>
  page
    .locator(selector)
    .evaluateAll((elements) =>
      elements.map((element) => (element as HTMLElement).innerText.replace(/\s+/g, " ").trim()),
    );

export const storedSpeedDial = (page: Page) =>
  page.evaluate(() => {
    const config = JSON.parse(localStorage.getItem("ares.config")!) as { speedDial?: Record<string, unknown> };
    return config.speedDial;
  });

export async function patchSpeedDial(page: Page, patch: Record<string, unknown>) {
  await page.evaluate((value) => {
    const config = JSON.parse(localStorage.getItem("ares.config")!) as Record<string, unknown>;
    config.speedDial = { ...((config.speedDial as Record<string, unknown> | undefined) ?? {}), ...value };
    localStorage.setItem("ares.config", JSON.stringify(config));
  }, patch);
}

export async function speedDialProbe(page: Page) {
  return page.evaluate(() => {
    const probe = (window as unknown as { speedDialProbe?: unknown }).speedDialProbe;
    if (!probe) throw new Error("the Speed Dial probe is missing");
    return probe as {
      actions: Record<string, unknown>[];
      favourites: string[];
      recent: Record<string, unknown>[];
      userMode: string;
      tooltipExpanded: boolean;
    };
  });
}
