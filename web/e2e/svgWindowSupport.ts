import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { openApp } from "./platerOpsOracle";

export const PRISM = fileURLToPath(new URL("../../tests/parity/print-object-centering/single.3mf", import.meta.url));
export const STAR = `<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M10 1 L12.6 7.2 L19.3 7.8 L14.2 12.2 L15.8 18.8 L10 15.3 L4.2 18.8 L5.8 12.2 L0.7 7.8 L7.4 7.2 Z" fill="#2f6fbe"/></svg>`;
export const SQUARE = `<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="1" y="1" width="8" height="8" fill="#333"/></svg>`;
export const WARN = `<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M2 2 H18 V18 H2 Z" fill="#b33" opacity="0.4"/><path d="M4 10 H16" fill="none" stroke="#222" stroke-width="0.001"/></svg>`;

export const panel = (page: Page) => page.getByRole("region", { name: "SVG", exact: true });
export const objectList = (page: Page) => page.getByTestId("object-list");
export const objectRow = (page: Page, text: string) =>
  objectList(page).locator(".object-row").filter({ hasText: text }).first();
export const partRow = (page: Page, text: string) =>
  objectList(page).locator(".object-row.object-part").filter({ hasText: text }).first();
export const fileMenu = (page: Page) => page.getByRole("menu", { name: "File options" });

export function config(saved: string) {
  return strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
}

export async function acceptProjectDialog(page: Page) {
  const open = page.getByRole("dialog", { name: "Load 3MF" }).getByRole("button", { name: "Open as project" });
  try {
    await open.waitFor({ state: "visible", timeout: 3000 });
    await open.click();
  } catch {}
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

export async function importProject(page: Page, name: string, bytes: Uint8Array) {
  await page.getByTestId("import-input").setInputFiles({
    name,
    mimeType: "application/octet-stream",
    buffer: Buffer.from(bytes),
  });
  await acceptProjectDialog(page);
}

export async function openPrism(page: Page) {
  await openApp(page);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  const entries = unzipSync(new Uint8Array(readFileSync(PRISM)));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"]));
  settings.thumbnails = "";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  await importProject(page, "single.3mf", zipSync(entries));
}

export async function clickEmptyBed(page: Page, button: "left" | "right" = "left") {
  const box = await page.locator('[data-testid="viewport"]:visible').boundingBox();
  if (!box) throw new Error("no viewport");
  await page.mouse.click(box.x + box.width * 0.16, box.y + box.height * 0.82, { button });
}

export async function chooseSvg(page: Page, trigger: () => Promise<void>, name: string, svg: string) {
  const chooserPromise = page.waitForEvent("filechooser");
  await trigger();
  const chooser = await chooserPromise;
  await chooser.setFiles({ name, mimeType: "image/svg+xml", buffer: Buffer.from(svg) });
}

export async function addSvgObject(page: Page, name: string, svg: string) {
  await clickEmptyBed(page, "right");
  const menu = page.getByRole("menu", { name: "Default menu" });
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await chooseSvg(
    page,
    () => page.getByRole("menu", { name: "Add Primitive" }).getByRole("menuitem", { name: "SVG", exact: true }).click(),
    name,
    svg,
  );
  await expect(panel(page)).toBeVisible();
}

export async function addSvgPart(
  page: Page,
  type: "Add Part" | "Add Negative Part" | "Add Modifier",
  name: string,
  svg: string,
) {
  await objectRow(page, "cube10.stl").click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: type, exact: true }).click();
  await chooseSvg(page, () => menu.getByRole("menuitem", { name: "SVG", exact: true }).click(), name, svg);
  await expect(panel(page)).toBeVisible();
}

export async function commitNumber(input: Locator, value: string) {
  await input.fill(value);
  await input.press("Enter");
}
