import { mkdirSync, readFileSync } from "node:fs";
import { zipSync } from "fflate";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const STEP = fileURLToPath(new URL("../../tests/parity/export-stl-direct/cube.step", import.meta.url));
const DIR = fileURLToPath(new URL("../../target/web-e2e/phone-dialogs/", import.meta.url));

/** What a finger cannot use in `dialog`: parts off the screen, sideways scrolling, covered buttons, controls below 44 x 44, text touching its control. */
const misfits = (dialog: Locator) =>
  dialog.evaluate((element) => {
    const faults: string[] = [];
    const name = (part: Element) =>
      part.getAttribute("aria-label") ?? part.textContent?.trim().slice(0, 30) ?? part.tagName;
    const { left, top, right, bottom } = element.getBoundingClientRect();
    if (left < 0 || top < 0 || right > innerWidth || bottom > innerHeight)
      faults.push(`box ${[left, top, right, bottom].map(Math.round)} on ${innerWidth} x ${innerHeight}`);
    for (const part of [element, ...element.querySelectorAll<HTMLElement>("*")])
      if (
        !part.classList.contains("object-table-grid") &&
        part.scrollWidth > part.clientWidth + 1 &&
        /auto|scroll/.test(getComputedStyle(part).overflowX)
      )
        faults.push(`sideways: ${part.className} ${part.scrollWidth} in ${part.clientWidth}`);
    for (const button of element.querySelectorAll<HTMLElement>(".dialog-header button, .dialog-footer button")) {
      const box = button.getBoundingClientRect();
      if (!button.contains(document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)))
        faults.push(`covered: ${name(button)}`);
    }
    const controls =
      "button, a[href], input:not([type=hidden], [type=file]), select, textarea, [role=slider], [role=tab]";
    for (const control of element.querySelectorAll<HTMLElement>(controls)) {
      const target = control.matches("input[type=checkbox], input[type=radio]")
        ? (control.closest("label") ?? control)
        : control;
      const { width, height } = target.getBoundingClientRect();
      if (width && height && getComputedStyle(target).visibility === "visible" && (width < 44 || height < 44))
        faults.push(`small: ${name(target)} ${Math.round(width)} x ${Math.round(height)}`);
    }
    for (const label of element.querySelectorAll("label")) {
      const control = label.querySelector("input:not([type=file]), select, textarea");
      if (!control) continue;
      const box = control.getBoundingClientRect();
      const texts = document.createTreeWalker(label, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) {
        if (!texts.currentNode.textContent!.trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(texts.currentNode);
        for (const line of range.getClientRects()) {
          const gap = Math.max(line.left - box.right, box.left - line.right);
          if (line.bottom > box.top + 4 && line.top < box.bottom - 4 && gap < 4)
            faults.push(`touching: ${name(label)} ${Math.round(gap)}`);
        }
      }
    }
    return faults;
  });

async function sidebar(page: Page) {
  const panel = page.getByTestId("sidebar");
  if ((await panel.getAttribute("data-open")) !== "true")
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await expect(panel).toHaveAttribute("data-open", "true");
}

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
async function printerMenu(page: Page, item: string) {
  await button(page, "Printer preset");
  await page.getByRole("option", { name: item, exact: true }).click();
}
const dialog = (page: Page, name: string) => page.getByRole("dialog", { name, exact: true });
async function selectObject(page: Page) {
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
}
async function openGizmo(page: Page, name: string, panel: string) {
  await selectObject(page);
  await button(page, "Settings panel");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true }).click();
  return page.locator(panel);
}
async function objectMenu(page: Page, item: string) {
  const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await menu.getByRole("menuitem", { name: item, exact: true }).click();
}
async function openPrimitive(page: Page, name: string) {
  await button(page, "Settings panel");
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.25, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await page
    .getByRole("menu", { name: "Add Primitive", exact: true })
    .getByRole("menuitem", { name, exact: true })
    .click();
}

