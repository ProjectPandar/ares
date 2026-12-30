import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { rectangleProject } from "./rectangleProject";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");
const rows = (page: Page) => page.getByTestId("object-list").locator(".object-row:not(.plate-row)");
const rectangle = (page: Page) => viewport(page).locator(".selection-rectangle");
const FOV = 35;
type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
};
type Probe = {
  objects: {
    id: number;
    name: string;
    instances: { matrix: number[] }[];
    volumes: { name: string; matrix: number[] }[];
  }[];
};

async function load(page: Page, path: string | { name: string; buffer: Buffer }) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(
      typeof path === "string" ? fixture(path) : { name: path.name, mimeType: "model/3mf", buffer: path.buffer },
    );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await settled(page);
}

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

const sub = (a: readonly number[], b: readonly number[]) => a.map((value, index) => value - b[index]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((sum, value, index) => sum + value * b[index], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const normalize = (a: readonly number[]) => {
  const length = Math.hypot(...a);
  return a.map((value) => value / length);
};

async function project(page: Page, point: readonly number[]) {
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
  const box = (await canvas(page).boundingBox())!;
  const forward = normalize(sub(camera.target, camera.position));
  const right = normalize(cross(forward, camera.viewUp));
  const up = cross(right, forward);
  const view = sub(point, camera.position);
  const depth = dot(view, forward);
  const tanY = Math.tan((FOV * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  const ndcX = (dot(view, right) * camera.zoom) / (depth * tanX);
  const ndcY = (dot(view, up) * camera.zoom) / (depth * tanY);
  return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height] as [number, number];
}

async function pixel(page: Page, point: [number, number]) {
  await settled(page);
  return viewport(page).evaluate(async (container, [x, y]) => {
    const image = new Image();
    image.src = container.querySelector("canvas")!.toDataURL("image/png");
    await image.decode();
    const window = new OffscreenCanvas(image.width, image.height);
    const context = window.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const scale = image.width / container.clientWidth;
    return [...context.getImageData(Math.round(x * scale), Math.round(y * scale), 1, 1).data.slice(0, 3)].join(",");
  }, point);
}

async function moveCenter(page: Page, row: number): Promise<[number, number]> {
  await rows(page).nth(row).click();
  const move = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true });
  await move.click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  const center = (JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { center: [number, number] })
    .center;
  await move.click();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  return center;
}

async function dragRectangle(page: Page, from: [number, number], to: [number, number], keys: string[] = []) {
  const box = (await canvas(page).boundingBox())!;
  for (const key of keys) await page.keyboard.down(key);
  await page.mouse.move(box.x + from[0], box.y + from[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + to[0], box.y + to[1], { steps: 6 });
  await expect(rectangle(page)).toBeVisible();
  await page.mouse.up();
  for (const key of [...keys].reverse()) await page.keyboard.up(key);
  await expect(rectangle(page)).toBeHidden();
}

async function worldProbe(page: Page): Promise<Probe> {
  const raw = await shownTab(page).locator(".viewport").getAttribute("data-instances");
  return (JSON.parse(raw!) as { probe: Probe }).probe;
}

const transform = (matrix: readonly number[], point: readonly number[]) => [
  matrix[0] * point[0] + matrix[4] * point[1] + matrix[8] * point[2] + matrix[12],
  matrix[1] * point[0] + matrix[5] * point[1] + matrix[9] * point[2] + matrix[13],
  matrix[2] * point[0] + matrix[6] * point[1] + matrix[10] * point[2] + matrix[14],
];

async function objectCenter(page: Page, name: string, instance = 0, volume?: string) {
  const probe = await worldProbe(page);
  const object = probe.objects.find((candidate) => candidate.name === name)!;
  const local = volume
    ? transform(object.volumes.find((candidate) => candidate.name === volume)!.matrix, [0, 0, 0])
    : [0, 0, 0];
  return project(page, transform(object.instances[instance].matrix, local));
}

async function bounds(page: Page, points: [number, number][], margin = 12) {
  const xs = points.map(([x]) => x);
  const ys = points.map(([, y]) => y);
  const box = (await canvas(page).boundingBox())!;
  return [
    [Math.max(1, Math.min(...xs) - margin), Math.max(1, Math.min(...ys) - margin)],
    [Math.min(box.width - 1, Math.max(...xs) + margin), Math.min(box.height - 1, Math.max(...ys) + margin)],
  ] as [[number, number], [number, number]];
}

test("Shift+drag selects touched objects, Ctrl+Shift adds, empty clears, undo and overlay rules", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, "planar-cut/align-front-two-objects.3mf");
  const first = await moveCenter(page, 0);
  const second = await moveCenter(page, 1);
  await page.keyboard.press("Escape");
  const baseFirst = await pixel(page, first);
  const baseSecond = await pixel(page, second);
  const camera = await viewport(page).getAttribute("data-camera");
  const matrices = (await worldProbe(page)).objects.map(({ instances }) => instances.map(({ matrix }) => matrix));
  const [from, to] = await bounds(page, [first]);
  await dragRectangle(page, from, to, ["Shift"]);
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "false");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  expect(await pixel(page, second)).toBe(baseSecond);
  expect(await viewport(page).getAttribute("data-camera")).toBe(camera);
  expect((await worldProbe(page)).objects.map(({ instances }) => instances.map(({ matrix }) => matrix))).toEqual(
    matrices,
  );
  // Repeating the same rectangle does not add a second undo step.
  await dragRectangle(page, from, to, ["Shift"]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await page.keyboard.press("ControlOrMeta+y");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");

  // Ctrl+Shift adds to the selection; an empty rectangle clears it.
  await page.keyboard.press("Escape");
  await rows(page).nth(1).click();
  const [firstFrom, firstTo] = await bounds(page, [first]);
  await dragRectangle(page, firstFrom, firstTo, ["Shift", "Control"]);
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  const box = (await canvas(page).boundingBox())!;
  await dragRectangle(page, [5, 5], [20, 20], ["Shift"]);
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "false");

  // Releasing Shift finalizes before the mouse button; Esc clears selection but keeps the rectangle.
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + firstFrom[0], box.y + firstFrom[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + firstTo[0], box.y + firstTo[1], { steps: 4 });
  await expect(rectangle(page)).toBeVisible();
  await page.keyboard.up("Shift");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rectangle(page)).toBeHidden();
  await page.mouse.up();
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + firstFrom[0], box.y + firstFrom[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + firstTo[0], box.y + firstTo[1], { steps: 4 });
  await page.keyboard.press("Escape");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "false");
  await expect(rectangle(page)).toBeVisible();
  await page.keyboard.up("Shift");
  await page.mouse.up();
});

