import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project } from "./mixedFilamentProject";
import { choosePrinterOption } from "./printerOptions";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/unsaved-printer-draft/`;
const prompt = (page: Page) => page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });

const INSTALLED_PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
    "Bambu Lab H2D": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4", "0.6", "0.8"] },
};

async function developerConfig(page: Page) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: INSTALLED_PRINTERS,
    developerMode: true,
  });
}

async function openFixture(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function chooseModel(page: Page, name: string) {
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "System presets", exact: true })
    .getByRole("option", { name, exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function editHeight(page: Page, value: string) {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  const height = dialog.getByRole("textbox", { name: "printable_height", exact: true });
  await height.fill(value);
  await height.blur();
  await expect(dialog.getByTestId("printer-edited")).toContainText("1 modified option");
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

async function heightValue(page: Page): Promise<string> {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  const value = await dialog.getByRole("textbox", { name: "printable_height", exact: true }).inputValue();
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);
  return value;
}

test("printer model change asks about a changed printer preset with Discard/Save only", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}model.3mf`, () => {}),
  );
  await chooseModel(page, "Bambu Lab X1 Carbon");
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  await editHeight(page, "200");

  await printer(page).click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  const first = prompt(page);
  await expect(first).toBeVisible();
  await expect(first).toContainText('You have changed some settings of preset "Bambu Lab X1 Carbon 0.4 nozzle".');
  await expect(first.getByRole("button", { name: "Transfer", exact: true })).toHaveCount(0);
  await expect(first.getByRole("button", { name: "Discard", exact: true })).toBeVisible();
  await expect(first.getByRole("button", { name: "Save", exact: true })).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(first).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  expect(await heightValue(page)).toBe("200");

  await printer(page).click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  const second = prompt(page);
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "Save", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await expect(save).toBeVisible();
  await save.getByRole("textbox").fill("My Edited X1C");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(second).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab P1S/, { timeout: 60_000 });

  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets", exact: true })
    .getByRole("option", { name: "My Edited X1C", exact: true })
    .click();
  await expect(printer(page)).toHaveAttribute("title", "My Edited X1C", { timeout: 60_000 });
  expect(await heightValue(page)).toBe("200");

  await editHeight(page, "201");
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "System presets", exact: true })
    .getByRole("option", { name: "Bambu Lab P1S", exact: true })
    .click();
  const third = prompt(page);
  await expect(third).toBeVisible();
  await third.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(third).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab P1S/, { timeout: 60_000 });
  expect(await heightValue(page)).not.toBe("201");
});

test("nozzle change asks about a changed printer preset and keeps it on Cancel", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}nozzle.3mf`, () => {}),
  );
  await chooseModel(page, "Generic Klipper Printer");
  const nozzle = page.getByRole("button", { name: "Nozzle diameter", exact: true });
  await expect(nozzle).toBeVisible();
  const before = await printer(page).getAttribute("title");
  await editHeight(page, "200");

  await choosePrinterOption(nozzle, "0.6 mm");
  const question = prompt(page);
  await expect(question).toBeVisible();
  await expect(question.getByRole("button", { name: "Transfer", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(question).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", before ?? "");
  expect(await heightValue(page)).toBe("200");

  await choosePrinterOption(nozzle, "0.6 mm");
  const second = prompt(page);
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(second).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(nozzle).toHaveText("0.6 mm");
  expect(await heightValue(page)).not.toBe("200");
});

test("printer preset switch asks about a changed printer preset", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}preset.3mf`, () => {}),
  );
  await chooseModel(page, "Bambu Lab X1 Carbon");
  await expect(printer(page)).toHaveAttribute("title", /Bambu Lab X1 Carbon/, { timeout: 60_000 });
  for (const name of ["Printer A", "Printer B"]) {
    await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
    const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
    await settings.getByRole("button", { name: "Save As", exact: true }).click();
    const save = page.getByRole("dialog", { name: "Save preset", exact: true });
    await save.getByRole("textbox").fill(name);
    await save.getByRole("button", { name: "OK", exact: true }).click();
    await expect(save).toHaveCount(0, { timeout: 60_000 });
    await settings.locator("header button.close").first().click();
    await expect(settings).toHaveCount(0);
    await expect(printer(page)).toHaveAttribute("title", name, { timeout: 60_000 });
  }
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets", exact: true })
    .getByRole("option", { name: "Printer A", exact: true })
    .click();
  await expect(printer(page)).toHaveAttribute("title", "Printer A", { timeout: 60_000 });
  await editHeight(page, "210");
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets", exact: true })
    .getByRole("option", { name: "Printer B", exact: true })
    .click();
  const question = prompt(page);
  await expect(question).toBeVisible();
  await expect(question).toContainText('You have changed some settings of preset "Printer A".');
  await page.keyboard.press("Escape");
  await expect(question).toHaveCount(0);
  await expect(printer(page)).toHaveAttribute("title", "Printer A", { timeout: 60_000 });
  expect(await heightValue(page)).toBe("210");
});