/** A cube on an X1C with two filaments: every button of the sidebar is there. */
async function start(page: Page) {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await sidebar(page);
  await printerMenu(page, "Select/Remove printers (system presets)");
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await sidebar(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-2")).toBeVisible();
}

async function slicedPreview(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
}
async function layerMenu(page: Page, item: string) {
  await slicedPreview(page);
  const thumb = page.getByTestId("layer-slider").getByRole("slider", { name: "Top layer", exact: true });
  await thumb.click({ button: "right" });
  await page.getByRole("menuitem", { name: item, exact: true }).click();
}
/** Every window of the sidebar and how a finger gets there. */
const windows: Record<string, (page: Page) => Promise<Locator>> = {
  preferences: async (page) => {
    await button(page, "Help");
    await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
    return dialog(page, "Preferences");
  },
  "keyboard-shortcuts": async (page) => {
    await button(page, "Help");
    await page.getByRole("menuitem", { name: /^Keyboard Shortcuts/ }).click();
    return dialog(page, "Keyboard Shortcuts");
  },
  about: async (page) => {
    await button(page, "Help");
    await page.getByRole("menuitem", { name: "About Ares", exact: true }).click();
    return dialog(page, "About Ares");
  },
  "object-table": async (page) => {
    await button(page, "View all object's settings");
    return dialog(page, "Object/Part Settings");
  },
  "object-print-settings": async (page) => {
    await selectObject(page);
    await button(page, "Object process settings");
    return page.getByTestId("sidebar");
  },
  "plate-settings": async (page) => {
    await button(page, "Customize plate 1");
    return dialog(page, "Plate Settings");
  },
  "cut-panel": async (page) => {
    await selectObject(page);
    await button(page, "Settings panel");
    await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
    return page.locator(".cut-panel");
  },
  "printer-settings": async (page) => {
    await button(page, "Edit printer settings");
    return dialog(page, "Printer settings");
  },
  "filament-settings": async (page) => {
    await button(page, "Filament 1 actions");
    await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
    return dialog(page, "Filament settings");
  },
  "filament-selection": async (page) => {
    await button(page, "Set filaments to use");
    const guide = dialog(page, "Filament selection");
    await expect(guide.getByRole("checkbox").first()).toBeVisible({ timeout: 60_000 });
    return guide;
  },
  "create-filament": async (page) => {
    await button(page, "Set filaments to use");
    const guide = dialog(page, "Filament selection");
    await guide.getByRole("tab", { name: "Custom Filaments", exact: true }).click();
    await guide.getByRole("button", { name: "Create New", exact: true }).click();
    return page.getByTestId("create-filament-dialog");
  },
  "create-printer": async (page) => {
    await printerMenu(page, "Create Printer");
    return page.getByTestId("create-printer-dialog");
  },
  "create-nozzle": async (page) => {
    await printerMenu(page, "Create Nozzle for Existing Printer");
    return page.getByTestId("create-printer-dialog");
  },
  "flushing-volumes": async (page) => {
    await button(page, "Flushing volumes");
    return dialog(page, "Flushing volumes for filament change");
  },
  "save-preset": async (page) => {
    await button(page, "Save As");
    return dialog(page, "Save preset");
  },
  "colour-picker": async (page) => {
    await page.getByTestId("filament-swatch-1").click();
    return dialog(page, "Color Picker");
  },
  measure: (page) => openGizmo(page, "Measure", ".measure-panel"),
  assemble: async (page) => {
    const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first();
    await row.click({ button: "right" });
    const menu = page.getByRole("menu", { name: "Object menu", exact: true });
    await menu.getByRole("menuitem", { name: "Add Part", exact: true }).click();
    await page
      .getByRole("menu", { name: "Add Part", exact: true })
      .getByRole("menuitem", { name: "Cube", exact: true })
      .click();
    const dialogCube = page.getByRole("dialog", { name: "Cube", exact: true });
    await dialogCube.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialogCube).toHaveCount(0);
    await selectObject(page);
    await button(page, "Settings panel");
    await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Assemble", exact: true }).click();
    return page.getByRole("region", { name: "Assemble", exact: true });
  },
  "brim-ears": (page) => openGizmo(page, "Brim Ears", ".brim-ears-panel"),
  simplify: async (page) => {
    await objectMenu(page, "Simplify Model");
    await button(page, "Settings panel");
    return page.locator(".simplify-panel");
  },
  "support-painting": (page) => openGizmo(page, "Support Painting", ".color-painting"),
  "seam-painting": (page) => openGizmo(page, "Seam painting", ".color-painting"),
  "fuzzy-skin-painting": (page) => openGizmo(page, "Paint-on fuzzy skin", ".color-painting"),
  "setup-wizard": async (page) => {
    await page.getByRole("button", { name: "Printer preset", exact: true }).click();
    await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
    const wizard = page.getByRole("dialog");
    await expect(wizard.getByRole("checkbox").first()).toBeVisible({ timeout: 60_000 });
    return wizard;
  },
  "unsaved-changes": async (page) => {
    const height = page.getByTestId("sidebar").getByRole("textbox", { name: "layer_height", exact: true });
    await height.fill("0.24");
    await height.press("Enter");
    await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
    await button(page, "Process preset");
    const list = page.getByRole("listbox", { name: "Process preset", exact: true });
    await list.getByRole("option", { selected: false }).first().click();
    return dialog(page, "Transfer or discard changes");
  },
  "zip-archive": async (page) => {
    const cube = new Uint8Array(readFileSync(CUBE));
    const zip = zipSync({ "parts/one.stl": cube, "parts/two.stl": cube });
    await page
      .getByTestId("zip-import-input")
      .setInputFiles({ name: "models.zip", mimeType: "application/zip", buffer: Buffer.from(zip) });
    const archive = dialog(page, "Archive preview");
    await expect(archive.getByRole("checkbox").first()).toBeVisible();
    return archive;
  },
  "step-import": async (page) => {
    await page.getByTestId("import-input").setInputFiles(STEP);
    const step = dialog(page, "STEP file import parameters");
    await expect(step.getByLabel("Linear Deflection value", { exact: true })).toBeVisible({ timeout: 60_000 });
    return step;
  },
  "save-project-as": async (page) => {
    await button(page, "File");
    await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
    return dialog(page, "Save file as");
  },
  "close-question": async (page) => {
    await button(page, "File");
    await page.getByRole("menuitem", { name: /^New Project/ }).click();
    return page.getByRole("alertdialog", { name: "Ares - Save" });
  },
  "jump-to-layer": async (page) => {
    await layerMenu(page, "Jump to layer");
    return dialog(page, "Jump to layer");
  },
  "custom-gcode": async (page) => {
    await layerMenu(page, "Add Custom G-code");
    return dialog(page, "Custom G-code");
  },
  "settings-search": async (page) => {
    await button(page, "Search settings");
    return dialog(page, "Search settings");
  },
  "mixed-filament": async (page) => {
    await button(page, "Add Mixed Filament");
    return dialog(page, "Add Mixed Filament");
  },
  "bed-shape": async (page) => {
    const modes = page.getByTestId("sidebar").getByRole("slider").filter({ visible: true }).first();
    await modes.press("End");
    await expect(modes).toHaveAttribute("aria-valuetext", "Expert settings");
    await button(page, "Edit printer settings");
    await dialog(page, "Printer settings").getByRole("button", { name: "Set...", exact: true }).click();
    return dialog(page, "Bed Shape");
  },
  "plate-name": async (page) => {
    await page
      .getByTestId("object-list")
      .getByRole("treeitem", { name: /^Plate 1/ })
      .click({ button: "right" });
    const menu = page.getByRole("menu", { name: "Plate menu", exact: true });
    await menu.getByRole("menuitem", { name: "Edit Plate Name", exact: true }).click();
    return dialog(page, "Edit Plate Name");
  },
  clone: async (page) => {
    await objectMenu(page, "Clone");
    return dialog(page, "Clone");
  },
  rename: async (page) => {
    await objectMenu(page, "Rename");
    return dialog(page, "Renaming");
  },
  copies: async (page) => {
    await objectMenu(page, "Set number of instances...");
    return page.getByRole("dialog", { name: "Copies of the selected object" });
  },
  "primitive-size": async (page) => {
    await openPrimitive(page, "Cube");
    return dialog(page, "Cube");
  },
  arrange: async (page) => {
    await button(page, "Settings panel");
    await button(page, "Arrange");
    return dialog(page, "Arrange settings");
  },
};

