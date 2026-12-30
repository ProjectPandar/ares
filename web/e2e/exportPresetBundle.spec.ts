import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PRESET = `${repositoryRoot}tests/presets/My X1C 0.4 nozzle.orca_printer`;
const BED_STL = `${repositoryRoot}tests/parity/stl-exact-repeated-corners/clean.stl`;
const artifacts = `${repositoryRoot}target/web-e2e/export-preset-bundle/`;

test.use({ firstRunConfig: false });

async function seedConfig(page: Page) {
  await page.addInitScript(() => {
    if (localStorage.getItem("ares.config") === null) {
      localStorage.setItem(
        "ares.config",
        JSON.stringify({
          version: 1,
          theme: "dark",
          mode: "simple",
          gcodeWindow: true,
          installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
          printer: null,
          printers: {},
          installedFilaments: [],
          nozzleVolumeTypes: {},
          preferredFilamentMapMode: "Auto For Flush",
        }),
      );
    }
  });
}

function plainPrinter(name = "My X1C 0.4 nozzle", edits: Record<string, string> = {}) {
  const source = unzipSync(readFileSync(PRESET))["printer/My X1C 0.4 nozzle.json"];
  const printer = JSON.parse(strFromU8(source!)) as Record<string, string>;
  printer.name = name;
  printer.printer_settings_id = name;
  Object.assign(printer, edits);
  const path = `${artifacts}${name}.json`;
  writeFileSync(path, JSON.stringify(printer, null, 2));
  return path;
}

async function importFiles(page: Page, files: string[]) {
  await page.getByTestId("preset-import-input").setInputFiles(files);
}

async function selectPrinter(page: Page, name: string) {
  const button = page.getByRole("button", { name: "Printer preset", exact: true });
  const option = page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("option", { name, exact: true });
  await expect
    .poll(
      async () => {
        await button.click();
        const shown = await option.count();
        await page.keyboard.press("Escape");
        return shown;
      },
      { timeout: 30_000 },
    )
    .toBe(1);
  await button.click();
  await option.click();
  await expect(button).toHaveText(name);
}

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export Preset Bundle…", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Export Preset Bundle" });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function exportOnce(page: Page, dialog: Locator) {
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog.getByRole("button", { name: "OK", exact: true }).click(),
  ]);
  await download.saveAs(`${artifacts}${download.suggestedFilename()}`);
  return download.suggestedFilename();
}

test("the Export Preset Bundle dialog starts empty and exports the checked printer bundle", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await seedConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFiles(page, [plainPrinter()]);
  await selectPrinter(page, "My X1C 0.4 nozzle");

  const dialog = await openDialog(page);
  await expect(dialog).toContainText("Please select a preset type you want to export");
  for (const label of [
    "Printer config bundle(.orca_printer)",
    "Filament bundle(.orca_filament)",
    "Printer presets(.zip)",
    "Filament presets(.zip)",
    "Process presets(.zip)",
  ]) {
    await expect(dialog.getByRole("radio", { name: new RegExp(label.replace(/[()]/g, "\\$&")) })).toBeVisible();
  }
  const bed = dialog.getByRole("checkbox", { name: "Include custom bed texture and model" });
  await expect(bed).toBeChecked();
  await expect(bed).toBeDisabled();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Please select at least one printer or filament.");

  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  await expect(bed).toBeEnabled();
  await expect(dialog).toContainText("User presets");
  const printer = dialog.getByRole("checkbox", { name: "My X1C 0.4 nozzle", exact: true });
  await expect(printer).toBeVisible();
  await printer.check();
  expect(await exportOnce(page, dialog)).toBe("My X1C 0.4 nozzle.orca_printer");
  expect(readFileSync(`${artifacts}My X1C 0.4 nozzle.orca_printer`).length).toBeGreaterThan(0);
  await expect(dialog).toHaveCount(0);
});

test("Cancel closes the dialog and writes nothing", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await seedConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFiles(page, [plainPrinter()]);
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  const dialog = await openDialog(page);
  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  await dialog.getByRole("checkbox", { name: "My X1C 0.4 nozzle", exact: true }).check();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(downloads).toEqual([]);
});

