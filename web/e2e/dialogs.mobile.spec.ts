import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const PROJECT = fileURLToPath(new URL("../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf", import.meta.url));
const DIR = fileURLToPath(new URL("../../target/web-e2e/phone-dialogs/", import.meta.url));

/** What a finger cannot use in `dialog`: parts off the screen, sideways scrolling, covered buttons, controls below 44 x 44. */
const misfits = (dialog: Locator) =>
  dialog.evaluate((element) => {
    const faults: string[] = [];
    const name = (part: Element) =>
      part.getAttribute("aria-label") ?? part.textContent?.trim().slice(0, 30) ?? part.tagName;
    const { left, top, right, bottom } = element.getBoundingClientRect();
    if (left < 0 || top < 0 || right > innerWidth || bottom > innerHeight)
      faults.push(`box ${[left, top, right, bottom].map(Math.round)} on ${innerWidth} x ${innerHeight}`);
    for (const part of [element, ...element.querySelectorAll<HTMLElement>("*")])
      if (part.scrollWidth > part.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(part).overflowX))
        faults.push(`sideways: ${part.className} ${part.scrollWidth} in ${part.clientWidth}`);
    for (const button of element.querySelectorAll<HTMLElement>(".dialog-header button, .dialog-footer button")) {
      const box = button.getBoundingClientRect();
      if (!button.contains(document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)))
        faults.push(`covered: ${name(button)}`);
    }
    const controls = "button, a[href], input:not([type=hidden]), select, textarea, [role=slider], [role=tab]";
    for (const control of element.querySelectorAll<HTMLElement>(controls)) {
      const target = control.matches("input[type=checkbox], input[type=radio]")
        ? (control.closest("label") ?? control)
        : control;
      const { width, height } = target.getBoundingClientRect();
      if (width && height && getComputedStyle(target).visibility === "visible" && (width < 44 || height < 44))
        faults.push(`small: ${name(control)} ${Math.round(width)} x ${Math.round(height)}`);
    }
    return faults;
  });

async function check(page: Page, name: string, open: () => Promise<Locator>) {
  await test.step(name, async () => {
    const dialog = await open();
    await expect(dialog).toBeVisible();
    await page.screenshot({ path: `${DIR}${name}.png` });
    expect.soft(await misfits(dialog), name).toEqual([]);
    const close = dialog.getByRole("button", { name: /^(Close|Cancel|OK)$/ }).first();
    await close.click();
    await expect(dialog).toHaveCount(0);
  });
}

async function openSidebar(page: Page) {
  const guide = page.getByRole("dialog", { name: "Filament selection" });
  if ((await guide.count()) > 0) {
    await guide
      .getByRole("button", { name: /^(Close|Cancel)$/ })
      .first()
      .click();
    await expect(guide).toHaveCount(0);
  }
  const sidebar = page.getByTestId("sidebar");
  const visible = await sidebar.evaluate((el) => getComputedStyle(el).visibility === "visible");
  if (!visible) {
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
    await expect(sidebar).toHaveAttribute("data-open", "true");
  }
}

async function openPhoneProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("sidebar dialogs fit a phone", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(DIR, { recursive: true });
  page.setDefaultTimeout(20_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await openPhoneProject(page);

  await check(page, "printer-settings", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
    return page.getByRole("dialog", { name: "Printer settings", exact: true });
  });

  await check(page, "filament-settings", async () => {
    await openSidebar(page);
    const actions = page.getByRole("button", { name: "Filament 1 actions", exact: true });
    if ((await actions.count()) > 0) {
      await actions.click();
      await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
    } else {
      await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
    }
    return page.getByRole("dialog", { name: "Filament settings", exact: true });
  });

  await check(page, "filament-selection", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
    await page.getByRole("option", { name: "Add/Remove filaments", exact: true }).click();
    return page.getByRole("dialog", { name: "Filament selection", exact: true });
  });

  await check(page, "create-filament", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
    await page.getByRole("option", { name: "Add/Remove filaments", exact: true }).click();
    const guide = page.getByRole("dialog", { name: "Filament selection" });
    await guide.getByRole("tab", { name: "Custom Filaments", exact: true }).click();
    await guide.getByRole("button", { name: "Create New", exact: true }).click();
    return page.getByTestId("create-filament-dialog");
  });

  await check(page, "create-printer", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Printer preset", exact: true }).click();
    await page.getByRole("option", { name: "Create Printer", exact: true }).click();
    return page.getByTestId("create-printer-dialog");
  });

  await check(page, "create-nozzle", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Printer preset", exact: true }).click();
    await page.getByRole("option", { name: "Create Nozzle for Existing Printer", exact: true }).click();
    return page.getByTestId("create-printer-dialog");
  });

  await check(page, "flushing-volumes", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
    return page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  });

  await check(page, "save-preset", async () => {
    await openSidebar(page);
    await page.getByRole("button", { name: "Save As", exact: true }).click();
    return page.getByRole("dialog", { name: "Save preset", exact: true });
  });

  await check(page, "colour-picker", async () => {
    await openSidebar(page);
    await page.getByTestId("filament-swatch-1").click();
    return page.getByRole("dialog", { name: "Color Picker", exact: true });
  });
});