test("Alt+Shift selects one part and the touched parts of an object", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, "by-object-filament-header/mixed-parts-by-object-tower.3mf");
  const first = await objectCenter(page, "Object 1", 0, "Part 1");
  const second = await objectCenter(page, "Object 1", 0, "Part 2");
  const baseFirst = await pixel(page, first);
  const baseSecond = await pixel(page, second);
  const objectRow = rows(page).filter({ hasText: "Object 1" }).first();
  await objectRow.getByRole("button", { name: "Toggle parts" }).click();
  const part = (name: string) =>
    page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: name }).first();
  // A part row puts Selection in Volume mode before the Alt rectangle.
  await part("Part 2").click();
  await expect(part("Part 2")).toHaveAttribute("aria-selected", "true");
  const [from, to] = await bounds(page, [first], 10);
  await dragRectangle(page, from, to, ["Shift", "Alt"]);
  await expect(part("Part 1")).toHaveAttribute("aria-selected", "true");
  await expect(part("Part 2")).toHaveAttribute("aria-selected", "false");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  expect(await pixel(page, second)).toBe(baseSecond);
  const [bothFrom, bothTo] = await bounds(page, [first, second], 10);
  await dragRectangle(page, bothFrom, bothTo, ["Shift", "Alt"]);
  await expect(objectRow).toHaveAttribute("aria-selected", "true");
  await expect(part("Part 1")).toHaveAttribute("aria-selected", "false");
  await expect(part("Part 2")).toHaveAttribute("aria-selected", "false");
});

