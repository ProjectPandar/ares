import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const PROCESS = PRESETS.process;
const OTHER = "0.14mm Detail @LH Stinger";
const combo = (page: Page) => page.getByRole("button", { name: "Process preset", exact: true });
const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });

test.use({ firstRunConfig: false });

async function setup(page: Page) {
  await page.goto("/");
  const printers = page.getByRole("dialog", { name: "Printer Selection" });
  await printers.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await printers.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await printers.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 60_000 });
  await expect(filaments).toHaveCount(0, { timeout: 60_000 });
  await choose(page, "mouse", "Process preset", "System presets", PROCESS);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

async function editProcess(page: Page) {
  await layerHeight(page).fill("0.3");
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
}

test("switching a changed process asks with old and new values; Cancel and Discard", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await expect(prompt).toBeVisible();
  await expect(prompt).toContainText(`You have changed some settings of preset "${PROCESS}".`);
  await expect(prompt.getByRole("columnheader", { name: "Old Value", exact: true })).toBeVisible();
  await expect(prompt.getByRole("columnheader", { name: "New Value", exact: true })).toBeVisible();
  const row = prompt.locator('[data-option="layer_height"]');
  await expect(row).toContainText("0.2");
  await expect(row).toContainText("0.3");
  await expect(prompt.getByRole("button", { name: "Transfer", exact: true })).toBeVisible();
  await expect(prompt.getByRole("button", { name: "Cancel", exact: true })).toHaveCount(0);
  const wiki = prompt.getByRole("link", { name: "Wiki Guide", exact: true });
  await expect(wiki).toHaveAttribute("href", "https://www.orcaslicer.com/wiki/transfer_discard_changes");
  await expect(wiki.locator("img.orca-icon")).toBeVisible();
  await expect(wiki).toHaveText("");
  await expect(wiki).toHaveCSS("border-radius", "50%");
  await expect(prompt.getByRole("button", { name: "Transfer", exact: true })).toHaveAttribute(
    "title",
    'All "New Value" settings modified in\n"0.20mm Daily @LH Stinger"\nwill be transferred to\n"0.14mm Detail @LH Stinger".',
  );
  await prompt.locator("header button.close").click();
  await expect(prompt).toHaveCount(0);
  await expect(combo(page)).toHaveText(PROCESS);
  await expect(layerHeight(page)).toHaveValue("0.3");

  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await expect(layerHeight(page)).toHaveValue("0.14");
});

test("switching to a compatible process does not ask about a changed filament", async ({ page }) => {
  await setup(page);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  const edit = page.getByRole("button", { name: "Edit filament 1 settings", exact: true });
  await edit.click();
  const settings = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await settings.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = settings.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.41");
  await density.blur();
  await expect(density).toHaveValue("1.41");
  await settings.locator("button.close").first().click();
  await expect(settings).toHaveCount(0);

  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await expect(combo(page)).toHaveText(OTHER);
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await edit.click();
  await expect(settings.getByRole("tab", { name: "Filament", exact: true })).toBeVisible();
  await settings.getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(settings.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.41");
  await settings.locator("button.close").first().click();
});

test("full compare keeps the value text and marks only differing tokens", async ({ page }) => {
  await setup(page);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("tab", { name: "Others", exact: true }).click();
  const post = page.getByRole("textbox", { name: "post_process", exact: true });
  await post.fill("alpha beta gamma");
  await post.blur();
  await expect(post).toHaveValue("alpha beta gamma");
  await page.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Preset name", exact: true }).fill("Compare Source");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveText("Compare Source", {
    timeout: 60_000,
  });
  await page.getByRole("tab", { name: "Others", exact: true }).click();
  const edited = page.getByRole("textbox", { name: "post_process", exact: true });
  await edited.fill("alpha beta\n\ngamma");
  await edited.blur();
  await expect(edited).toHaveValue("alpha beta\n\ngamma");
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await expect(prompt).toBeVisible();
  await prompt.locator('[data-option="post_process"]').getByRole("button", { name: "Compare the full values" }).click();
  const compare = page.locator("dialog.unsaved-compare-dialog");
  await expect(compare).toBeVisible();
  const fields = compare.locator(".unsaved-compare-text");
  await expect(fields).toHaveCount(2);
  expect(await fields.nth(0).evaluate((element) => element.textContent)).toBe("alpha beta gamma;");
  expect(await fields.nth(1).evaluate((element) => element.textContent)).toBe("alpha beta\n\ngamma;");
  await expect(fields.nth(0).locator(".unsaved-compare-modified")).toHaveText(["alpha", "beta"]);
  await expect(fields.nth(1).locator(".unsaved-compare-modified")).toHaveText(["alpha beta"]);
  const headers = compare.locator(".unsaved-compare-column h3");
  await expect(headers).toHaveCount(2);
  await expect(headers.nth(0)).toHaveCSS("font-weight", "700");
  const boxes = await compare
    .locator(".unsaved-compare-column")
    .evaluateAll((columns) => columns.map((column) => column.getBoundingClientRect().toJSON() as DOMRect));
  expect(boxes[0].width).toBeGreaterThanOrEqual(400);
  expect(boxes[1].width).toBeGreaterThanOrEqual(400);
  expect(Math.abs(boxes[0].top - boxes[1].top)).toBeLessThan(2);
  await compare.getByRole("button", { name: "OK", exact: true }).click();
});

