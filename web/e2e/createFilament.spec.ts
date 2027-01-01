import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const fixture = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openCreate(page: Page) {
  await page.getByRole("button", { name: "Set filaments to use", exact: true }).click();
  const guide = page.getByRole("dialog", { name: "Filament selection" });
  await guide.getByRole("tab", { name: "Custom Filaments", exact: true }).click();
  await guide.getByRole("button", { name: "Create New", exact: true }).click();
  const dialog = page.getByTestId("create-filament-dialog");
  await expect(dialog).toBeVisible();
  return { guide, dialog };
}

async function checkTwoRows(checks: import("@playwright/test").Locator) {
  const labels = await checks.evaluateAll((els) => els.map((el) => el.closest("label")?.textContent?.trim() ?? ""));
  const second = labels.findIndex((label, index) => index > 0 && label !== labels[0]);
  expect(second).toBeGreaterThan(0);
  await checks.nth(0).check();
  await checks.nth(second).check();
}

async function fillBasics(dialog: import("@playwright/test").Locator, vendor: string, serial: string) {
  await dialog.getByLabel("Vendor", { exact: true }).selectOption(vendor);
  await dialog.getByLabel("Type", { exact: true }).selectOption("PLA");
  await dialog.getByLabel("Serial", { exact: true }).fill(serial);
}

async function documents(page: Page) {
  return page.evaluate(() =>
    (JSON.parse(localStorage.getItem("ares.filamentPresets")!) as { documents: string[] }).documents.map(
      (text) => JSON.parse(text) as Record<string, unknown>,
    ),
  );
}

test("creates from a system and then a user filament for two printers, survives reload and is selectable", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openProject(page);
  const { guide, dialog } = await openCreate(page);
  await fillBasics(dialog, "Polymaker", "SysBase");
  if (process.env.ARES_CREATE_SCREENSHOT) await page.screenshot({ path: process.env.ARES_CREATE_SCREENSHOT });
  const presetSelect = dialog.getByLabel("Filament Preset", { exact: true });
  await expect(presetSelect.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await presetSelect.selectOption("Bambu PLA Basic");
  const checks = dialog.getByRole("group", { name: "Printer presets" }).getByRole("checkbox");
  await expect(checks).not.toHaveCount(0, { timeout: 30_000 });
  await checkTwoRows(checks);
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Filament Created Successfully" });
  await expect(success).toBeVisible({ timeout: 30_000 });
  await expect(success).toContainText("Filament Created");
  await success.getByRole("button", { name: "OK", exact: true }).click();
  await expect(success).toHaveCount(0);

  const systemDocs = (await documents(page)).filter((doc) => String(doc.name).startsWith("Polymaker PLA SysBase @"));
  expect(systemDocs).toHaveLength(2);
  for (const doc of systemDocs) {
    expect(doc.filament_vendor).toEqual(["Polymaker"]);
    expect(doc.filament_type).toEqual(["PLA"]);
    expect(doc.inherits).toBe("");
    expect(doc.compatible_printers).toHaveLength(1);
  }

  // The new own filament is listed under Custom Filaments and can be used as a base.
  await expect(guide.getByText("Polymaker PLA SysBase", { exact: true })).toBeVisible();
  await guide.getByRole("button", { name: "Create New", exact: true }).click();
  const second = page.getByTestId("create-filament-dialog");
  await fillBasics(second, "Polymaker", "UserBase");
  await expect(
    second.getByLabel("Filament Preset", { exact: true }).locator("option", { hasText: "Polymaker PLA SysBase" }),
  ).toHaveCount(1, { timeout: 30_000 });
  await second.getByLabel("Filament Preset", { exact: true }).selectOption("Polymaker PLA SysBase");
  const userChecks = second.getByRole("group", { name: "Printer presets" }).getByRole("checkbox");
  await expect(userChecks).not.toHaveCount(0, { timeout: 30_000 });
  await checkTwoRows(userChecks);
  await second.getByRole("button", { name: "Create", exact: true }).click();
  await expect(success).toBeVisible({ timeout: 30_000 });
  await success.getByRole("button", { name: "OK", exact: true }).click();
  const userDocs = (await documents(page)).filter((doc) => String(doc.name).startsWith("Polymaker PLA UserBase @"));
  expect(userDocs).toHaveLength(2);

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  const option = list.getByRole("option", { name: /^Polymaker PLA SysBase @/ }).first();
  await expect(option).toBeVisible({ timeout: 30_000 });
  await option.click();
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toContainText(
    "Polymaker PLA SysBase",
  );
});

