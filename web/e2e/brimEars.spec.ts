import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";

const work = fileURLToPath(new URL("../../target/web-e2e/brim-ears/", import.meta.url));

type Probe = {
  entries: [number, number][];
  visible: boolean[];
  selected: boolean[];
  errors: boolean[];
  radii: number[];
  newRadius: number;
  maxAngle: number;
  detectionRadius: number;
  detectionRadiusMax: number;
  selectionEmpty: boolean;
  invalidCount: number;
  brimNotPainted: boolean;
  hover: number | null;
  preview: [number, number] | null;
  drag: number | null;
  rectangle: { x0: number; y0: number; x1: number; y1: number } | null;
};

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Gizmos" });
const brimButton = (page: Page) => toolbar(page).getByRole("button", { name: "Brim Ears", exact: true });
const panel = (page: Page) => page.getByRole("region", { name: "Brim Ears", exact: true });

async function probe(page: Page): Promise<Probe> {
  const raw = await viewport(page).getAttribute("data-brim-ears");
  return JSON.parse(raw ?? "null") as Probe;
}

async function openBrimEars(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  const row = page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(brimButton(page)).toBeEnabled();
  await brimButton(page).click();
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => (await probe(page))?.entries).toBeDefined();
}

async function pagePoint(page: Page, local: [number, number]): Promise<[number, number]> {
  const box = (await viewport(page).boundingBox())!;
  return [box.x + local[0], box.y + local[1]];
}

async function findModelPoint(page: Page, avoid: [number, number][] = []): Promise<[number, number]> {
  const box = (await viewport(page).boundingBox())!;
  const xs = Array.from({ length: 21 }, (_, index) => 0.5 + (index - 10) * 0.0125);
  const ys = Array.from({ length: 21 }, (_, index) => 0.45 + (index - 10) * 0.0125);
  for (const fy of ys) {
    for (const fx of xs) {
      const x = Math.round(box.width * fx);
      const y = Math.round(box.height * fy);
      await page.mouse.move(box.x + x, box.y + y);
      const current = await probe(page);
      const point = current.preview;
      if (!point) continue;
      if (avoid.some(([ax, ay]) => Math.hypot(ax - point[0], ay - point[1]) < 12)) continue;
      return [point[0], point[1]];
    }
  }
  throw new Error("no model point under the cursor");
}

async function addEarAt(page: Page, point: [number, number]) {
  const before = (await probe(page)).entries.length;
  const [x, y] = await pagePoint(page, point);
  await page.mouse.click(x, y);
  await expect.poll(async () => (await probe(page)).entries.length).toBe(before + 1);
}

function projectBytes(base: Uint8Array<ArrayBuffer>, edit?: (entries: Record<string, Uint8Array>) => void) {
  const entries = unzipSync(base);
  edit?.(entries);
  return zipSync(entries) as Uint8Array<ArrayBuffer>;
}

function preloadedProject(points: string, item = "1 0 0 0 1 0 0 0 1 110 110 0") {
  return projectBytes(prismProject(item), (entries) => {
    entries["Metadata/brim_ear_points.txt"] = strToU8(`brim_points_format_version=0\nobject_id=1|${points}\n`);
  });
}

function multiCopyProject() {
  return projectBytes(prismProject("1 0 0 0 1 0 0 0 1 110 110 0"), (entries) => {
    const model = strFromU8(entries["3D/3dmodel.model"]);
    const extra =
      '<item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb5" transform="1 0 0 0 1 0 0 0 1 110 160 0" printable="1" auto_drop="1"/>';
    entries["3D/3dmodel.model"] = strToU8(model.replace("</build>", `${extra}</build>`));
    const settings = strFromU8(entries["Metadata/model_settings.config"]);
    entries["Metadata/model_settings.config"] = strToU8(
      settings.replace(
        "</plate>",
        '<model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="1"/><metadata key="identify_id" value="15"/></model_instance></plate>',
      ),
    );
  });
}