test("Transfer moves only ticked rows and keeps them as the target's edits", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await prompt.locator('[data-option="layer_height"]').getByRole("checkbox").uncheck();
  await prompt.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await expect(layerHeight(page)).toHaveValue("0.14");
  await expect(page.getByTestId("process-edited")).toHaveCount(0);
});

test("Save on a system preset opens the save dialog; Cancel returns to the change dialog", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  await prompt.getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  await save.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(save).toHaveCount(0);
  await expect(prompt).toBeVisible();
  await prompt.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(combo(page)).toHaveText(OTHER);
});

test("Transfer keeps a ticked value on the target", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await expect(layerHeight(page)).toHaveValue("0.3");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
});

test("Save on a system preset saves the value under a new name", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  const name = save.getByRole("textbox", { name: "Preset name", exact: true });
  await name.fill("My 0.3 Process");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0);
  await expect(dialog(page)).toHaveCount(0);
  await expect(combo(page)).toHaveText(OTHER);
  await choose(page, "mouse", "Process preset", "User presets", "My 0.3 Process");
  await expect(layerHeight(page)).toHaveValue("0.3");
});

test("a long value clips with a tooltip and Compare the full values opens a modal dialog", async ({ page }) => {
  await setup(page);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("tab", { name: "Others", exact: true }).click();
  const script = page.getByRole("textbox", { name: "post_process", exact: true });
  await expect(script).toBeAttached({ timeout: 5000 });
  const longValue = `echo ${"x".repeat(300)}`;
  await script.fill(longValue);
  await script.press("Enter");
  await expect(script).toHaveValue(new RegExp("x{300}"), { timeout: 5000 });
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  const prompt = dialog(page);
  const row = prompt.locator('[data-option="post_process"]');
  await expect(row).toBeVisible();
  await expect(row.locator(".unsaved-value").nth(1)).toHaveAttribute("title", new RegExp("x{300}"));
  await row.getByRole("button", { name: "Compare the full values", exact: true }).click();
  const compare = page.locator("dialog.unsaved-compare-dialog");
  await expect(compare).toBeVisible();
  await expect(compare).toContainText(longValue);
  await page.keyboard.press("Escape");
  await expect(compare).toHaveCount(0);
  await expect(prompt).toBeVisible();
  await prompt.locator("header button.close").click();
});

test("Save on an own preset overwrites it without a name dialog", async ({ page }) => {
  await setup(page);
  await editProcess(page);
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox", { name: "Preset name", exact: true }).fill("My Own Process");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await choose(page, "mouse", "Process preset", "User presets", "My Own Process");
  await expect(layerHeight(page)).toHaveValue("0.3");
  await layerHeight(page).fill("0.25");
  await layerHeight(page).press("Enter");
  await combo(page).click();
  await page
    .getByRole("listbox", { name: "Process preset", exact: true })
    .getByRole("option", { name: OTHER, exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByRole("dialog", { name: "Save preset", exact: true })).toHaveCount(0);
  await choose(page, "mouse", "Process preset", "User presets", "My Own Process");
  await expect(layerHeight(page)).toHaveValue("0.25");
});

test("a single filament slot asks on pick and keeps the value on Cancel", async ({ page }) => {
  await setup(page);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  const edit = page.getByRole("button", { name: "Edit filament 1 settings", exact: true });
  await edit.click();
  const settings = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await settings.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = settings.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill("1.41");
  await density.blur();
  await expect(density).toHaveValue("1.41", { timeout: 5000 });
  await settings.locator("button.close").first().click();
  await expect(settings).toHaveCount(0);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Filament 1 preset", exact: true })
    .getByRole("option", { name: "LHS ABS", exact: true })
    .click();
  const prompt = dialog(page);
  await expect(prompt).toBeVisible({ timeout: 5000 });
  await prompt.locator("header button.close").click();
  await expect(prompt).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText(PRESETS.filament);
  await edit.click();
  await settings.getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(settings.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.41", {
    timeout: 5000,
  });
  await settings.locator("button.close").first().click();
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  await page
    .getByRole("listbox", { name: "Filament 1 preset", exact: true })
    .getByRole("option", { name: "LHS ABS", exact: true })
    .click();
  await dialog(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText("LHS ABS");
});
