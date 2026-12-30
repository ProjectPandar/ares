import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { drag, moveArrow, rotateRing, scaleCorner, setView } from "./groupTransformPointer";
import {
  type Case,
  type Operation,
  canvas,
  closeGizmo,
  compareTransforms,
  field,
  installWorkerProbe,
  load,
  sceneMatrices,
  sceneMatricesEqual,
  openGizmo,
  readProbe,
  probeMessages,
  referenceEntry,
  savedTransforms,
  selectCase,
  selectionGeometry,
  viewport,
} from "./groupTransformSupport";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/group-transform/", import.meta.url));
const OPS: Operation[] = ["move", "rotate-z", "rotate-x", "scale"];

async function dragTo(page: Page, from: [number, number], to: [number, number], label: string) {
  await page.waitForTimeout(350);
  const start = (await probeMessages(page)).length;
  await drag(page, [from, to]);
  await expect.poll(async () => (await probeMessages(page)).slice(start)).toEqual([]);
  await page.mouse.up();
  await expect
    .poll(async () => (await probeMessages(page)).slice(start).some(({ kind }) => kind === "platerEdit"))
    .toBe(true);
  const messages = (await probeMessages(page)).slice(start);
  const edits = messages.filter(({ kind }) => kind === "platerEdit");
  expect(
    edits.filter(({ op }) => op === "transformSelection"),
    `${label}: transformSelection`,
  ).toHaveLength(1);
  expect(
    edits.filter(({ op }) => op === "translate" || op === "rotate" || op === "scale"),
    `${label}: single edits`,
  ).toHaveLength(0);
  expect(
    messages.filter(({ kind }) => kind === "platerTakeSnapshot"),
    `${label}: undo snapshots`,
  ).toHaveLength(1);
}

async function expectGizmo(page: Page, mode: "Move" | "Rotate" | "Scale") {
  await openGizmo(page, mode);
}

async function runOperation(
  page: Page,
  name: Case,
  op: Operation,
  geometry: ReturnType<typeof selectionGeometry>,
  onCommitted?: () => Promise<void>,
) {
  const baseline = await sceneMatrices(page);
  let drags = 0;
  if (op === "move") {
    await setView(page, "Iso");
    await expectGizmo(page, "Move");
    const beforeMove = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { y: [number, number] };
    const x = await moveArrow(page, "x", [1, 0, 0], 10, geometry.center, geometry.size);
    await dragTo(page, x[0], x[1], `${name}-move-x`);
    drags++;
    await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(false);
    const moved = [geometry.center[0] + 10, geometry.center[1], geometry.center[2]] as [number, number, number];
    await expect
      .poll(async () => JSON.stringify(JSON.parse((await viewport(page).getAttribute("data-gizmo"))!).y))
      .not.toBe(JSON.stringify(beforeMove.y));
    const y = await moveArrow(page, "y", [0, 1, 0], 5, moved, geometry.size);
    await dragTo(page, y[0], y[1], `${name}-move-y`);
    drags++;
    await closeGizmo(page, "Move");
  } else if (op === "rotate-z" || op === "rotate-x") {
    await setView(page, op === "rotate-z" ? "Top" : "Right");
    await expectGizmo(page, "Rotate");
    const [from, to] = await rotateRing(page, op === "rotate-z" ? "z" : "x", op === "rotate-z" ? 30 : 20);
    await dragTo(page, from, to, `${name}-${op}`);
    drags++;
    await closeGizmo(page, "Rotate");
  } else {
    await setView(page, "Top");
    await expectGizmo(page, "Scale");
    await expect(viewport(page)).not.toHaveAttribute("data-gizmo", /"x":/);
    const [from, to] = await scaleCorner(page, 1.5, geometry.center, geometry.size);
    await dragTo(page, from, to, `${name}-scale`);
    drags++;
    await closeGizmo(page, "Scale");
  }
  const after = await sceneMatrices(page);
  await expect.poll(() => sceneMatricesEqual(after, baseline)).toBe(false);
  const saved = await savedTransforms(page, `${artifacts}${name}-${op}.3mf`);
  compareTransforms(saved, referenceEntry(name, op), `${name}-${op}`);
  await onCommitted?.();
  // One undo step per drag, one redo step per drag.
  for (let index = 0; index < drags; index++) {
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForTimeout(100);
  }
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(true);
  for (let index = 0; index < drags; index++) {
    await page.keyboard.press("ControlOrMeta+y");
    await page.waitForTimeout(100);
  }
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), after)).toBe(true);
  for (let index = 0; index < drags; index++) {
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForTimeout(100);
  }
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(true);
  if (await viewport(page).getAttribute("data-gizmo")) {
    await page.keyboard.press("Escape");
    await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  }
  return after;
}