for (const [name, open] of Object.entries(windows))
  test(`${name} fits a phone`, async ({ page }) => {
    test.setTimeout(180_000);
    page.setDefaultTimeout(20_000);
    mkdirSync(DIR, { recursive: true });
    await start(page);
    const shown = await open(page);
    await expect(shown).toBeVisible();
    await page.screenshot({ path: `${DIR}${name}.png` });
    expect(await misfits(shown)).toEqual([]);
  });

test("the save destination's labels stay on one line", async ({ page }) => {
  await start(page);
  await button(page, "Save As");
  const text = dialog(page, "Save preset").getByText("Preset Inside Project", { exact: true });
  expect((await text.boundingBox())!.height).toBeLessThan(30);
});

test("the unit stands beside the primitive's size", async ({ page }) => {
  await start(page);
  await openPrimitive(page, "Cube");
  const size = dialog(page, "Cube");
  const input = (await size.getByRole("textbox", { name: "X", exact: true }).boundingBox())!;
  const unit = (await size.getByText("mm", { exact: true }).first().boundingBox())!;
  expect(unit.x).toBeGreaterThanOrEqual(input.x + input.width);
});

test("the phone's vendor select brings a vendor's printers into view", async ({ page }) => {
  await start(page);
  await printerMenu(page, "Select/Remove printers (system presets)");
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("combobox", { name: "Vendors", exact: true }).selectOption("Voron");
  await expect(wizard.locator('[data-vendor="Voron"] h2')).toBeInViewport();
});