async function rectangleSelect(page: Page, entries: [number, number][], modifier: "Shift" | "Alt") {
  const xs = entries.map(([x]) => x);
  const ys = entries.map(([, y]) => y);
  const box = (await viewport(page).boundingBox())!;
  const left = Math.max(2, Math.min(...xs) - 25);
  const top = Math.max(2, Math.min(...ys) - 25);
  const right = Math.min(box.width - 2, Math.max(...xs) + 25);
  const bottom = Math.min(box.height - 2, Math.max(...ys) + 25);
  await page.keyboard.down(modifier);
  await page.mouse.move(box.x + left, box.y + top);
  await page.mouse.down();
  await page.mouse.move(box.x + right, box.y + bottom, { steps: 6 });
  await expect.poll(async () => (await probe(page)).rectangle).not.toBeNull();
  await page.mouse.up();
  await page.keyboard.up(modifier);
}

async function setSlider(page: Page, selector: string, value: string) {
  await page.locator(selector).evaluate((element, next) => {
    const input = element as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, next);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }, value);
}

test("Brim Ears adds, moves, selects, deletes, warns and persists its points", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}scene.3mf`;
  writeFileSync(input, prismProject("1 0 0 0 1 0 0 0 1 110 110 0"));
  await openBrimEars(page, input);
  await expect(
    panel(page).getByText('Warning: The brim type is not set to "painted", the brim ears will not take effect!'),
  ).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Selected", exact: true })).toBeDisabled();
  await expect(panel(page).getByRole("button", { name: "All", exact: true })).toBeDisabled();

  const first = await findModelPoint(page);
  await addEarAt(page, first);
  const second = await findModelPoint(page, [first]);
  await addEarAt(page, second);
  const afterAdd = await probe(page);
  expect(afterAdd.entries).toHaveLength(2);
  expect(afterAdd.selectionEmpty).toBe(true);

  // The warning link sets the object brim type to painted without an undo step.
  await panel(page)
    .getByRole("button", {
      name: 'Set the brim type of this object to "painted"',
    })
    .click();
  await expect.poll(async () => (await probe(page)).brimNotPainted).toBe(false);
  await expect(
    panel(page).getByText('Warning: The brim type is not set to "painted", the brim ears will not take effect!'),
  ).toHaveCount(0);

  // Shift-click selects, and the radius slider changes the selected ear under one snapshot step.
  const entry = afterAdd.entries[0];
  await page.keyboard.down("Shift");
  await page.mouse.click(...(await pagePoint(page, entry)));
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await probe(page)).selected[0]).toBe(true);
  await setSlider(page, "#brim-ear-radius", "2.5");
  await expect.poll(async () => (await probe(page)).radii[0]).toBeCloseTo(2.5, 4);
  const radiusAfter = (await probe(page)).radii[0];
  await page.locator("#brim-ear-radius").dispatchEvent("pointerup");
  expect((await probe(page)).newRadius).toBeCloseTo(radiusAfter, 4);

  // Ctrl+wheel changes the selected radius as one step.
  await page.keyboard.down("Control");
  await page.mouse.move(...(await pagePoint(page, entry)));
  await page.mouse.wheel(0, -100);
  await page.keyboard.up("Control");
  await expect.poll(async () => (await probe(page)).radii[0]).toBeGreaterThan(radiusAfter);

  // Dragging moves an ear; undo restores the pre-drag position. Both endpoints come from
  // the probe's projected ear/model coordinates, not a pixel scan.
  const beforeDrag = (await probe(page)).entries[0];
  const from = await pagePoint(page, beforeDrag);
  const to = await pagePoint(page, second);
  await page.mouse.move(...from);
  await page.mouse.down();
  await page.mouse.move(...to, { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => (await probe(page)).entries[0]).not.toEqual(beforeDrag);
  const moved = await probe(page);
  expect(moved.entries[0][0]).toBeGreaterThanOrEqual(0);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await probe(page)).entries[0]).toEqual(beforeDrag);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(async () => (await probe(page)).entries[0]).toEqual(moved.entries[0]);

  // Right-click removes the clicked ear.
  const secondEntry = (await probe(page)).entries[1];
  await page.mouse.click(...(await pagePoint(page, secondEntry)), {
    button: "right",
  });
  await expect.poll(async () => (await probe(page)).entries.length).toBe(1);

  // Save and reopen: the project keeps the ear point and radius.
  const saved = `${work}saved.3mf`;
  await downloadProjectFile(page, saved);
  const entries = unzipSync(readFileSync(saved));
  expect(Object.keys(entries)).toContain("Metadata/brim_ear_points.txt");
  expect(strFromU8(entries["Metadata/brim_ear_points.txt"]).trim().length).toBeGreaterThan(0);

  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(shownTab(page).locator(".viewport")).toBeVisible();
  await openBrimEars(page, saved);
  await expect.poll(async () => (await probe(page)).entries.length).toBe(1);
  expect((await probe(page)).radii[0]).toBeCloseTo(moved.radii[0], 4);
  await panel(page).getByRole("button", { name: "All", exact: true }).click();
  await expect.poll(async () => (await probe(page)).entries.length).toBe(0);
});

test("Brim Ears drag that leaves the 3D view ends where the button is released", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}outside.3mf`;
  writeFileSync(input, prismProject("1 0 0 0 1 0 0 0 1 110 110 0"));
  await openBrimEars(page, input);
  const model = await findModelPoint(page);
  await addEarAt(page, model);
  const from = await pagePoint(page, (await probe(page)).entries[0]);
  const box = (await viewport(page).boundingBox())!;
  await page.mouse.move(...from);
  await page.mouse.down();
  await expect.poll(async () => (await probe(page)).drag).toBe(0);
  await page.mouse.move(box.x + box.width + 80, box.y + from[1], { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => (await probe(page)).drag).toBeNull();
  const released = (await probe(page)).entries[0];
  await page.mouse.move(box.x + from[0], box.y + from[1], { steps: 5 });
  expect((await probe(page)).entries[0]).toEqual(released);
});

