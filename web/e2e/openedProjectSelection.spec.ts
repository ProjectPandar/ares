import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installBambu, openFile, openProject, saveProject, slicePlate, status } from "./mixedFilamentProject";
import { expectNative } from "./presetDraftNative";
import { choose } from "./presetSliceHelpers";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/opened-project-selection/`;
const fixture = (name: string) => `${root}tests/parity/opened-preset-selection/${name}`;
const P1 = `${root}tests/parity/mixed-filament-runtime/physical-control.3mf`;
const OWN = fixture("own-printer-my-x1c.3mf");
const P2 = fixture("p2-no-list.3mf");
const P2_LIST = fixture("p2-list.3mf");
const P3 = fixture("p3-missing-printer.3mf");

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

async function expectBoxes(page: Page, boxes: [string, string, string, ...string[]]) {
  await expect(combo(page, "Printer preset")).toHaveText(boxes[0]);
  await expect(combo(page, "Process preset")).toHaveText(boxes[1]);
  for (const [index, name] of boxes.slice(2).entries()) {
    await expect(combo(page, `Filament ${index + 1} preset`)).toHaveText(name);
  }
}

async function groups(page: Page, name: string) {
  await combo(page, name).click();
  const list = page.getByRole("listbox", { name, exact: true });
  const value = await list.evaluate((element) =>
    [...element.querySelectorAll(":scope > [role=group]")].map((group) => ({
      title: group.getAttribute("aria-label")!,
      options: [...group.querySelectorAll(":scope > [role=option]")].map((option) => option.textContent!),
      submenus: [...group.querySelectorAll(":scope > [role=group]")].map((submenu) => [
        submenu.getAttribute("aria-label")!,
        [...submenu.querySelectorAll("[role=option]")].map((option) => option.textContent!),
      ]),
    })),
  );
  await page.keyboard.press("Escape");
  return value;
}

test("a) opened project boxes and stars follow the original window", async ({ page }) => {
  await installBambu(page);
  await openFile(page, P1);
  await expectBoxes(page, [
    "Bambu Lab X1 Carbon",
    "0.20mm Standard @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
  await openFile(page, P2);
  await expectBoxes(page, [
    "Bambu Lab X1 Carbon",
    "0.20mm Standard @BBL X1C",
    "* P2 PLA",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
  await openFile(page, P2_LIST, { discard: true });
  await expectBoxes(page, [
    "Bambu Lab X1 Carbon",
    "* 0.20mm Standard @BBL X1C",
    "* P2 PLA",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
  await openFile(page, OWN, { discard: true });
  await expectBoxes(page, [
    "My X1C",
    "0.20mm Standard @BBL X1C",
    "* P2 PLA",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
});

test("b) opened project lists the project presets and the same system groups as a new project", async ({ page }) => {
  await openProject(page, P2_LIST);
  const process = await groups(page, "Process preset");
  expect(process.map(({ title }) => title)).toEqual(["System presets"]);
  expect(process[0].options).toContain("0.20mm Standard @BBL X1C");
  const filaments = await groups(page, "Filament 1 preset");
  expect(filaments.map(({ title }) => title)).toEqual(expect.arrayContaining(["Project presets", "System presets"]));
  expect(filaments.find(({ title }) => title === "Project presets")?.options).toContain("P2 PLA");
  const system = filaments.find(({ title }) => title === "System presets")!;
  expect(system.submenus.map(([vendor]) => vendor)).toEqual(expect.arrayContaining(["Bambu", "Generic"]));
  expect(system.submenus.flatMap(([, names]) => names)).toContain("Bambu PLA Basic @BBL X1C");
});

test("c) choosing another filament for slot 2 keeps slot 1 and the process edits and matches Native", async ({
  page,
}) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}c/`;
  mkdirSync(work, { recursive: true });
  await openProject(page, P2_LIST);
  await choose(page, "Filament 2 preset", "System presets", "Bambu PLA Matte @BBL X1C");
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(gcode).toMatch(/^; nozzle_temperature = 220,/m);
  expect(gcode).toMatch(/^; layer_height = 0\.3$/m);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  await expectNative(capture, saved, work);
});

test("d) untouched P2 with the list slices like Native", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}d/`;
  mkdirSync(work, { recursive: true });
  await openProject(page, P2_LIST);
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(gcode, "the slice export is written").toContain("; generated by OrcaSlicer Ares-");
  await expectNative(capture, P2_LIST, work);
});

test("e) save after c keeps the choices and reopening shows them", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}e/`;
  mkdirSync(work, { recursive: true });
  await openProject(page, P2_LIST);
  await choose(page, "Filament 2 preset", "System presets", "Bambu PLA Matte @BBL X1C");
  const saved = `${work}saved.3mf`;
  const config = await saveProject(page, saved);
  expect(config.filament_settings_id).toEqual(["P2 PLA", "Bambu PLA Matte @BBL X1C", "Bambu PLA Basic @BBL X1C"]);
  expect(config.layer_height).toBe("0.3");
  await openProject(page, saved);
  await expectBoxes(page, [
    "Bambu Lab X1 Carbon",
    "* 0.20mm Standard @BBL X1C",
    "* P2 PLA",
    "Bambu PLA Matte @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
});

test("f) P3 missing printer names its filaments although none fits", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "p3.3mf", mimeType: "application/octet-stream", buffer: readFileSync(P3) });
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(combo(page, "Printer preset")).toHaveText("Bambu Lab Not Installed 0.4 nozzle(p3.3mf)");
  await expect(combo(page, "Process preset")).toHaveText("0.20mm Standard @BBL X1C");
  // The original window shows an empty box (or another entry's name); Ares shows the slot's real filtered name.
  for (let slot = 1; slot <= 3; slot++)
    await expect(combo(page, `Filament ${slot} preset`)).toHaveText("Bambu PLA Basic @BBL X1C");
  await expect(status(page)).toHaveText("Ready to slice");
});

// tests/parity/opened-preset-selection/p2open-window.3mf is the original 2.5.5 window save:
// p2-list.3mf opened, both objects moved with the arrow key, saved with the disk icon.
test("g) untouched P2 with the list is saved like in the original window", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}g/`;
  mkdirSync(work, { recursive: true });
  await openProject(page, P2_LIST);
  const saved = `${work}saved.3mf`;
  const config = await saveProject(page, saved);
  const native = unzipSync(readFileSync(fixture("p2open-window.3mf")));
  const read = (entries: Record<string, Uint8Array>, name: string) => JSON.parse(strFromU8(entries[name]));
  const expected = read(native, "Metadata/project_settings.config");
  const differing = Object.keys(expected).filter(
    (key) => JSON.stringify(config[key]) !== JSON.stringify(expected[key]),
  );
  expect(differing).toEqual([]);
  const embedded = "Metadata/filament_settings_1.config";
  expect(read(unzipSync(readFileSync(saved)), embedded)).toEqual(read(native, embedded));
});

test("an opened project selects no object row", async ({ page }) => {
  await openProject(page, P2_LIST);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(
    page.getByTestId("object-list").locator('.object-row:not(.plate-row)[aria-selected="true"]'),
  ).toHaveCount(0);
});
