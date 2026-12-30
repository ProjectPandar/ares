import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, project, saveProject, slicePlate } from "./mixedFilamentProject";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/printer-editor/`;

interface StateProbe {
  setPrinterOverride(key: string, value: unknown, original: unknown): void;
  savePrinterAs(source: string, name: string): Promise<void>;
  deletePrinterPreset(name: string): Promise<void>;
  printerDraft(): Record<string, unknown>;
  presetEdits(): Promise<unknown>;
}

const savePrinterAs = (page: Page, source: string, name: string) =>
  page.evaluate(
    ([from, to]) => (window as unknown as { aresStateProbe: StateProbe }).aresStateProbe.savePrinterAs(from!, to!),
    [source, name] as const,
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
  await expect(printer).toHaveAttribute("title", "Printer C", { timeout: 60_000 });
});
