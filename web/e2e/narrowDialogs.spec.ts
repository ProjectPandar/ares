import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject as openMixedProject } from "./mixedFilamentProject";
import { fileURLToPath } from "node:url";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf", import.meta.url));

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

const cases: {
  name: string;
  open: (page: Page) => Promise<Locator>;
  edit?: (dialog: Locator) => Promise<void>;
  check?: (dialog: Locator) => Promise<void>;
}[] = [
  {
    name: "printer settings",
    open: async (page) => {
      await openProject(page);
      await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
      return page.getByRole("dialog", { name: "Printer settings", exact: true });
    },
    edit: async (dialog) => {
      await dialog.getByRole("tab", { name: "Extruder", exact: true }).click();
      const field = dialog.getByRole("textbox", { name: "retraction_length", exact: true });
      await field.fill("0.9");
      await field.blur();
    },
    check: async (dialog) => {
      await expect(dialog.getByRole("textbox", { name: "retraction_length", exact: true })).toHaveValue("0.9");
    },
  },
  {
    name: "filament settings",
    open: async (page) => {
      await openProject(page);
      await expertMode(page);
      await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
      return page.getByRole("dialog", { name: "Filament settings", exact: true });
    },
    edit: async (dialog) => {
      await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
      const field = dialog.getByRole("textbox", { name: "filament_density", exact: true });
      await field.fill("1.31");
      await field.blur();
    },
    check: async (dialog) => {
      await expect(dialog.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.31");
    },
  },
  {
    name: "Create Filament",
    open: async (page) => {
      await openProject(page);
      await page.getByRole("button", { name: "Set filaments to use", exact: true }).click();
      const guide = page.getByRole("dialog", { name: "Filament selection" });
      await guide.getByRole("tab", { name: "Custom Filaments", exact: true }).click();
      await guide.getByRole("button", { name: "Create New", exact: true }).click();
      return page.getByTestId("create-filament-dialog");
    },
  },
  {
    name: "Flushing volumes",
    open: async (page) => {
      await openMixedProject(page, fixture);
      await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
      return page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
    },
  },
  {
    name: "Save process preset",
    open: async (page) => {
      await openProject(page);
      await page.getByRole("button", { name: "Save As", exact: true }).click();
      return page.getByRole("dialog", { name: "Save preset", exact: true });
    },
  },
];

for (const item of cases) {
  test(`${item.name} stays visible when the window becomes narrow`, async ({ page }) => {
    page.setDefaultTimeout(20_000);
    const dialog = await item.open(page);
    await expect(dialog).toBeVisible({ timeout: 20_000 });
    if (item.edit) await item.edit(dialog);
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(dialog).toBeVisible({ timeout: 20_000 });
    if (item.check) await item.check(dialog);
    const reachable = await dialog.evaluate((node) => {
      const rect = node.getBoundingClientRect();
      const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
      return Boolean(hit && (node === hit || node.contains(hit)));
    });
    expect(reachable).toBe(true);
    const close = dialog
      .getByRole("button", { name: "Close", exact: true })
      .or(dialog.getByRole("button", { name: "Cancel", exact: true }));
    await close.first().click();
    await expect(dialog).toHaveCount(0, { timeout: 20_000 });
    const guide = page.getByRole("dialog", { name: "Filament selection" });
    if ((await guide.count()) > 0) {
      const cancel = guide.getByRole("button", { name: /^(Cancel|Close)$/ });
      await cancel.first().click();
      await expect(guide).toHaveCount(0, { timeout: 20_000 });
    }
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
    await expect(page.getByTestId("sidebar")).toHaveAttribute("data-open", "true");
  });
}

test("the canvas receives taps when the sidebar is closed at 390 px", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await openProject(page);
  await page.setViewportSize({ width: 390, height: 844 });
  const hit = await page.evaluate(() => {
    const x = window.innerWidth / 2;
    const y = window.innerHeight / 2;
    const element = document.elementFromPoint(x, y);
    return element?.tagName ?? "";
  });
  expect(["CANVAS", "DIV"]).toContain(hit);
});
