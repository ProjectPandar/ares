import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cube = readFileSync(`${root}tests/parity/cube10.stl`);
const PRISMS = `${root}tests/parity/arachne/default-prisms.3mf`;

function part(name: string, scale: readonly number[], offset: readonly number[]) {
  const bytes = Buffer.from(cube);
  for (let facet = 84; facet < bytes.length; facet += 50) {
    for (let vertex = facet + 12; vertex < facet + 48; vertex += 12) {
      for (let axis = 0; axis < 3; axis++) {
        const position = vertex + axis * 4;
        bytes.writeFloatLE(bytes.readFloatLE(position) * scale[axis] + offset[axis], position);
      }
    }
  }
  for (let facet = 84; facet < bytes.length; facet += 50) {
    const first = Buffer.from(bytes.subarray(facet + 12, facet + 24));
    bytes.copy(bytes, facet + 12, facet + 24, facet + 36);
    first.copy(bytes, facet + 24);
    const points = [12, 24, 36].map((vertexOffset) =>
      [0, 4, 8].map((axis) => bytes.readFloatLE(facet + vertexOffset + axis)),
    );
    const a = points[1].map((value, axis) => value - points[0][axis]);
    const b = points[2].map((value, axis) => value - points[0][axis]);
    const normal = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const length = Math.hypot(...normal);
    normal.forEach((value, axis) => bytes.writeFloatLE(value / length, facet + axis * 4));
  }
  return { name, bytes };
}

const base = part("base.stl", [0.8, 0.3, 0.2], [0, 0, 0]);
const upper = part("upper.stl", [0.3, 0.8, 0.2], [12, 4, 2]);
const tallBase = part("base.stl", [0.8, 0.3, 1], [0, 0, 1]);
const tallUpper = part("upper.stl", [0.3, 0.8, 1], [12, 4, 5]);

type SavedObject = { name: string; parts: { name: string; matrix: number[] }[] };

function savedLoadedObjects(path: string): SavedObject[] {
  const entries = unzipSync(readFileSync(path));
  const settings = strFromU8(entries["Metadata/model_settings.config"]);
  const objects: SavedObject[] = [];
  for (const [, id, body] of settings.matchAll(/<object id="(\d+)"[^>]*>([\s\S]*?)<\/object>/g)) {
    void id;
    const name = /<metadata key="name" value="([^"]*)"\/>/.exec(body)?.[1] ?? "";
    const parts = [...body.matchAll(/<part id="\d+"[^>]*>([\s\S]*?)<\/part>/g)].map(([, partBody]) => ({
      name: /<metadata key="name" value="([^"]*)"\/>/.exec(partBody)?.[1] ?? "",
      matrix: /<metadata key="matrix" value="([^"]*)"\/>/.exec(partBody)?.[1].trim().split(/\s+/).map(Number) ?? [],
    }));
    if (parts.some(({ name: partName }) => partName === "base.stl" || partName === "upper.stl")) {
      objects.push({ name, parts });
    }
  }
  return objects;
}

function translation(matrix: readonly number[]) {
  return [matrix[3], matrix[7], matrix[11]];
}

async function batch(page: Page, files: { name: string; bytes: Buffer }[], yes: boolean, autoDrop: boolean) {
  await page
    .getByTestId("import-input")
    .setInputFiles(files.map(({ name, bytes: buffer }) => ({ name, buffer, mimeType: "model/stl" })));
  const dialog = page.getByRole("dialog", { name: "An object with multiple parts was detected", exact: true });
  await expect(dialog).toBeVisible();
  if (!autoDrop) await dialog.getByRole("checkbox", { name: "Auto-Drop", exact: true }).uncheck();
  await dialog.getByRole("button", { name: yes ? "Yes" : "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openWithPresets(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog");
  await wizard.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await wizard.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  await choose(page, "mouse", "Printer preset", "System presets", PRESETS.printer);
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

const cases = [
  { label: "Yes", yes: true, autoDrop: true, files: [base, upper], delta: [12, 4, 2] },
  { label: "No", yes: false, autoDrop: true, files: [base, upper] },
  { label: "Auto-Drop off + Yes", yes: true, autoDrop: false, files: [tallBase, tallUpper], delta: [12, 4, 4] },
  { label: "Auto-Drop off + No", yes: false, autoDrop: false, files: [tallBase, tallUpper] },
];

test("the same two files on an empty page and on a page with a project save equal names and part matrices", async ({
  page,
}, testInfo) => {
  test.setTimeout(300_000);
  for (const [index, entry] of cases.entries()) {
    await openWithPresets(page);
    await batch(page, entry.files, entry.yes, entry.autoDrop);
    const emptyPath = testInfo.outputPath(`empty-${index}.3mf`);
    await downloadProjectFile(page, emptyPath);
    const emptyObjects = savedLoadedObjects(emptyPath);
    expect(emptyObjects.length).toBeGreaterThan(0);

    await openWithPresets(page);
    await page.getByTestId("import-input").setInputFiles(PRISMS);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText("3");
    await batch(page, entry.files, entry.yes, entry.autoDrop);
    const projectPath = testInfo.outputPath(`project-${index}.3mf`);
    await downloadProjectFile(page, projectPath);
    const projectObjects = savedLoadedObjects(projectPath);

    expect({ label: entry.label, objects: emptyObjects }).toEqual({
      label: entry.label,
      objects: projectObjects,
    });
    if (entry.yes) {
      expect(emptyObjects).toHaveLength(1);
      const parts = emptyObjects[0].parts.filter(({ name }) => name === "base.stl" || name === "upper.stl");
      expect(parts).toHaveLength(2);
      const basePart = parts.find(({ name }) => name === "base.stl")!;
      const upperPart = parts.find(({ name }) => name === "upper.stl")!;
      const distance = translation(upperPart.matrix).map((value, axis) => value - translation(basePart.matrix)[axis]);
      distance.forEach((value, axis) => expect(value).toBeCloseTo(entry.delta![axis], 4));
      expect(emptyObjects[0].name).toBe("base");
    } else {
      expect(emptyObjects.map(({ name }) => name).sort()).toEqual(["base.stl", "upper.stl"]);
    }
  }
});