test("two selected printer bundles download one archive each", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await seedConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFiles(page, [plainPrinter(), plainPrinter("Second X1C")]);
  const dialog = await openDialog(page);
  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  await dialog.getByRole("checkbox", { name: "My X1C 0.4 nozzle", exact: true }).check();
  await dialog.getByRole("checkbox", { name: "Second X1C", exact: true }).check();
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => downloads.length).toBe(2);
  expect(new Set(downloads)).toEqual(new Set(["My X1C 0.4 nozzle.orca_printer", "Second X1C.orca_printer"]));
});

test("a failing preset shows its error and keeps the dialog open", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await seedConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFiles(page, [plainPrinter("Broken Printer", { printable_height: "not-a-number" })]);
  const dialog = await openDialog(page);
  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  const broken = dialog.getByRole("checkbox", { name: "Broken Printer", exact: true });
  await expect(broken).toBeVisible();
  await broken.check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  writeFileSync(`${artifacts}broken-error.txt`, (await dialog.getByRole("alert").textContent()) ?? "");
  await expect(dialog).toBeVisible();
});

test("an imported bed model survives reload and stays in the exported bundle", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  const source = unzipSync(readFileSync(PRESET));
  const printer = JSON.parse(strFromU8(source["printer/My X1C 0.4 nozzle.json"]!)) as Record<string, unknown>;
  printer.bed_custom_model = "bed/0/model.stl";
  source["printer/My X1C 0.4 nozzle.json"] = strToU8(JSON.stringify(printer, null, 2));
  const structure = JSON.parse(strFromU8(source["bundle_structure.json"]!)) as Record<string, unknown>;
  structure.printer_asset = { "printer/My X1C 0.4 nozzle.json": { bed_custom_model: "bed/0/model.stl" } };
  source["bundle_structure.json"] = strToU8(JSON.stringify(structure));
  const bed = readFileSync(BED_STL);
  source["bed/0/model.stl"] = new Uint8Array(bed);
  const bundle = `${artifacts}bed-printer.orca_printer`;
  writeFileSync(bundle, zipSync(source));
  await seedConfig(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await importFiles(page, [bundle]);
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const stored = await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-bed-files", 1);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    const value = await new Promise<Uint8Array | undefined>((resolve, reject) => {
      const request = db.transaction("files", "readonly").objectStore("files").get("bed/0/model.stl");
      request.onsuccess = () => resolve(request.result instanceof Uint8Array ? request.result : undefined);
      request.onerror = () => reject(request.error);
    });
    db.close();
    return value ? Array.from(value) : null;
  });
  expect(stored).toEqual(Array.from(bed));
  await importFiles(page, [plainPrinter("Bed User", { bed_custom_model: "bed/0/model.stl" })]);
  const dialog = await openDialog(page);
  await dialog.getByRole("radio", { name: /Printer config bundle/ }).check();
  await dialog.getByRole("checkbox", { name: "Bed User", exact: true }).check();
  const name = await exportOnce(page, dialog);
  const exported = unzipSync(readFileSync(`${artifacts}${name}`));
  expect(Buffer.from(exported["bed/0/model.stl"]!)).toEqual(bed);
});

function normalizeManifest(bytes: Uint8Array) {
  const value = JSON.parse(strFromU8(bytes)) as Record<string, unknown>;
  if (typeof value.bundle_id === "string") {
    value.bundle_id = value.bundle_id.replace(/^(offline_|_)/, "").replace(/_[0-9]{14}$/, "_TIME");
  }
  if ("version" in value) value.version = "";
  for (const key of ["printer_config", "filament_config", "process_config"]) {
    if (Array.isArray(value[key])) value[key] = [...(value[key] as string[])].sort();
  }
  return value;
}

