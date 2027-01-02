import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize, WINDOW_AMS_COUNTS } from "./orcaGcode";
import { columnMajor, meshSha1, type PublicScene } from "./planarCutOracle";
import { planeRequest, runCut } from "./cutProbe";
import { orcaPlate, orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const lanes = ["official", "seeded"] as const;
const dowel = { center: [136.75, 135], radius: 1.5, depthPerSide: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const dowelRequest = planeRequest({
  plane: { center: [135.5, 136, 5], rotation_degrees: [0, 0, 0] },
  connectors: [
    {
      type: "dowel",
      style: "prism",
      shape: "square",
      position: [1.25, -1, -1],
      radius: 1.5,
      height: 1.5,
      radius_tolerance: 0.25,
      height_tolerance: 0.5,
      z_angle: 0,
    },
  ],
});

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
type NativeObject = ReturnType<typeof runCut>["receipt"]["objects"][number];
type Volume = PublicScene["objects"][number]["volumes"][number];
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function bedBounds(scene: PublicScene, volume: Volume, instance: readonly number[]) {
  const transform = (matrix: readonly number[], [x, y, z]: number[]) =>
    [0, 1, 2].map((axis) => matrix[axis] * x + matrix[axis + 4] * y + matrix[axis + 8] * z + matrix[axis + 12]);
  const points = Array.from({ length: volume.vertexCount }, (_, index) => {
    const start = (volume.vertexOffset + index) * 3;
    return transform(instance, transform(volume.matrix, scene.positions.slice(start, start + 3)));
  });
  return [0, 1, 2].map((axis) => {
    const values = points.map((point) => point[axis]);
    return [Math.min(...values), Math.max(...values)];
  });
}

const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));

function expectDowelScene(scene: PublicScene, native: NativeObject[]) {
  expect(scene.objects).toHaveLength(native.length);
  for (const [index, object] of scene.objects.entries()) {
    const reference = native[index];
    expect(object.name).toBe(reference.name);
    expect(object.instances).toHaveLength(1);
    const [instance] = object.instances;
    expect(instance.matrix).toEqual(close(columnMajor(reference.instances[0])));
    expect(object.volumes).toHaveLength(reference.volumes.length);
    for (const [part, volume] of object.volumes.entries()) {
      const expected = reference.volumes[part];
      expect(volume).toMatchObject({
        name: expected.name,
        type: expected.model_part ? "ModelPart" : "NegativeVolume",
        vertexCount: expected.vertices,
        indexCount: expected.triangles * 3,
      });
      expect(volume.matrix).toEqual(close(columnMajor(expected.transform)));
      expect(meshSha1(scene, volume)).toBe(expected.mesh_sha1_f32le_indices_u32le);
      expect(bedBounds(scene, volume, instance.matrix)).toEqual(expected.bed_bounds.map(close));
    }
  }
  const plate = scene.plates.find(({ id }) => id === 1);
  expect(plate?.instances).toEqual(scene.objects.map(({ instances }) => instances[0].id));
}

function firstDifferentLine(actual: string, expected: string) {
  if (actual === expected) return null;
  const a = actual.split("\n");
  const b = expected.split("\n");
  for (let index = 0; index < Math.max(a.length, b.length); index++) {
    if (a[index] !== b[index]) return index + 1;
  }
  throw new Error("Unequal G-code has no differing line");
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-dowel-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

for (const [member, role] of ["upper", "lower", "pin"].entries()) {
  test(`Planar Cut with a square dowel slices the isolated ${role} like Native`, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Planar dowel probe was not provisioned");
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );
    const { receipt, project } = runCut(probe!, fixture, dowelRequest, info);
    expect(receipt).toMatchObject({ bed_z: 5, object_count: 3, volume_count: 5 });
    expect(receipt.objects.map(({ volumes }) => volumes.map(({ model_part }) => model_part))).toEqual([
      [true, false],
      [true, false],
      [true],
    ]);
    const memberArchive = `${project}.member-${member}.3mf`;
    const references = lanes.map((lane) =>
      orcaPlate(memberArchive, 1, lane)!.replace(
        /^; extruder_ams_count = .*$/m,
        `; extruder_ams_count = ${WINDOW_AMS_COUNTS}`,
      ),
    );
    expect(references.every((reference) => reference.includes(";TYPE:Outer wall"))).toBe(true);
    expect(firstDifferentLine(references[0], references[1]), "ordered Native lanes agree").toBeNull();

    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
    const before = await call<PublicScene>(page, "scene");
    expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
    expect(before.plates.find(({ id }) => id === 1)?.instances).toEqual([before.objects[0].instances[0].id]);

    const layout = await call<PlaterLayout>(page, "cut", 0, 0, 5, { dowel });
    const live = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-live-scene.json"), JSON.stringify(live));
    expectDowelScene(live, receipt.objects);
    expect(layout.objects.map(({ id }) => id)).toEqual(live.objects.map(({ id }) => id));

    for (const other of [2, 1, 0]) if (other !== member) await call(page, "deleteObject", other);
    expectDowelScene(await call<PublicScene>(page, "scene"), [receipt.objects[member]]);
    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath("ares.gcode"), gcode);
    const actual = normalize(gcode, "Ares");
    const diffs = lanes.map((lane, index) => ({
      lane,
      firstDifferentLine: firstDifferentLine(actual, references[index]),
    }));
    writeFileSync(info.outputPath("gcode-comparison.json"), JSON.stringify(diffs));
    expect(diffs, `ordered ${role} plate 1 G-code matches each Native lane`).toEqual(
      lanes.map((lane) => ({ lane, firstDifferentLine: null })),
    );
  });
}