test("Alt rectangle follows Selection::add over instances and one-part objects, and hidden objects are not hit", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await load(page, { name: "rectangle.3mf", buffer: Buffer.from(rectangleProject()) });
  const a1 = await objectCenter(page, "A", 0, "A1");
  const b1 = await objectCenter(page, "B", 0, "B1");
  const c0 = await objectCenter(page, "C", 0);
  const c1 = await objectCenter(page, "C", 1);
  const d = await objectCenter(page, "D", 0);
  const e = await objectCenter(page, "E", 0);
  const f = await objectCenter(page, "F", 0);
  const ids = new Map((await worldProbe(page)).objects.map(({ id, name }) => [name, id]));
  const row = (name: string) =>
    page
      .getByTestId("object-list")
      .locator(`.object-row[data-object-id="${ids.get(name)}"]`)
      .first();
  for (const name of ["A", "B", "C"]) {
    await row(name).getByRole("button", { name: "Toggle parts" }).click();
  }
  const instance = (index: number) =>
    page
      .getByTestId("object-list")
      .locator(".object-row.object-part")
      .filter({ hasText: `Instance ${index + 1}` })
      .first();
  const part = (name: string) =>
    page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: name }).first();

  // From an empty Instance-mode selection, Alt+Shift selects the full touched instances (native window).
  const [abFrom, abTo] = await bounds(page, [a1, b1], 10);
  await dragRectangle(page, abFrom, abTo, ["Shift", "Alt"]);
  await expect(row("A")).toHaveAttribute("aria-selected", "true");
  await expect(row("B")).toHaveAttribute("aria-selected", "true");
  await expect(part("A1")).toHaveAttribute("aria-selected", "false");
  await expect(part("B1")).toHaveAttribute("aria-selected", "false");
  // A part row puts Selection in Volume mode; then A1 and B1 reset, so B1 wins.
  await part("A1").click();
  await expect(part("A1")).toHaveAttribute("aria-selected", "true");
  await dragRectangle(page, abFrom, abTo, ["Shift", "Alt"]);
  await expect(part("B1")).toHaveAttribute("aria-selected", "true");
  await expect(part("A1")).toHaveAttribute("aria-selected", "false");
  await expect(part("A2")).toHaveAttribute("aria-selected", "false");
  await expect(part("B2")).toHaveAttribute("aria-selected", "false");

  // One-part object C with two copies switches to instance mode; the second copy and D are added as instances.
  const [cdFrom, cdTo] = await bounds(page, [c0, c1, d], 10);
  await dragRectangle(page, cdFrom, cdTo, ["Shift", "Alt"]);
  await expect(row("C")).toHaveAttribute("aria-selected", "true");
  await expect(instance(0)).toHaveAttribute("aria-selected", "false");
  await expect(instance(1)).toHaveAttribute("aria-selected", "false");
  await expect(row("D")).toHaveAttribute("aria-selected", "true");

  // Big E encloses small F at the same place: only the drawn E is hit.
  const [efFrom, efTo] = await bounds(page, [e], 12);
  await dragRectangle(page, efFrom, efTo, ["Shift"]);
  await expect(row("E")).toHaveAttribute("aria-selected", "true");
  await expect(row("F")).toHaveAttribute("aria-selected", "false");
  expect(Math.hypot(f[0] - e[0], f[1] - e[1])).toBeLessThan(1);
});

test("tools and handles keep their own gesture; painting tools have no canvas rectangle", async ({ page }) => {
  test.setTimeout(180_000);
  await load(page, "planar-cut/align-front-two-objects.3mf");
  const first = await moveCenter(page, 0);
  const second = await moveCenter(page, 1);
  await rows(page).nth(0).click();
  const move = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true });
  await move.click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  const handle = (JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { x: [number, number] }).x;
  const box = (await canvas(page).boundingBox())!;
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + handle[0], box.y + handle[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + handle[0] + 20, box.y + handle[1]);
  await expect(rectangle(page)).toBeHidden();
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await move.click();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  const [from, to] = await bounds(page, [second], 12);
  const painting = page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true });
  await painting.click();
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + from[0], box.y + from[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + to[0], box.y + to[1], { steps: 4 });
  await expect(rectangle(page)).toBeHidden();
  await page.mouse.up();
  await page.keyboard.up("Shift");
  expect(Math.hypot(first[0] - second[0], first[1] - second[1])).toBeGreaterThan(1);
});
