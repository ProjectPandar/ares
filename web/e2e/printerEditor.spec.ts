import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, project, saveProject, slicePlate } from "./mixedFilamentProject";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/printer-editor/`;

interface StateProbe {
  setPrinterOverride(key: string, value: unknown, original: unknown): void;
  savePrinterAs(source: string, name: string, options?: { detach?: boolean }): Promise<void>;
  deletePrinterPreset(name: string): Promise<void>;
  printerDraft(): Record<string, unknown>;
  presetEdits(): Promise<unknown>;
}

const savePrinterAs = (page: Page, source: string, name: string, options?: { detach?: boolean }) =>
  page.evaluate(
    ([from, to, opts]) =>
      (window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.savePrinterAs(from!, to!, opts),
    [source, name, options] as const,
  );
const deletePrinterPreset = (page: Page, name: string) =>
  page.evaluate(
    (target) => (window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.deletePrinterPreset(target),
    name,
  );
async function draftKeys(page: Page) {
  return page.evaluate(() =>
    Object.keys((window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.printerDraft()),
  );
}

test("printer draft reaches G-code and different_settings; switching, Save As and Delete follow it", async ({
  page,
}) => {
  test.setTimeout(900_000);
  mkdirSync(artifacts, { recursive: true });
  const input = project(`${artifacts}input.3mf`, () => {});
  await openProject(page, input);

  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  const original = "original";
  const edited = "G28";
  await page.evaluate(
    ([key, value, previous]) =>
      (window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.setPrinterOverride(key!, value, previous),
    ["machine_start_gcode", edited, original] as const,
  );
  expect(await draftKeys(page)).toEqual(["machine_start_gcode"]);
  expect(
    await page.evaluate(() => (window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.presetEdits()),
  ).toEqual([{ kind: "machine", name: "Bambu Lab X1 Carbon 0.4 nozzle", overrides: { machine_start_gcode: "G28" } }]);

  const saved = `${artifacts}edited.3mf`;
  const config = await saveProject(page, saved);
  expect(await draftKeys(page)).toEqual(["machine_start_gcode"]);
  const capture = `${artifacts}edited.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(gcode).toMatch(/^; machine_start_gcode = G28$/m);
  expect(JSON.stringify(config.different_settings_to_system)).toContain("machine_start_gcode");

  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", /Bambu Lab P1S/);
  expect(await draftKeys(page)).toEqual([]);

  await savePrinterAs(page, "Bambu Lab P1S 0.4 nozzle", "Printer A");
  await expect(printer).toHaveAttribute("title", "Printer A", { timeout: 60_000 });
  await savePrinterAs(page, "Printer A", "Printer B");
  await expect(printer).toHaveAttribute("title", "Printer B", { timeout: 60_000 });
  await savePrinterAs(page, "Printer B", "Printer C");
  await expect(printer).toHaveAttribute("title", "Printer C", { timeout: 60_000 });

  await printer.click();
  await page.getByRole("option", { name: "Printer B", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Printer B", { timeout: 60_000 });
  await deletePrinterPreset(page, "Printer B");
  await expect(printer).toHaveAttribute("title", "Bambu Lab P1S 0.4 nozzle", { timeout: 60_000 });

  await savePrinterAs(page, "Bambu Lab P1S 0.4 nozzle", "Z Detached A", { detach: true });
  await expect(printer).toHaveAttribute("title", "Z Detached A", { timeout: 60_000 });
  await savePrinterAs(page, "Z Detached A", "Z Detached B", { detach: true });
  await expect(printer).toHaveAttribute("title", "Z Detached B", { timeout: 60_000 });
  await savePrinterAs(page, "Z Detached B", "Z Detached C", { detach: true });
  await expect(printer).toHaveAttribute("title", "Z Detached C", { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Z Detached B", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Z Detached B", { timeout: 60_000 });
  await deletePrinterPreset(page, "Z Detached B");
  await expect(printer).toHaveAttribute("title", "Z Detached C", { timeout: 60_000 });
  await deletePrinterPreset(page, "Z Detached C");
  await expect(printer).toHaveAttribute("title", "Z Detached A", { timeout: 60_000 });
});

const h2cFixture = `${root}tests/parity/h2c-auto-flush-hybrid/control.3mf`;
const select = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const card = (page: Page, title: string) => page.getByRole("group", { name: title, exact: true });
const nozzleFilaments = (page: Page, nozzle: string) =>
  card(page, nozzle)
    .getByRole("button")
    .evaluateAll((buttons) => buttons.map((button) => button.textContent!.trim()));

test("H2C Save As keeps flow types, manual map, nozzle counts and selection; Delete returns to base", async ({
  page,
}) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}h2d/`;
  mkdirSync(work, { recursive: true });
  await openProject(page, h2cFixture);
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab H2C", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", "Bambu Lab H2C 0.4 nozzle", { timeout: 60_000 });
  await select(page, "Right Nozzle flow").selectOption("High Flow");
  const grouping = page.getByRole("radiogroup", { name: "Filament grouping" });
  await grouping.getByRole("radio", { name: /Custom Mode/ }).check();
  await page.getByRole("button", { name: "Move filament 1 to the right nozzle" }).click();
  await card(page, "Right Nozzle").getByRole("button", { name: "Edit nozzle count", exact: true }).click();
  const countDialog = page.getByRole("dialog", { name: "Set nozzle count", exact: true });
  await expect(countDialog).toBeVisible();
  await countDialog.getByRole("combobox").first().selectOption("3");
  await countDialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(countDialog).toHaveCount(0);
  const rightLegend = (await card(page, "Right Nozzle").locator("legend").textContent())!;
  const rightFilaments = await nozzleFilaments(page, "Right Nozzle");
  const leftFilaments = await nozzleFilaments(page, "Left Nozzle");
  const processTitle = await page.getByRole("button", { name: "Process preset", exact: true }).getAttribute("title");
  const filamentTitles = await page
    .getByRole("button", { name: /^Filament \d+ preset$/ })
    .evaluateAll((buttons) => buttons.map((button) => button.getAttribute("title")));

  await savePrinterAs(page, "Bambu Lab H2C 0.4 nozzle", "H2C Copy");
  await expect(printer).toHaveAttribute("title", "H2C Copy", { timeout: 60_000 });
  await expect(select(page, "Left Nozzle flow")).toHaveValue("Standard");
  await expect(select(page, "Right Nozzle flow")).toHaveValue("High Flow");
  await expect(grouping.getByRole("radio", { name: /Custom Mode/ })).toBeChecked();
  expect(await nozzleFilaments(page, "Left Nozzle")).toEqual(leftFilaments);
  expect(await nozzleFilaments(page, "Right Nozzle")).toEqual(rightFilaments);
  expect(rightFilaments.length).toBeGreaterThan(0);
  await expect(card(page, "Right Nozzle").locator("legend")).toHaveText(rightLegend);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveAttribute(
    "title",
    processTitle!,
  );
  expect(
    await page
      .getByRole("button", { name: /^Filament \d+ preset$/ })
      .evaluateAll((buttons) => buttons.map((button) => button.getAttribute("title"))),
  ).toEqual(filamentTitles);
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!));
  expect(stored.nozzleVolumeTypes["Bambu Lab H2C 0.4 nozzle"]).toEqual(["Standard", "High Flow"]);
  expect(stored.nozzleVolumeTypes["H2C Copy"]).toBeUndefined();

  await deletePrinterPreset(page, "H2C Copy");
  await expect(printer).toHaveAttribute("title", "Bambu Lab H2C 0.4 nozzle", { timeout: 60_000 });
});