async function panelPosition(page: Page, axis: "X" | "Y" | "Z", expected: string) {
  await expect.poll(async () => field(page, "Position", axis).inputValue()).toBe(expected);
}

test.beforeAll(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

for (const name of ["two-objects", "two-copies", "whole-two-copies", "two-parts", "part-modifier"] as Case[]) {
  test(`group drag moves, rotates and scales ${name} like the native reference table`, async ({ page }) => {
    test.setTimeout(300_000);
    await installWorkerProbe(page);
    await load(page);
    await selectCase(page, name);
    const geometry = selectionGeometry(await readProbe(page), name);
    for (const op of OPS) {
      const panel =
        name === "two-objects"
          ? async () => {
              if (op === "move") {
                await panelPosition(page, "X", "110.00");
                await panelPosition(page, "Y", "85.00");
              } else if (op === "rotate-z") {
                await expect.poll(async () => field(page, "Rotate (absolute)", "Z").inputValue()).toBe("30.00");
              } else if (op === "rotate-x") {
                await expect.poll(async () => field(page, "Rotate (absolute)", "X").inputValue()).toBe("20.00");
              } else {
                await panelPosition(page, "X", "112.50");
                await panelPosition(page, "Y", "80.00");
                await expect.poll(async () => field(page, "Scale", "X").inputValue()).toBe("150.00");
                await expect.poll(async () => field(page, "Size", "X").inputValue()).toBe("15.00");
              }
            }
          : undefined;
      await runOperation(page, name, op, geometry, panel);
    }
    await page.keyboard.press("Escape");
  });
}

test("Escape and a lost pointer cancel restore the group preview without an edit or undo step", async ({ page }) => {
  test.setTimeout(180_000);
  await installWorkerProbe(page);
  await load(page);
  await selectCase(page, "two-objects");
  const geometry = selectionGeometry(await readProbe(page), "two-objects");
  const baseline = await sceneMatrices(page);
  await openGizmo(page, "Move");
  const [from, to] = await moveArrow(page, "x", [1, 0, 0], 10, geometry.center, geometry.size);
  const box = (await canvas(page).boundingBox())!;
  for (const cancel of ["escape", "pointercancel"] as const) {
    const before = (await probeMessages(page)).length;
    await drag(page, [from, to]);
    await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(true);
    await expect(viewport(page)).not.toHaveAttribute("data-drawing");
    await expect.poll(async () => (await canvas(page).getAttribute("data-drag-matrix")) !== null).toBe(true);
    if (cancel === "escape") await page.keyboard.press("Escape");
    else
      await canvas(page).dispatchEvent("pointercancel", {
        pointerId: 1,
        pointerType: "mouse",
      });
    await expect(canvas(page)).not.toHaveAttribute("data-drag-matrix");
    await expect.poll(async () => (await probeMessages(page)).slice(before)).toEqual([]);
    await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
    await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(true);
    await page.mouse.up();
    await page.mouse.move(box.x + from[0], box.y + from[1]);
  }
});