test("Brim Ears rectangle released outside the 3D view disappears and selects the ears inside it", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}rectangle-outside.3mf`;
  writeFileSync(input, preloadedProject("-2 -4 5 1 2 -2 5 1"));
  await openBrimEars(page, input);
  const both = await probe(page);
  const xs = both.entries.map(([x]) => x);
  const ys = both.entries.map(([, y]) => y);
  const box = (await viewport(page).boundingBox())!;
  const top = Math.max(2, Math.min(...ys) - 25);
  const right = Math.min(box.width - 2, Math.max(...xs) + 25);
  const bottom = Math.min(box.height - 2, Math.max(...ys) + 25);
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + right, box.y + bottom);
  await page.mouse.down();
  await page.mouse.move(box.x - 80, Math.max(8, box.y + top - 30), { steps: 6 });
  await expect.poll(async () => (await probe(page)).rectangle).not.toBeNull();
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await probe(page)).rectangle).toBeNull();
  await expect.poll(async () => (await probe(page)).selected).toEqual([true, true]);
});

test("Brim Ears rectangle selection and min/max sliders", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}visible.3mf`;
  writeFileSync(input, preloadedProject("-2 -4 5 1 2 -2 5 1"));
  await openBrimEars(page, input);
  const both = await probe(page);
  const xs = both.entries.map(([x]) => x);
  const ys = both.entries.map(([, y]) => y);
  const box = (await viewport(page).boundingBox())!;
  const left = Math.max(2, Math.min(...xs) - 25);
  const top = Math.max(2, Math.min(...ys) - 25);
  const right = Math.min(box.width - 2, Math.max(...xs) + 25);
  const bottom = Math.min(box.height - 2, Math.max(...ys) + 25);

  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + left, box.y + top);
  await page.mouse.down();
  await page.mouse.move(box.x + right, box.y + bottom, { steps: 6 });
  await expect.poll(async () => (await probe(page)).rectangle).not.toBeNull();
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await probe(page)).selected).toEqual([true, true]);

  await page.keyboard.down("Alt");
  await page.mouse.move(box.x + left, box.y + top);
  await page.mouse.down();
  await page.mouse.move(box.x + right, box.y + bottom, { steps: 6 });
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await expect.poll(async () => (await probe(page)).selected).toEqual([false, false]);

  await expect.poll(async () => (await probe(page)).detectionRadiusMax).toBeGreaterThan(0);
  const maxAngleValue = panel(page).getByLabel("Max angle value");
  const detectionValue = panel(page).getByLabel("Detection radius value");
  await expect(maxAngleValue).toBeVisible();
  await expect(detectionValue).toBeVisible();
  await maxAngleValue.fill("90");
  await maxAngleValue.blur();
  await expect.poll(async () => (await probe(page)).maxAngle).toBeCloseTo(90, 3);
  await detectionValue.fill("0.5");
  await detectionValue.blur();
  await expect.poll(async () => (await probe(page)).detectionRadius).toBeCloseTo(0.5, 3);
  await setSlider(page, "#brim-ear-max-angle", "110");
  await expect.poll(async () => (await probe(page)).maxAngle).toBeCloseTo(110, 3);
  await setSlider(page, "#brim-ear-detection-radius", "0.8");
  await expect.poll(async () => (await probe(page)).detectionRadius).toBeCloseTo(0.8, 3);
  const radiusMax = (await probe(page)).detectionRadiusMax;
  expect(Number(await page.locator("#brim-ear-detection-radius").getAttribute("max"))).toBe(Math.trunc(radiusMax));
  expect(Number(await detectionValue.getAttribute("max"))).toBeCloseTo(radiusMax, 5);
  await expect(panel(page).getByRole("button", { name: "Auto-generate", exact: true })).toBeEnabled();

  // Ctrl + left beside an ear is consumed by the gizmo, keeping the selection and tool open.
  await rectangleSelect(page, both.entries, "Shift");
  await expect.poll(async () => (await probe(page)).selected).toEqual([true, true]);
  const corner = (await viewport(page).boundingBox())!;
  await page.keyboard.down("Control");
  await page.mouse.click(corner.x + 8, corner.y + corner.height - 8);
  await page.keyboard.up("Control");
  await expect(panel(page)).toBeVisible();
  expect((await probe(page)).selected).toEqual([true, true]);
});

