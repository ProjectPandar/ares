import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, openWizard, fillFirstPage, finishWizard } from "./createPrinterPage";
import { countColor } from "./bedPixels";

const root = fileURLToPath(new URL("../../", import.meta.url));
const MODEL = readFileSync(`${root}tests/parity/cube10.stl`);
const LOGO = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>',
);
const optionValue = (name: string, bytes: Buffer) =>
  createHash("sha256").update(bytes).digest("hex").slice(0, 16) + "/" + name;

const stl = (name: string, size: number) => ({ name, mimeType: "model/stl", buffer: Buffer.alloc(size, 1) });

test("Create Printer names the chosen bed files and drops the old choice for a wrong ending", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  const model = dialog.locator(".field").filter({ hasText: "Hot Bed STL" });
  const texture = dialog.locator(".field").filter({ hasText: "Hot Bed SVG" });
  await expect(model).toContainText("Empty");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("My Bed.STL", 200));
  await expect(model).toContainText("My Bed.STL");
  await dialog.getByLabel("Hot Bed SVG", { exact: true }).setInputFiles({
    name: "logo.png",
    mimeType: "image/png",
    buffer: Buffer.alloc(50, 1),
  });
  await expect(texture).toContainText("logo.png");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("bed.obj", 200));
  await expect(dialog.getByRole("alert")).toContainText("Invalid file format.");
  await expect(model).toContainText("Empty");
  await expect(texture).toContainText("logo.png");
});

test("Create Printer accepts exactly 3 MB and refuses one byte more", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  const model = dialog.locator(".field").filter({ hasText: "Hot Bed STL" });
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("Exactly.STL", 3 * 1024 * 1024));
  await expect(model).toContainText("Exactly.STL");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("TooBig.STL", 3 * 1024 * 1024 + 1));
  await expect(model).toContainText("The file exceeds 3 MB, please import again.");
  await expect(model).not.toContainText("TooBig.STL");
});

test("Create Printer stores the bed files with the printer and draws them after a reload", async ({ page }) => {
  page.setDefaultTimeout(40_000);
  test.setTimeout(300_000);
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles({
    name: "My Bed.stl",
    mimeType: "model/stl",
    buffer: MODEL,
  });
  await dialog.getByLabel("Hot Bed SVG", { exact: true }).setInputFiles({
    name: "logo.svg",
    mimeType: "image/svg+xml",
    buffer: LOGO,
  });
  const databases = await page.evaluate(async () => (await indexedDB.databases()).map(({ name }) => name));
  expect(databases).not.toContain("ares-bed-files");
  await fillFirstPage(dialog);
  await finishWizard(page, dialog, 0);
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  const stored = await page.evaluate(() => {
    const raw = JSON.parse(localStorage.getItem("ares.machinePresets") ?? "null") as { documents: string[] };
    return raw.documents.map((text) => JSON.parse(text) as Record<string, unknown>);
  });
  const document = stored.find((item) => item.name === "Anycubic Anycubic Kobra 2 Max 0.4 nozzle")!;
  expect(document.bed_custom_model).toBe(optionValue("My Bed.stl", MODEL));
  expect(document.bed_custom_texture).toBe(optionValue("logo.svg", LOGO));
  const files = await page.evaluate(
    () =>
      new Promise<Record<string, number>>((resolve, reject) => {
        const request = indexedDB.open("ares-bed-files");
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result;
          const tx = db.transaction("files", "readonly");
          const result: Record<string, number> = {};
          const cursor = tx.objectStore("files").openCursor();
          cursor.onsuccess = () => {
            const entry = cursor.result;
            if (!entry) return resolve(result);
            const bytes = entry.value as ArrayBuffer | Uint8Array;
            result[String(entry.key)] = bytes instanceof Uint8Array ? bytes.length : bytes.byteLength;
            entry.continue();
          };
        };
      }),
  );
  expect(files).toEqual({
    [optionValue("My Bed.stl", MODEL)]: MODEL.length,
    [optionValue("logo.svg", LOGO)]: LOGO.length,
  });
  await page.keyboard.press("ControlOrMeta+1");
  await expect.poll(() => countColor(page, [255, 0, 0])).toBeGreaterThan(50);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Anycubic Kobra 2 Max");
  await page.keyboard.press("ControlOrMeta+1");
  await expect.poll(() => countColor(page, [255, 0, 0])).toBeGreaterThan(50);
});
