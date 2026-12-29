import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repo = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));

async function openGeneral(page: Page) {
  await page.getByRole("button", { name: "View", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "General", exact: true }).click();
  return dialog;
}

async function setGeneral(page: Page, change: (dialog: ReturnType<Page["getByRole"]>) => Promise<void>) {
  const dialog = await openGeneral(page);
  await change(dialog);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function installBambuLab(page: Page) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function choose(page: Page, name: string, option: string) {
  const button = page.getByRole("button", { name, exact: true });
  await button.click();
  await page.getByRole("listbox", { name, exact: true }).getByRole("option", { name: option, exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

test("General STEP, Preset remembering and filament grouping values persist", async ({ page }) => {
  await ready(page);
  let dialog = await openGeneral(page);
  const step = dialog.getByRole("checkbox", { name: "Show options when importing STEP file" });
  const remember = dialog.getByRole("checkbox", { name: "Remember printer configuration" });
  const grouping = dialog.getByRole("combobox", { name: "Group user filament presets" });
  await expect(step).toBeChecked();
  await expect(remember).toBeChecked();
  await expect(grouping).toHaveValue("1");
  await expect(grouping.locator("option:checked")).toHaveText("None");
  await step.uncheck();
  await remember.uncheck();
  await grouping.selectOption({ label: "By type" });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  expect(
    await page.evaluate(() => {
      const prefs = JSON.parse(localStorage.getItem("ares.config")!).preferences;
      return {
        step: prefs.enableStepMeshSetting,
        remember: prefs.rememberPrinterConfig,
        grouping: prefs.groupFilamentPresets,
      };
    }),
  ).toEqual({ step: false, remember: false, grouping: "2" });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  dialog = await openGeneral(page);
  await expect(dialog.getByRole("checkbox", { name: "Show options when importing STEP file" })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Remember printer configuration" })).not.toBeChecked();
  await expect(dialog.getByRole("combobox", { name: "Group user filament presets" })).toHaveValue("2");
});

test("Show options when importing STEP file off imports with the saved defaults", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await setGeneral(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Show options when importing STEP file" }).uncheck();
  });
  await page
    .getByTestId("import-input")
    .setInputFiles(repo("crates/ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step"));
  await expect(page.getByRole("dialog", { name: "STEP file import parameters", exact: true })).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("cone_tilted_seam_pcurve.step");
});

test("Group user filament presets groups the user filament list", async ({ page }) => {
  test.setTimeout(240_000);
  await ready(page);
  await installBambuLab(page);
  await page.getByTestId("preset-import-input").setInputFiles(repo("tests/presets/My X1C 0.4 nozzle.orca_printer"));
  await choose(page, "Printer preset", "My X1C 0.4 nozzle");
  const combo = page.getByRole("button", { name: "Filament 1 preset", exact: true });
  const userSubmenus = async () => {
    await combo.click();
    const list = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
    const user = list.getByRole("group", { name: "User presets", exact: true });
    const result = await user.evaluate((group) => ({
      inline: [...group.querySelectorAll(":scope > [role=option]")].map((option) => option.textContent!),
      submenus: [...group.querySelectorAll(":scope > [role=group]")].map(
        (submenu) =>
          [
            submenu.getAttribute("aria-label")!,
            [...submenu.querySelectorAll("[role=option]")].map((option) => option.textContent!),
          ] as [string, string[]],
      ),
    }));
    await page.keyboard.press("Escape");
    return result;
  };
  expect(await userSubmenus()).toEqual({
    inline: ["Bambu PLA Basic @BBL X1C - Mine"],
    submenus: [],
  });
  await setGeneral(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Group user filament presets" }).selectOption({ label: "By type" });
  });
  expect(await userSubmenus()).toEqual({
    inline: [],
    submenus: [["PLA", ["Bambu PLA Basic @BBL X1C - Mine"]]],
  });
  await setGeneral(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Group user filament presets" }).selectOption({ label: "All" });
  });
  expect(await userSubmenus()).toEqual({
    inline: [],
    submenus: [["Custom", ["Bambu PLA Basic @BBL X1C - Mine"]]],
  });
});

test("Remember printer configuration off keeps the current compatible process on a printer change", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await ready(page);
  await installBambuLab(page);
  await choose(page, "Printer preset", "Bambu Lab X1 Carbon 0.4 nozzle");
  await choose(page, "Process preset", "0.28mm Extra Draft @BBL X1C");
  await setGeneral(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Remember printer configuration" }).uncheck();
  });
  await choose(page, "Printer preset", "Bambu Lab P1S 0.4 nozzle");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText(
    "0.28mm Extra Draft @BBL X1C",
  );
});
