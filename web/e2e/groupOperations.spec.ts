import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  type Case,
  compareTransforms,
  field,
  installWorkerProbe,
  load,
  probeMessages,
  readProbe,
  referenceEntry,
  savedTransforms,
  sceneMatrices,
  sceneMatricesEqual,
  selectCase,
  selectionGeometry,
} from "./groupTransformSupport";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/group-operations/", import.meta.url));

const CASES: {
  name: Case;
  size: [number, number, number];
  worldOnly: boolean;
}[] = [
  { name: "two-objects", size: [60, 10, 18], worldOnly: true },
  { name: "two-copies", size: [35, 10, 10], worldOnly: false },
  { name: "two-parts", size: [22, 10, 10], worldOnly: false },
  { name: "part-modifier", size: [34, 10, 10], worldOnly: false },
];

const coordinates = (page: Page) => page.getByRole("combobox", { name: "Coordinate system" });

async function edit(page: Page, name: string, axis: "X" | "Y" | "Z", value: string, coordinate?: string) {
  await page.waitForTimeout(350);
  const start = (await probeMessages(page)).length;
  await field(page, name, axis).fill(value);
  await field(page, name, axis).press("Enter");
  await expect
    .poll(
      async () =>
        (await probeMessages(page)).slice(start).filter((message) => message.op === "transformSelection").length,
    )
    .toBe(1);
  const messages = (await probeMessages(page)).slice(start);
  expect(messages.filter((message) => message.kind === "platerTakeSnapshot")).toHaveLength(1);
  expect(messages.filter((message) => message.kind === "platerEdit").map((message) => message.op)).toEqual([
    "transformSelection",
  ]);
  const request = messages.find((message) => message.op === "transformSelection")!.edit!;
  expect(request.operation?.kind).not.toBeUndefined();
  if (coordinate !== undefined) expect(request.coordinates ?? request.operation?.coordinates).toBe(coordinate);
}

async function undo(page: Page, times: number, baseline: Awaited<ReturnType<typeof sceneMatrices>>) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  for (let index = 0; index < times; index++) {
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForTimeout(100);
  }
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(true);
}

async function zeroFields(page: Page, name: string) {
  for (const axis of ["X", "Y", "Z"] as const) await expect(field(page, name, axis)).toHaveValue("0.00");
}

async function sizeFields(page: Page, size: readonly number[]) {
  for (const [index, axis] of (["X", "Y", "Z"] as const).entries())
    await expect.poll(async () => field(page, "Size", axis).inputValue()).toBe(size[index].toFixed(2));
}

test.beforeAll(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

for (const item of CASES) {
  test(`Group operations edits ${item.name} fields like the window reference`, async ({ page }) => {
    test.setTimeout(300_000);
    await installWorkerProbe(page);
    await load(page);
    await selectCase(page, item.name);
    const baseline = await sceneMatrices(page);

    await expect(page.getByText("Group operations", { exact: true })).toBeVisible();
    await expect(page.getByText("Object operations", { exact: true })).toHaveCount(0);
    const options = await coordinates(page).locator("option").allTextContents();
    expect(options).toEqual(item.worldOnly ? ["World"] : ["World", "Object"]);
    await expect(coordinates(page)).toHaveValue("world");
    expect(await coordinates(page).isDisabled()).toBe(item.worldOnly);
    await zeroFields(page, "Translate");
    await zeroFields(page, "Rotate (relative)");
    await zeroFields(page, "Rotate (absolute)");
    for (const axis of ["X", "Y", "Z"] as const) await expect(field(page, "Scale", axis)).toHaveValue("100.00");
    await sizeFields(page, item.size);
    for (const name of ["Translate", "Rotate (relative)", "Rotate (absolute)", "Scale", "Size"])
      for (const axis of ["X", "Y", "Z"] as const) await expect(field(page, name, axis)).toBeEnabled();
    await expect(page.getByRole("checkbox", { name: "Uniform scale" })).toBeChecked();
    await expect(page.getByRole("checkbox", { name: "Uniform scale" })).toBeEnabled();
    await expect(page.getByRole("button", { name: "Reset scale", exact: true })).toHaveCount(0);

    await edit(page, "Translate", "X", "10", "world");
    await zeroFields(page, "Translate");
    await edit(page, "Translate", "Y", "5", "world");
    await zeroFields(page, "Translate");
    const move = await savedTransforms(page, `${artifacts}${item.name}-move.3mf`);
    compareTransforms(move, referenceEntry(item.name, "move"), `${item.name}-move`, 1e-5);
    await undo(page, 2, baseline);

    await edit(page, "Rotate (relative)", "Z", "30");
    await zeroFields(page, "Rotate (relative)");
    await zeroFields(page, "Rotate (absolute)");
    const rotateZ = await savedTransforms(page, `${artifacts}${item.name}-rotate-z.3mf`);
    compareTransforms(rotateZ, referenceEntry(item.name, "rotate-z"), `${item.name}-rotate-z`, 1e-5);
    await undo(page, 1, baseline);

    await edit(page, "Rotate (absolute)", "X", "20");
    await zeroFields(page, "Rotate (relative)");
    await zeroFields(page, "Rotate (absolute)");
    const rotateX = await savedTransforms(page, `${artifacts}${item.name}-rotate-x.3mf`);
    compareTransforms(rotateX, referenceEntry(item.name, "rotate-x"), `${item.name}-rotate-x`, 1e-5);
    await undo(page, 1, baseline);

    await edit(page, "Scale", "X", "150");
    for (const axis of ["X", "Y", "Z"] as const) await expect(field(page, "Scale", axis)).toHaveValue("100.00");
    await sizeFields(page, selectionGeometry(await readProbe(page), item.name).size);
    const scaled = await savedTransforms(page, `${artifacts}${item.name}-scale.3mf`);
    compareTransforms(scaled, referenceEntry(item.name, "scale"), `${item.name}-scale`, 1e-5);
    await undo(page, 1, baseline);

    await edit(page, "Size", "X", (item.size[0] * 1.5).toFixed(2));
    for (const axis of ["X", "Y", "Z"] as const) await expect(field(page, "Scale", axis)).toHaveValue("100.00");
    await sizeFields(page, selectionGeometry(await readProbe(page), item.name).size);
    const sized = await savedTransforms(page, `${artifacts}${item.name}-size.3mf`);
    compareTransforms(sized, referenceEntry(item.name, "scale"), `${item.name}-size`, 1e-5);
    await undo(page, 1, baseline);
    await sizeFields(page, item.size);
  });
}

test("Group operations use the Object frame when the selection allows it", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerProbe(page);
  await load(page);
  await selectCase(page, "two-parts");
  const baseline = await sceneMatrices(page);
  await coordinates(page).selectOption("object");
  await expect(coordinates(page)).toHaveValue("object");
  await edit(page, "Translate", "X", "10", "object");
  await zeroFields(page, "Translate");
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), baseline)).toBe(false);
  await undo(page, 1, baseline);
  await expect(coordinates(page)).toHaveValue("object");
});