function compareArchive(name: string, nativePath: string) {
  const actual = unzipSync(readFileSync(`${artifacts}${name}`));
  const expected = unzipSync(readFileSync(nativePath));
  expect(Object.keys(actual).sort()).toEqual(Object.keys(expected).sort());
  for (const member of Object.keys(expected)) {
    if (member === "bundle_structure.json") {
      expect(normalizeManifest(actual[member]!)).toEqual(normalizeManifest(expected[member]!));
    } else if (member.endsWith(".json")) {
      expect(Buffer.from(actual[member]!)).toEqual(Buffer.from(expected[member]!));
    } else {
      expect(Buffer.from(actual[member]!)).toEqual(Buffer.from(expected[member]!));
    }
  }
}

test("all five kinds match the original's archive for the same choice", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const fixture = `${repositoryRoot}tests/parity/preset-export/`;
  const printer = JSON.parse(readFileSync(`${fixture}user/machine/My Printer.json`, "utf8")) as Record<string, string>;
  await seedConfig(page);
  const texture = readFileSync(`${fixture}beds/texture.PNG`);
  const model = readFileSync(`${fixture}beds/model.stl`);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.evaluate(
    async ({ textureValue, modelValue, textureBytes, modelBytes }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const request = indexedDB.open("ares-bed-files", 1);
        request.onupgradeneeded = () => request.result.createObjectStore("files");
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
      await new Promise<void>((resolve, reject) => {
        const transaction = db.transaction("files", "readwrite");
        transaction.objectStore("files").put(Uint8Array.from(textureBytes), textureValue);
        transaction.objectStore("files").put(Uint8Array.from(modelBytes), modelValue);
        transaction.oncomplete = () => resolve();
        transaction.onerror = () => reject(transaction.error);
      });
      db.close();
    },
    {
      textureValue: printer.bed_custom_texture,
      modelValue: printer.bed_custom_model,
      textureBytes: Array.from(texture),
      modelBytes: Array.from(model),
    },
  );
  const userFiles = [
    "user/machine/My Printer.json",
    "user/machine/No Bed Printer.json",
    "user/filament/My PLA @BBL X1C.json",
    "user/filament/My PLA Variant @BBL X1C.json",
    "user/filament/Other PLA @BBL X1C.json",
    "user/process/My Process.json",
    "user/process/My Other Process.json",
  ].map((file) => `${fixture}${file}`);
  await importFiles(page, userFiles);
  await selectPrinter(page, "My Printer");
  const checkAll = async (dialog: Locator) => {
    await expect.poll(async () => (await dialog.getByRole("checkbox").all()).length).toBeGreaterThan(1);
    for (const box of await dialog.getByRole("checkbox").all()) {
      if (await box.isEnabled()) await box.check();
    }
  };
  const cases: { label: string; kind: RegExp; native: string; pick: (dialog: Locator) => Promise<void> }[] = [
    {
      label: "printer_bundle",
      kind: /Printer config bundle/,
      native: `${fixture}native/printer/My Printer.orca_printer`,
      pick: async (dialog) => {
        const box = dialog.getByRole("checkbox", { name: "My Printer", exact: true });
        await expect(box).toBeVisible();
        await box.check();
      },
    },
    {
      label: "filament_bundle",
      kind: /Filament bundle/,
      native: `${fixture}native/filament/My PLA.orca_filament`,
      pick: async (dialog) => {
        const box = dialog.getByRole("checkbox", { name: "My PLA", exact: true });
        await expect(box).toBeVisible();
        await box.check();
      },
    },
    {
      label: "printer_presets",
      kind: /Printer presets/,
      native: `${fixture}native/printer-presets/Printer presets.zip`,
      pick: checkAll,
    },
    {
      label: "filament_presets",
      kind: /Filament presets/,
      native: `${fixture}native/filament-presets/Filament presets.zip`,
      pick: checkAll,
    },
    {
      label: "process_presets",
      kind: /Process presets/,
      native: `${fixture}native/process-presets/Process presets.zip`,
      pick: checkAll,
    },
  ];
  for (const item of cases) {
    const dialog = await openDialog(page);
    await dialog.getByRole("radio", { name: item.kind }).check();
    await item.pick(dialog);
    await page.screenshot({ path: `${artifacts}browser-${item.label}.png` });
    const name = await exportOnce(page, dialog);
    compareArchive(name, item.native);
  }
});
