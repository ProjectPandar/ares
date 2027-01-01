import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fitObjects, poll, viewport } from "./measureFixture";
import { fresh, openProject, saveProject, slicePlate } from "./mixedFilamentProject";
import { expectNative } from "./presetDraftNative";

const crossing = readFileSync(new URL("../../tests/parity/mesh-boolean/crossing.3mf", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/mesh-boolean/", import.meta.url));
const x1cProject = readFileSync(new URL("../../tests/parity/damaged-self-index/one-x1c.3mf", import.meta.url));

function editEntries(source: Buffer, edit: (entries: Record<string, Uint8Array>) => void) {
  const entries = unzipSync(source);
  edit(entries);
  return Buffer.from(zipSync(entries));
}

// The crossing fixture's overlay with one triangle removed: an open shell for the warning notice.
const openCrossingProject = editEntries(crossing, (entries) => {
  const name = "3D/Objects/overlay-box.stl_2.model";
  const xml = strFromU8(entries[name]);
  const removed = xml.replace(/<triangle\b[^>]*\/>/, "");
  if (removed === xml) throw new Error("the crossing overlay has no triangle to remove");
  entries[name] = strToU8(removed);
});

// The crossing geometry in the X1C project of mixed filament specs, for the Native whole-G-code check.
const bblCrossing = editEntries(x1cProject, (entries) => {
  for (const name of Object.keys(entries)) {
    if (name.startsWith("3D/")) delete entries[name];
  }
  const cross = unzipSync(crossing);
  for (const [name, bytes] of Object.entries(cross)) {
    if (name.startsWith("3D/")) entries[name] = bytes;
  }
  entries["Metadata/model_settings.config"] = cross["Metadata/model_settings.config"];
});

const modifierCrossing = editEntries(crossing, (entries) => {
  const name = "Metadata/model_settings.config";
  const xml = strFromU8(entries[name]);
  const edited = xml.replace(
    'subtype="normal_part">\n      <metadata key="name" value="overlay-box.stl"/>',
    'subtype="modifier_part">\n      <metadata key="name" value="overlay-box.stl"/>',
  );
  if (edited === xml) throw new Error("the crossing overlay part was not found");
  entries[name] = strToU8(edited);
});

type Vec3 = [number, number, number];

async function worldClick(page: Page, point: Vec3) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
    position: Vec3;
    target: Vec3;
    up: Vec3;
    viewUp: Vec3;
    zoom: number;
  };
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const cross = (a: Vec3, b: Vec3): Vec3 => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const unit = (a: Vec3): Vec3 => {
    const length = Math.hypot(...a);
    return [a[0] / length, a[1] / length, a[2] / length];
  };
  const forward = unit(sub(camera.target, camera.position));
  const right = unit(cross(forward, camera.viewUp ?? camera.up));
  const up = cross(right, forward);
  const relative = sub(point, camera.position);
  const depth = dot(relative, forward);
  const tanY = Math.tan((35 * Math.PI) / 360) / camera.zoom;
  const tanX = tanY * (box.width / box.height);
  const ndcX = dot(relative, right) / (depth * tanX);
  const ndcY = dot(relative, up) / (depth * tanY);
  await page.mouse.click(box.x + ((ndcX + 1) / 2) * box.width, box.y + ((1 - ndcY) / 2) * box.height);
}

const BASE: Vec3 = [115, 125, 10];
const OVERLAY: Vec3 = [132, 120, 6];

function panel(page: Page) {
  return page.getByRole("region", { name: "Mesh Boolean", exact: true });
}

function row(page: Page, index: 0 | 1) {
  return panel(page).locator(".mesh-boolean-row").nth(index);
}

function gizmoButton(page: Page) {
  return page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Mesh Boolean", exact: true });
}

async function openCrossing(page: Page, name = "crossing.3mf", bytes: Uint8Array = crossing) {
  await openApp(page);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await importAppFixture(page, name, bytes);
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await expect(gizmoButton(page)).toBeEnabled();
  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await fitObjects(page);
}

async function pickBoth(page: Page) {
  await worldClick(page, BASE);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 0).locator(".mesh-boolean-name")).toHaveText("base-box.stl");
  await worldClick(page, OVERLAY);
  await expect(row(page, 1).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 1).locator(".mesh-boolean-name")).toHaveText("overlay-box.stl");
}

const volumeNames = async (page: Page) => (await uiProbe(page)).objects[0].volumes.map(({ name }) => name);