test("Brim Ears rectangle selects only the unobscured ear", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}hidden.3mf`;
  writeFileSync(input, preloadedProject("0 -2 5 1 0 0 -5 1"));
  await openBrimEars(page, input);
  const view = await probe(page);
  expect(view.entries).toHaveLength(2);
  expect(view.visible).toEqual([true, false]);
  await rectangleSelect(page, view.entries, "Shift");
  await expect.poll(async () => (await probe(page)).selected).toEqual([true, false]);
});

test("Brim Ears opens on a single selected copy of a multi-copy object", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}copies.3mf`;
  writeFileSync(input, multiCopyProject());
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByTestId("import-input").setInputFiles(input);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  const row = page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first();
  await row.click();
  await expect(brimButton(page)).toBeDisabled();
  await row.locator(".object-expander").click();
  const copies = page.getByTestId("object-list").getByText("Instance 2", { exact: true });
  await copies.click();
  await expect(brimButton(page)).toBeEnabled();
  await brimButton(page).click();
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => (await probe(page))?.entries).toBeDefined();
});

test("Brim Ears auto-generates per area and snapshots duplicates", async ({ page }) => {
  test.setTimeout(300_000);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const input = `${work}auto.3mf`;
  writeFileSync(input, prismProject("1 0 0 0 1 0 0 0 1 110 110 0"));
  await openBrimEars(page, input);
  const auto = panel(page).getByRole("button", {
    name: "Auto-generate",
    exact: true,
  });
  await expect(auto).toBeEnabled();
  await auto.click();
  await expect.poll(async () => (await probe(page)).entries.length).toBe(2);
  expect((await probe(page)).errors).toEqual([false, false]);
  await auto.click();
  await expect.poll(async () => (await probe(page)).entries.length).toBe(2);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await probe(page)).entries.length).toBe(2);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await probe(page)).entries.length).toBe(0);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(async () => (await probe(page)).entries.length).toBe(2);
});