test("existing names ask the alias and overwrite questions per row", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page);
  const { dialog } = await openCreate(page);
  await fillBasics(dialog, "Polymaker", "DupName");
  await dialog.getByLabel("Filament Preset", { exact: true }).selectOption("Bambu PLA Basic");
  const checks = dialog.getByRole("group", { name: "Printer presets" }).getByRole("checkbox");
  await expect(checks).not.toHaveCount(0, { timeout: 30_000 });
  await checks.nth(0).check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Filament Created Successfully" });
  await expect(success).toBeVisible({ timeout: 30_000 });
  await success.getByRole("button", { name: "OK", exact: true }).click();

  // Alias question No keeps the dialog open; Yes continues to the overwrite question.
  await page.getByRole("button", { name: "Create New", exact: true }).click();
  const second = page.getByTestId("create-filament-dialog");
  await fillBasics(second, "Polymaker", "DupName");
  await second.getByLabel("Filament Preset", { exact: true }).selectOption("Bambu PLA Basic");
  const secondChecks = second.getByRole("group", { name: "Printer presets" }).getByRole("checkbox");
  await secondChecks.nth(0).check();
  await second.getByRole("button", { name: "Create", exact: true }).click();
  const aliasQuestion = second.getByRole("alertdialog", { name: "Create filament question" });
  await expect(aliasQuestion).toContainText("already exists");
  await aliasQuestion.getByRole("button", { name: "No", exact: true }).click();
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "Create", exact: true }).click();
  await aliasQuestion.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(aliasQuestion).toContainText("Do you want to rewrite it?");
  await aliasQuestion.getByRole("button", { name: "No", exact: true }).click();
  await expect(success).toBeVisible({ timeout: 30_000 });
  await success.getByRole("button", { name: "OK", exact: true }).click();

  // Rewriting replaces the existing preset document.
  await page.getByRole("button", { name: "Create New", exact: true }).click();
  const third = page.getByTestId("create-filament-dialog");
  await fillBasics(third, "Polymaker", "DupName");
  await third.getByLabel("Filament Preset", { exact: true }).selectOption("Bambu PLA Basic");
  await third.getByRole("group", { name: "Printer presets" }).getByRole("checkbox").nth(0).check();
  await third.getByRole("button", { name: "Create", exact: true }).click();
  await third
    .getByRole("alertdialog", { name: "Create filament question" })
    .getByRole("button", { name: "Yes" })
    .click();
  await third
    .getByRole("alertdialog", { name: "Create filament question" })
    .getByRole("button", { name: "Yes" })
    .click();
  await expect(success).toBeVisible({ timeout: 30_000 });
  await success.getByRole("button", { name: "OK", exact: true }).click();
  const docs = (await documents(page)).filter((doc) => String(doc.name).startsWith("Polymaker PLA DupName @"));
  expect(docs).toHaveLength(1);
});

test("copy mode requires a chosen preset and creates for several printers", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page);
  const { dialog } = await openCreate(page);
  await fillBasics(dialog, "Polymaker", "CopyMode");
  await dialog.getByText("Copy Current Filament Preset", { exact: true }).click();
  const boxes = dialog.getByRole("checkbox", { name: /^Use / });
  await expect(boxes).not.toHaveCount(0, { timeout: 30_000 });
  await boxes.nth(0).check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("You have not selected a printer or preset yet");
  const selects = dialog.getByLabel(/^Preset for /);
  const count = Math.min(2, await selects.count());
  expect(count).toBe(2);
  for (let index = 0; index < count; index++) {
    await selects.nth(index).selectOption({ index: 1 });
  }
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Filament Created Successfully" });
  await expect(success).toBeVisible({ timeout: 30_000 });
  await success.getByRole("button", { name: "OK", exact: true }).click();
  const docs = (await documents(page)).filter((doc) => String(doc.name).startsWith("Polymaker PLA CopyMode @"));
  expect(docs).toHaveLength(2);
});

test("typing filters blocked keys, paste is kept, Tab navigates and type changes clear stale rows", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openProject(page);
  const { dialog } = await openCreate(page);
  await dialog.getByLabel("Can't find vendor I want").check();
  const custom = dialog.getByLabel("Custom Vendor");
  await custom.pressSequentially("Bam@bu");
  await expect(custom).toHaveValue("Bambu");
  await custom.fill("Bam@bu");
  await expect(custom).toHaveValue("Bam@bu");
  await custom.fill("Acme");
  await custom.press("Tab");
  await expect(custom).not.toBeFocused();
  await dialog.getByLabel("Can't find vendor I want").uncheck();

  await dialog.getByLabel("Vendor", { exact: true }).selectOption("Polymaker");
  await dialog.getByLabel("Type", { exact: true }).selectOption("PLA");
  await dialog.getByLabel("Serial", { exact: true }).pressSequentially("Te@st");
  await expect(dialog.getByLabel("Serial", { exact: true })).toHaveValue("Test");
  await dialog.getByLabel("Filament Preset", { exact: true }).selectOption("Bambu PLA Basic");
  const checks = dialog.getByRole("group", { name: "Printer presets" }).getByRole("checkbox");
  await expect(checks).not.toHaveCount(0, { timeout: 30_000 });
  await checks.nth(0).check();
  await dialog.getByLabel("Type", { exact: true }).selectOption("PETG");
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("You have not selected a printer or preset yet");
});