test("Mesh Boolean page picks two parts by click, applies one union and undoes it in one step", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page);
  await expect(panel(page).getByRole("tab", { name: "Union", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(panel(page).getByRole("tab", { name: "Difference", exact: true })).toBeVisible();
  await expect(panel(page).getByRole("tab", { name: "Intersection", exact: true })).toBeVisible();
  await expect(row(page, 0).getByRole("button", { name: "Select", exact: true })).toBeVisible();
  await expect(row(page, 1).getByRole("button", { name: "Select", exact: true })).toBeVisible();
  await expect(panel(page).locator(".mesh-boolean-operate")).toBeDisabled();

  // Clicking the same part twice clears Part 1 (the real window's set_tool_volume rule).
  await worldClick(page, BASE);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await worldClick(page, BASE);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("Select");
  await expect(row(page, 1).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 1).locator(".mesh-boolean-name")).toHaveText("base-box.stl");
  await row(page, 0).getByRole("button", { name: "Select", exact: true }).click();
  await pickBoth(page);

  // Picking does not deselect on an empty canvas click (the measure-style guard).
  await worldClick(page, [150, 140, 10]);
  await expect(panel(page)).toBeVisible();
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 1).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(gizmoButton(page)).toHaveAttribute("aria-pressed", "true");

  // Delete input is offered for Difference and Intersection only.
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).toBeVisible();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).not.toBeChecked();
  await expect(panel(page).locator(".mesh-boolean-operate")).toHaveText("Difference");
  await panel(page).getByLabel("Delete input", { exact: true }).check();
  await panel(page).getByRole("tab", { name: "Intersection", exact: true }).click();
  await expect(panel(page).locator(".mesh-boolean-operate")).toHaveText("Intersection");
  await expect(panel(page).getByLabel("Delete input", { exact: true })).toBeVisible();
  await panel(page).getByRole("tab", { name: "Union", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).toHaveCount(0);
  await expect(panel(page).locator(".mesh-boolean-operate")).toHaveText("Union");

  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - union"]);
  await expect(panel(page)).toBeVisible();
  await expect(row(page, 0).getByRole("button", { name: "Select", exact: true })).toBeVisible();
  await expect(row(page, 1).getByRole("button", { name: "Select", exact: true })).toBeVisible();

  // One Undo brings back both the source and the tool, and closes the tool like the real window.
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toHaveCount(0);

  // Reopening the tool starts at Union with empty choices.
  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByRole("tab", { name: "Union", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(row(page, 0).getByRole("button", { name: "Select", exact: true })).toBeVisible();
});

test("Mesh Boolean page clears Part 2 when its part is chosen as Part 1", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page);
  await pickBoth(page);
  await row(page, 0).locator(".mesh-boolean-select").click();
  await worldClick(page, OVERLAY);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 0).locator(".mesh-boolean-name")).toHaveText("overlay-box.stl");
  await expect(row(page, 1).locator(".mesh-boolean-select")).toHaveText("Select");
});

test("Mesh Boolean page keeps asking for Part 2 after clearing Part 1", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page);
  await worldClick(page, BASE);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await row(page, 0).locator(".mesh-boolean-clear").click();
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("Select");
  await worldClick(page, OVERLAY);
  await expect(row(page, 0).locator(".mesh-boolean-select")).toHaveText("Select");
  await expect(row(page, 1).locator(".mesh-boolean-select")).toHaveText("1 selected");
  await expect(row(page, 1).locator(".mesh-boolean-name")).toHaveText("overlay-box.stl");
});

test("Mesh Boolean page remembers Delete input across closing the tool", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page);
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await panel(page).getByLabel("Delete input", { exact: true }).check();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).toBeChecked();
  await panel(page).getByRole("tab", { name: "Intersection", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).not.toBeChecked();
});

test("Mesh Boolean page applies difference with and without Delete input, and intersection", async ({ page }) => {
  test.setTimeout(240_000);
  await openCrossing(page);
  await pickBoth(page);
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - difference", "overlay-box.stl"]);
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toHaveCount(0);

  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await pickBoth(page);
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).not.toBeChecked();
  await panel(page).getByLabel("Delete input", { exact: true }).check();
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - difference"]);
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toHaveCount(0);

  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await pickBoth(page);
  await panel(page).getByRole("tab", { name: "Intersection", exact: true }).click();
  await expect(panel(page).getByLabel("Delete input", { exact: true })).not.toBeChecked();
  await panel(page).getByLabel("Delete input", { exact: true }).check();
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - intersection"]);
});

test("Mesh Boolean page takes a modifier part as Part 2", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page, "crossing-modifier.3mf", new Uint8Array(modifierCrossing));
  await pickBoth(page);
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - union"]);
});

test("Mesh Boolean page reports an open input as a warning and closing the tool closes it", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page, "crossing-open.3mf", new Uint8Array(openCrossingProject));
  await pickBoth(page);
  await panel(page).locator(".mesh-boolean-operate").click();
  await expect(page.getByTestId("mesh-boolean-warning")).toContainText(
    "Unable to perform boolean operation on selected parts",
  );
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).locator(".mesh-boolean-operate")).toBeEnabled();
  // ARD-0142: User-approved divergence: an open input mesh (2027-01-01): Undo offers no new step.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  await expect(page.getByTestId("mesh-boolean-warning")).toHaveCount(0);
});

test("Mesh Boolean page closes the tool after undoing Union and Difference", async ({ page }) => {
  test.setTimeout(180_000);
  await openCrossing(page);
  await pickBoth(page);
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - union"]);
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toHaveCount(0);

  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await fitObjects(page);
  await pickBoth(page);
  await panel(page).getByRole("tab", { name: "Difference", exact: true }).click();
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - difference", "overlay-box.stl"]);
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => volumeNames(page)).toEqual(["base-box.stl", "overlay-box.stl"]);
  await expect(panel(page)).toHaveCount(0);
});

test("Mesh Boolean page union saved project slices like OrcaSlicer as a whole", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh(artifacts, "native");
  const input = `${work}crossing-x1c.3mf`;
  writeFileSync(input, bblCrossing);
  await openProject(page, input);
  const notice = page.getByRole("dialog", { name: /was loaded, but some values were not recognized/ });
  await expect(notice).toBeVisible();
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page.keyboard.press("b");
  await expect(panel(page)).toBeVisible();
  await fitObjects(page);
  await pickBoth(page);
  await panel(page).locator(".mesh-boolean-operate").click();
  await poll(() => volumeNames(page)).toEqual(["base-box.stl - union"]);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const capture = `${work}plate_1.gcode`;
  await slicePlate(page, capture);
  await expectNative(capture, saved, work);
});
