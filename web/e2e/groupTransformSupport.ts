import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

const repoRoot = fileURLToPath(new URL("../../", import.meta.url));
export const FIXTURE = "tests/parity/plater-selection/multi-selection.3mf";
export const REFERENCE = `${repoRoot}tests/parity/plater-selection/reference.json`;

export type Case = "two-objects" | "two-copies" | "whole-two-copies" | "two-parts" | "part-modifier";
export type Operation = "move" | "rotate-z" | "rotate-x" | "scale";

type ProbeObject = {
  id: number;
  name: string;
  instances: { matrix: number[] }[];
  volumes: { id: number; name: string; matrix: number[] }[];
};
type Probe = { objects: ProbeObject[] };
export type Matrix = number[];

export const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
export const canvas = (page: Page) => viewport(page).locator("canvas");
const rows = (page: Page) => page.getByTestId("object-list").locator(".object-row:not(.plate-row)");

export const gizmoButton = (page: Page, name: "Move" | "Rotate" | "Scale") =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true });
export const field = (page: Page, group: string, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });

export async function load(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByTestId("import-input").setInputFiles(`${repoRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

export async function readProbe(page: Page): Promise<Probe> {
  const raw = await shownTab(page).locator(".viewport").getAttribute("data-instances");
  return (JSON.parse(raw!) as { probe: Probe }).probe;
}

export async function matrices(page: Page): Promise<Matrix[][]> {
  return (await readProbe(page)).objects.map(({ instances }) => instances.map(({ matrix }) => matrix));
}

export function maxDistance(left: readonly number[], right: readonly number[]) {
  return Math.max(...left.map((value, index) => Math.abs(value - right[index])));
}

export function matricesEqual(left: Matrix[][], right: Matrix[][], tolerance = 1e-5) {
  return (
    left.length === right.length &&
    left.every(
      (instances, object) =>
        instances.length === right[object].length &&
        instances.every((matrix, instance) => maxDistance(matrix, right[object][instance]) <= tolerance),
    )
  );
}

/** Every instance and volume matrix of the scene: volume-mode edits change the component matrices. */
export type SceneMatrices = {
  instances: Matrix[][];
  volumes: Matrix[][];
};

export async function sceneMatrices(page: Page): Promise<SceneMatrices> {
  const data = await readProbe(page);
  return {
    instances: data.objects.map(({ instances }) => instances.map(({ matrix }) => matrix)),
    volumes: data.objects.map(({ volumes }) => volumes.map(({ matrix }) => matrix)),
  };
}

export function sceneMatricesEqual(left: SceneMatrices, right: SceneMatrices, tolerance = 1e-5) {
  const volumesEqual = (a: Matrix[][], b: Matrix[][]) =>
    a.length === b.length &&
    a.every(
      (volumes, object) =>
        volumes.length === b[object].length &&
        volumes.every((matrix, volume) => maxDistance(matrix, b[object][volume]) <= tolerance),
    );
  return matricesEqual(left.instances, right.instances, tolerance) && volumesEqual(left.volumes, right.volumes);
}

export async function selectCase(page: Page, name: Case) {
  const { objects } = await readProbe(page);
  const row = (object: string) => {
    const id = objects.find((item) => item.name === object)!.id;
    return page.getByTestId("object-list").locator(`.object-row[data-object-id="${id}"]`).first();
  };
  const expand = async (object: string) => {
    const item = row(object);
    if ((await item.getAttribute("aria-expanded")) !== "true")
      await item.getByRole("button", { name: "Toggle parts" }).click();
  };
  const child = (text: string) =>
    page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: text }).first();
  if (name === "two-objects") {
    await row("Mirror").click();
    await row("Sunk").click({ modifiers: ["Control"] });
  } else if (name === "two-copies") {
    await expand("Triple");
    await child("Instance 1").click();
    await child("Instance 2").click({ modifiers: ["Control"] });
  } else if (name === "whole-two-copies") {
    await row("Pair").click();
  } else if (name === "two-parts") {
    await expand("Parts");
    await child("Part1").click();
    await child("Part2").click({ modifiers: ["Control"] });
  } else {
    await expand("Modifier");
    await child("Part1").click();
    await child("Modifier").click({ modifiers: ["Control"] });
  }
  await expect(
    rows(page)
      .filter({ has: page.locator(".object-name") })
      .first(),
  ).toBeVisible();
}

export function keysFor(data: Probe, name: Case): [number, number, number][] {
  const key = (object: string, volume: string | number, instance: number): [number, number, number] => {
    const objectIndex = data.objects.findIndex((item) => item.name === object);
    const item = data.objects[objectIndex];
    const volumeIndex = typeof volume === "number" ? volume : item.volumes.findIndex((entry) => entry.name === volume);
    return [objectIndex, volumeIndex, instance];
  };
  if (name === "two-objects") return [key("Mirror", 0, 0), key("Sunk", 0, 0)];
  if (name === "two-copies") return [key("Triple", 0, 0), key("Triple", 0, 1)];
  if (name === "whole-two-copies") return [key("Pair", 0, 0), key("Pair", 0, 1)];
  if (name === "two-parts") return [key("Parts", "Part1", 0), key("Parts", "Part2", 0)];
  return [key("Modifier", "Part1", 0), key("Modifier", "Modifier", 0)];
}

const transformPoint = (matrix: readonly number[], point: readonly number[]) => [
  matrix[0] * point[0] + matrix[4] * point[1] + matrix[8] * point[2] + matrix[12],
  matrix[1] * point[0] + matrix[5] * point[1] + matrix[9] * point[2] + matrix[13],
  matrix[2] * point[0] + matrix[6] * point[1] + matrix[10] * point[2] + matrix[14],
];
const multiply = (left: readonly number[], right: readonly number[]) => {
  const result = new Array(16).fill(0);
  for (let column = 0; column < 4; column++)
    for (let row = 0; row < 4; row++)
      for (let k = 0; k < 4; k++) result[column * 4 + row] += left[k * 4 + row] * right[column * 4 + k];
  return result;
};

/** World box and sphere of the selected 10 mm cubes, from the baseline instance and volume matrices. */
export function selectionGeometry(data: Probe, name: Case) {
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (const [objectIndex, volumeIndex, instance] of keysFor(data, name)) {
    const object = data.objects[objectIndex];
    const world = multiply(object.instances[instance].matrix, object.volumes[volumeIndex].matrix);
    for (const x of [-5, 5])
      for (const y of [-5, 5])
        for (const z of [-5, 5]) {
          const point = transformPoint(world, [x, y, z]);
          for (let axis = 0; axis < 3; axis++) {
            min[axis] = Math.min(min[axis], point[axis]);
            max[axis] = Math.max(max[axis], point[axis]);
          }
        }
  }
  const center: [number, number, number] = [0, 1, 2].map((axis) => (min[axis] + max[axis]) / 2) as never;
  const size: [number, number, number] = [0, 1, 2].map((axis) => max[axis] - min[axis]) as never;
  return {
    center,
    size,
    sphereCenter: center,
    sphereRadius: Math.hypot(...size.map((value) => value / 2)),
  };
}

export function parseTransforms(bytes: Uint8Array) {
  const archive = unzipSync(bytes);
  const model = strFromU8(archive["3D/3dmodel.model"]);
  const config = strFromU8(archive["Metadata/model_settings.config"]);
  const names: Record<string, string> = {};
  for (const match of config.matchAll(/<object id="(\d+)"[^>]*>([\s\S]*?)<\/object>/g)) {
    const name = /<metadata key="name" value="([^"]*)"/.exec(match[2]);
    if (name) names[match[1]] = name[1];
  }
  const components: Record<string, string[]> = {};
  const resources = model.slice(model.indexOf("<resources>"), model.indexOf("</resources>"));
  for (const match of resources.matchAll(/<object id="(\d+)"[^>]*>([\s\S]*?)<\/object>/g)) {
    components[match[1]] = [...match[2].matchAll(/<component[^>]*?transform="([^"]*)"/g)].map((item) => item[1]);
  }
  const items: Record<string, string[]> = {};
  const build = model.slice(model.indexOf("<build"), model.indexOf("</build>"));
  for (const match of build.matchAll(/<item objectid="(\d+)"[^>]*?transform="([^"]*)"/g)) {
    (items[match[1]] ??= []).push(match[2]);
  }
  const instances: Record<string, number[][]> = {};
  const volumes: Record<string, number[][]> = {};
  const numbers = (value: string) => value.trim().split(/\s+/).map(Number);
  for (const [id, name] of Object.entries(names)) {
    if (!components[id]?.length) continue;
    instances[name] = (items[id] ?? []).map(numbers);
    volumes[name] = components[id].map(numbers);
  }
  return { instances, volumes };
}

export async function savedTransforms(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return parseTransforms(new Uint8Array(readFileSync(path)));
}

export function compareTransforms(
  saved: ReturnType<typeof parseTransforms>,
  expected: ReturnType<typeof parseTransforms>,
  label: string,
  tolerance = 1e-3,
) {
  for (const kind of ["instances", "volumes"] as const) {
    expect(Object.keys(saved[kind]).sort(), `${label}: ${kind} objects`).toEqual(Object.keys(expected[kind]).sort());
    for (const [name, expectedMatrices] of Object.entries(expected[kind])) {
      expect(saved[kind][name]?.length, `${label}: ${kind} ${name} count`).toBe(expectedMatrices.length);
      expectedMatrices.forEach((matrix, index) => {
        const actual = saved[kind][name][index];
        expect(actual.length, `${label}: ${kind} ${name}[${index}] size`).toBe(matrix.length);
        expect(maxDistance(actual, matrix), `${label}: ${kind} ${name}[${index}]`).toBeLessThanOrEqual(tolerance);
      });
    }
  }
}

export function referenceEntry(name: string, operation: Operation) {
  const table = JSON.parse(readFileSync(REFERENCE, "utf8")) as Record<
    string,
    { instances: Record<string, string[]>; volumes: Record<string, string[]> }
  >;
  const entry = table[`${name}-${operation}`];
  const numbers = (value: string) => value.trim().split(/\s+/).map(Number);
  return {
    instances: Object.fromEntries(Object.entries(entry.instances).map(([key, values]) => [key, values.map(numbers)])),
    volumes: Object.fromEntries(Object.entries(entry.volumes).map(([key, values]) => [key, values.map(numbers)])),
  };
}

export async function installWorkerProbe(page: Page) {
  await page.addInitScript(() => {
    const messages: {
      kind: string;
      op?: string;
      edit?: { op: string; coordinates?: string; operation?: { kind?: string; coordinates?: string } };
    }[] = [];
    (window as unknown as { transformProbe: typeof messages }).transformProbe = messages;
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (
      this: Worker,
      message: { kind: string; edit?: { op: string } },
      transfer?: Transferable[] | StructuredSerializeOptions,
    ) {
      messages.push({ kind: message.kind, op: message.edit?.op, edit: message.edit });
      post.call(this, message, transfer as StructuredSerializeOptions);
    };
  });
}

export async function probeMessages(page: Page) {
  return page.evaluate(
    () =>
      (
        window as unknown as {
          transformProbe: {
            kind: string;
            op?: string;
            edit?: { op: string; coordinates?: string; operation?: { kind?: string; coordinates?: string } };
          }[];
        }
      ).transformProbe,
  );
}

export async function openGizmo(page: Page, mode: "Move" | "Rotate" | "Scale") {
  await gizmoButton(page, mode).click();
  const data = viewport(page);
  await expect(data).toHaveAttribute("data-gizmo", new RegExp(`"mode":"${mode.toLowerCase()}"`));
  if (mode === "Rotate") await expect(data).toHaveAttribute("data-gizmo", /"ring":/);
}

export async function closeGizmo(page: Page, mode: "Move" | "Rotate" | "Scale") {
  await gizmoButton(page, mode).click();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
}
