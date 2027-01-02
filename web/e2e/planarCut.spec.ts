import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { planeRequest, runCut, type CutRequest } from "./cutProbe";
import { normalize } from "./orcaGcode";
import {
  columnMajor,
  expectCutArchive,
  expectCutScene,
  exportedGeometry,
  indexedMeshSha1,
  meshSha1,
  nativeEmptyFirstLayer,
  type PublicScene,
} from "./planarCutOracle";
import { orcaPlate, orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const prism = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const frustum = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const z = 5;
const policies = { upper: [true, false], lower: [false, true], both: [true, true] } as const;
const placementCases = [
  ["upper", "Place on cut", "upper", { upper: "placeOnCut" }],
  ["upper", "Keep orientation", "upper-keep-orientation", { upper: "keepOrientation" }],
  ["upper", "Flip", "upper-flip", { upper: "flip" }],
  ["lower", "Keep orientation", "lower", { lower: "keepOrientation" }],
  ["lower", "Place on cut", "lower-place-on-cut", { lower: "placeOnCut" }],
  ["lower", "Flip", "lower-flip", { lower: "flip" }],
  ["both", "Upper Flip and Lower Keep orientation", "both-flip-upper", { upper: "flip", lower: "keepOrientation" }],
] as const;
const centerAt = (zValue: number): [number, number, number] => [135.5, 136, zValue];
const defaultSnap = { space: 0.3, bulge: 0.15 };
function legacyPlaneRequest(half: string, mode: string, placement?: Record<string, string>): CutRequest {
  const upper = { keep: half !== "lower", place_on_cut: false, flip: false };
  const lower = { keep: half !== "upper", place_on_cut: false, flip: false };
  if (mode === "upper" || mode === "both") upper.place_on_cut = true;
  if (mode === "lower-place-on-cut") {
    upper.keep = false;
    lower.keep = true;
    lower.place_on_cut = true;
  }
  if (mode === "lower-flip") {
    upper.keep = false;
    lower.keep = true;
    lower.flip = true;
  }
  if (mode === "upper-flip" || mode === "both-flip-upper") upper.flip = true;
  if (mode === "upper-keep-orientation" || mode === "upper-flip" || mode === "both-flip-upper")
    lower.keep = mode === "both-flip-upper";
  const placementUpper = placement?.upper;
  const placementLower = placement?.lower;
  if (placementUpper) {
    upper.keep = true;
    upper.place_on_cut = placementUpper === "placeOnCut";
    upper.flip = placementUpper === "flip";
  }
  if (placementLower) {
    lower.keep = true;
    lower.place_on_cut = placementLower === "placeOnCut";
    lower.flip = placementLower === "flip";
  }
  return planeRequest({
    plane: { center: centerAt(z), rotation_degrees: [0, 0, 0] },
    upper,
    lower,
    snap: defaultSnap,
    slice: false,
  });
}
const lanes = ["official", "seeded"] as const;
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function firstDifferentLine(actual: string, expected: string) {
  if (actual === expected) return null;
  const actualLines = actual.split("\n");
  const expectedLines = expected.split("\n");
  for (let index = 0; index < Math.max(actualLines.length, expectedLines.length); index++) {
    if (actualLines[index] !== expectedLines[index]) return index + 1;
  }
  throw new Error("Unequal G-code has no differing line");
}

function expectOrderedGcode(actual: string, references: (string | null)[], mode: string, info: TestInfo) {
  const laneDiffs = references.map((native, index) => ({
    lane: lanes[index],
    firstDifferentLine: firstDifferentLine(actual, native!),
  }));
  writeFileSync(info.outputPath("gcode-comparison.json"), JSON.stringify(laneDiffs));
  expect(laneDiffs, `ordered ${mode} G-code matches each Native lane`).toEqual(
    laneDiffs.map(({ lane }) => ({ lane, firstDifferentLine: null })),
  );
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

async function loadSolid(page: Page, fixture: string) {
  await call(page, "load", [...readFileSync(fixture)], fixture.split("/").at(-1));
  const scene = await call<PublicScene>(page, "scene");
  expect(scene.objects).toHaveLength(1);
  expect(scene.objects[0].instances).toHaveLength(1);
  expect(scene.objects[0].volumes).toHaveLength(1);
  return scene;
}

const halves = ["upper", "lower", "both"] as const;
const cases = [
  ...halves.map((half) => ({
    half,
    mode: half,
    fixture: prism,
    placement: undefined,
    title: `keeps ${half} and ${half === "both" ? "exports G-code for the overlapping halves" : "slices the replacement like Native"}`,
  })),
  ...placementCases.map(([half, choice, mode, placement]) => ({
    half,
    mode,
    fixture: frustum,
    placement,
    title: `places ${half} with ${choice}`,
  })),
];

for (const { half, mode, fixture, placement, title } of cases) {
  test(`Planar Cut ${title}`, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Cut chain probe was not provisioned");
    const heights = half === "both" ? [7, 5] : [half === "upper" ? 7 : 5];
    const request = legacyPlaneRequest(half, mode, placement);
    const { receipt, project } = runCut(probe!, fixture, request, info);
    expect(receipt).toMatchObject({ bed_z: z, object_count: heights.length, volume_count: heights.length });
    expect(receipt.objects.map(({ bed_z_min, bed_z_max }) => [bed_z_min, bed_z_max])).toEqual(
      heights.map((height) => (fixture === frustum ? [expect.closeTo(0, 8), expect.closeTo(height, 8)] : [0, height])),
    );
    const gcodeReferences = half === "both" ? [] : lanes.map((lane) => orcaPlate(project, 1, lane));
    test.skip(gcodeReferences.includes(null), "Both OrcaSlicer references are required");
    const before = await loadSolid(page, fixture);
    const layout = await call<PlaterLayout>(page, "cut", 0, 0, z, ...policies[half], placement);
    const after = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-scene.json"), JSON.stringify(after));

    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath("ares.gcode"), gcode);
    const normalized = normalize(gcode, "Ares");
    if (half === "both") {
      // The GUI exports the overlapping plate (BackgroundSlicingProcess.cpp:261,289).
      expect(/^G1 [^;\n]*\bE\d/m.test(normalized), "plate 1 G-code contains extrusion moves").toBe(true);
    }
    expectOrderedGcode(normalized, gcodeReferences, mode, info);

    const matrixMatch = (matrix: number[][]) =>
      columnMajor(matrix).map((value) => (fixture === frustum ? expect.closeTo(value, 8) : value));
    const receiptMatrices = receipt.objects.map(({ instances }) => instances.map(matrixMatch));
    const receiptVolumes = receipt.objects.map(({ volumes }) =>
      volumes.map(({ transform, vertices, triangles, mesh_sha1_f32le_indices_u32le }) => ({
        matrix: matrixMatch(transform),
        vertices,
        triangles,
        digest: mesh_sha1_f32le_indices_u32le,
      })),
    );
    const exported = half === "both" || fixture === frustum ? await exportedGeometry(page, project) : null;
    if (exported) {
      expect(exported.map(({ buildMatrix }) => buildMatrix)).toEqual(receiptMatrices.flat());
      expect(
        exported.map(({ volumes }) =>
          volumes.map(({ matrix, positions, indices }) => ({
            matrix,
            vertices: positions.length / 3,
            triangles: indices.length / 3,
            digest: indexedMeshSha1(positions, indices),
          })),
        ),
      ).toEqual(receiptVolumes);
    }
    expect(layout.objects.map(({ id }) => id)).toEqual(after.objects.map(({ id }) => id));
    expect(after.objects.map(({ id }) => id)).not.toContain(before.objects[0].id);
    expect(
      after.objects.map(({ name, volumes, instances }) => ({
        name,
        volumes: volumes.length,
        instances: instances.length,
      })),
    ).toEqual(receipt.objects.map(({ name }) => ({ name, volumes: 1, instances: 1 })));
    const matrices = after.objects.map(({ instances }) =>
      instances.map(({ matrix }) => [...matrix].map((value) => value + 0)),
    );
    expect(matrices).toEqual(receiptMatrices);
    expect(
      after.objects.map(({ volumes }) =>
        volumes.map((volume) => ({
          matrix: [...volume.matrix].map((value) => value + 0),
          vertices: volume.vertexCount,
          triangles: volume.indexCount / 3,
          digest: meshSha1(after, volume),
        })),
      ),
    ).toEqual(receiptVolumes);
    expect(after.plates[0].id).toBe(before.plates[0].id);
    expect(after.plates[0].instances).toHaveLength(receipt.object_count);
    expect(after.plates[0].instances).toEqual(
      expect.arrayContaining(after.objects.map(({ instances }) => instances[0].id)),
    );
  });
}

const tiltedCases = [
  ["upper", "Place on cut", "upper", { upper: "placeOnCut" }],
  ["upper", "Flip", "upper-flip", { upper: "flip" }],
  ["lower", "Place on cut", "lower-place-on-cut", { lower: "placeOnCut" }],
  ["lower", "Flip", "lower-flip", { lower: "flip" }],
  ["upper", "horizontal control", "horizontal-upper", { upper: "placeOnCut" }],
] as const;

for (const [half, choice, mode, placement] of tiltedCases) {
  test(`Tilted Cut ${half} ${choice}`, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca tilted Cut probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Tilted Cut probe was not provisioned");
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );
    const horizontal = mode === "horizontal-upper";
    const center = horizontal ? [135.5, 136, 5] : [136.25, 134.75, 5.5];
    const request = planeRequest({
      plane: { center: center as [number, number, number], rotation_degrees: horizontal ? [0, 0, 0] : [-18, 12, 0] },
      upper: { keep: half === "upper", place_on_cut: choice === "Place on cut", flip: choice === "Flip" },
      lower: { keep: half === "lower", place_on_cut: choice === "Place on cut", flip: choice === "Flip" },
      snap: defaultSnap,
      slice: false,
    });
    const { receipt, project } = runCut(probe!, frustum, request, info);
    expect(receipt).toMatchObject({
      plane_center: center,
      bed_z: center[2],
      rotation_degrees: horizontal ? [0, 0, 0] : [-18, 12, 0],
      object_count: 1,
      volume_count: 1,
    });
    const cutFrame = receipt.cut_frame!;
    const rotation = columnMajor(cutFrame.slice(0, 3).map((row) => row.slice(0, 3)));
    const plane = horizontal ? z : { center, rotation };
    const rejectSlice = mode === "lower-flip";
    const compareReopened = mode === "lower-place-on-cut";
    if (rejectSlice) for (const lane of lanes) nativeEmptyFirstLayer(project, lane, info);
    const references = rejectSlice || compareReopened ? [] : lanes.map((lane) => orcaPlate(project, 1, lane));
    const [exported] = await exportedGeometry(page, project);
    const [nativeObject] = receipt.objects;
    const [exportedVolume] = exported.volumes;
    const [nativeVolume] = nativeObject.volumes;
    const close = (values: number[], digits = 8) => values.map((value) => expect.closeTo(value, digits));
    expect(exported.buildMatrix).toEqual(close(columnMajor(nativeObject.instances[0])));
    expect(exportedVolume.matrix).toEqual(close(columnMajor(nativeVolume.transform)));
    expect(indexedMeshSha1(exportedVolume.positions, exportedVolume.indices)).toBe(
      nativeVolume.mesh_sha1_f32le_indices_u32le,
    );

    const before = await loadSolid(page, frustum);
    const layout = await call<PlaterLayout>(page, "cut", 0, 0, plane, ...policies[half], placement);
    const after = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-scene.json"), JSON.stringify(after));
    expect(after.objects).toHaveLength(1);
    const [object] = after.objects;
    expect(object.id).not.toBe(before.objects[0].id);
    expect(layout.objects.map(({ id }) => id)).toEqual([object.id]);
    expect(object.instances).toHaveLength(1);
    expect(object.volumes).toHaveLength(1);
    const [instance] = object.instances;
    const [volume] = object.volumes;
    expect(instance.matrix).toEqual(close(exported.buildMatrix, 6));
    expect(volume.matrix).toEqual(close(exportedVolume.matrix, 6));
    expect(meshSha1(after, volume)).toBe(nativeVolume.mesh_sha1_f32le_indices_u32le);
    expect(after.plates[0].instances).toEqual([instance.id]);

    const nativeBounds = cutZBounds(exportedVolume.positions, exportedVolume.matrix, exported.buildMatrix, cutFrame);
    const aresBounds = cutZBounds(after.positions, volume.matrix, instance.matrix, cutFrame);
    expect(nativeBounds.bed).toEqual([expect.closeTo(0, 6), expect.closeTo(nativeObject.bed_z_max, 6)]);
    expect(nativeBounds.capVertices).toBe(8);
    expect(aresBounds).toEqual({ bed: close(nativeBounds.bed, 6), cap: close(nativeBounds.cap, 6), capVertices: 8 });

    if (rejectSlice) {
      const sliced = call<string>(page, "slice", 1).catch((error: Error) => {
        writeFileSync(info.outputPath("ares-slice-error.txt"), error.message);
        throw error;
      });
      await expect(sliced).rejects.toThrow(/empty first layer/i);
    } else {
      let sliceReferences = references;
      if (compareReopened) {
        const saved = info.outputPath("ares-reopened.3mf");
        writeFileSync(saved, Uint8Array.from(await call<number[]>(page, "saveProject")));
        const savedGeometry = await exportedGeometry(page, saved);
        expect(
          savedGeometry.map(({ volumes }) =>
            volumes.map(({ positions, indices }) => indexedMeshSha1(positions, indices)),
          ),
        ).toEqual([[nativeVolume.mesh_sha1_f32le_indices_u32le]]);
        await loadSolid(page, saved);
        // The window grounds the objects of an opened project (`ensure_on_bed(true)`, Plater.cpp:10019,
        // Model.cpp:1909-1934) and the command line does not, so it gets the project the reopened session saves.
        const grounded = info.outputPath("ares-grounded.3mf");
        writeFileSync(grounded, Uint8Array.from(await call<number[]>(page, "saveProject")));
        const [{ buildMatrix, volumes: groundedVolumes }] = await exportedGeometry(page, grounded);
        const [{ positions, matrix }] = groundedVolumes;
        expect(cutZBounds(positions, matrix, buildMatrix, cutFrame).bed[0]).toBeCloseTo(0, 6);
        sliceReferences = lanes.map((lane) => orcaPlate(grounded, 1, lane));
      }
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath("ares.gcode"), gcode);
      expectOrderedGcode(normalize(gcode, "Ares"), sliceReferences, mode, info);
    }
  });
}

for (const mode of ["horizontal-parts", "tilted-parts", "horizontal-separate-keep"] as const) {
  test(`Cut to parts ${mode}`, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Cut to parts probe was not provisioned");
    const grouped = mode !== "horizontal-separate-keep";
    test.skip(
      grouped && lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );
    const request = planeRequest({
      plane: {
        center: mode === "tilted-parts" ? [136.25, 134.75, 5.5] : [135.5, 136, 5],
        rotation_degrees: mode === "tilted-parts" ? [-18, 12, 0] : [0, 0, 0],
      },
      upper: { keep: true, place_on_cut: false, flip: false },
      lower: { keep: true, place_on_cut: false, flip: false },
      to_parts: grouped,
      snap: defaultSnap,
      slice: false,
    });
    const { receipt, project } = runCut(probe!, frustum, request, info);
    expect(receipt).toMatchObject({ object_count: grouped ? 1 : 2, volume_count: 2 });
    expect(receipt.objects.map(({ volumes }) => volumes.length)).toEqual(grouped ? [2] : [1, 1]);
    expectCutArchive(await exportedGeometry(page, project), receipt.objects);

    const plane =
      mode === "tilted-parts"
        ? {
            center: receipt.plane_center!,
            rotation: columnMajor(receipt.cut_frame!.slice(0, 3).map((row) => row.slice(0, 3))),
          }
        : z;
    await loadSolid(page, frustum);
    const layout = grouped
      ? await call<PlaterLayout>(page, "cut", 0, 0, plane, { keepAsParts: true })
      : await call<PlaterLayout>(page, "cut", 0, 0, plane, true, true, {
          upper: "keepOrientation",
          lower: "keepOrientation",
        });
    const scene = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-scene.json"), JSON.stringify(scene));
    expectCutScene(scene, receipt.objects);
    expect(layout.objects.map(({ id }) => id)).toEqual(scene.objects.map(({ id }) => id));
    if (!grouped) return;

    const saved = info.outputPath("ares-saved.3mf");
    const bytes = await call<number[]>(page, "saveProject");
    writeFileSync(saved, Uint8Array.from(bytes));
    expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
    await call(page, "load", bytes, "ares-saved.3mf");
    const reopened = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-reopened-scene.json"), JSON.stringify(reopened));
    expectCutScene(reopened, receipt.reopened_objects!);

    const references = lanes.map((lane) => orcaPlate(saved, 1, lane));
    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath("ares.gcode"), gcode);
    expectOrderedGcode(normalize(gcode, "Ares"), references, mode, info);
  });
}

function cutZBounds(positions: number[], volume: readonly number[], instance: readonly number[], frame: number[][]) {
  const transform = (matrix: readonly number[], [x, y, localZ]: number[]) =>
    [0, 1, 2].map((row) => matrix[row] * x + matrix[row + 4] * y + matrix[row + 8] * localZ + matrix[row + 12]);
  const bed: number[] = [];
  const cap: number[] = [];
  for (let i = 0; i < positions.length; i += 3) {
    const original = transform(volume, positions.slice(i, i + 3));
    const distance = original.reduce((sum, value, axis) => sum + (value - frame[axis][3]) * frame[axis][2], 0);
    const [, , placedZ] = transform(instance, original);
    bed.push(placedZ);
    if (Math.abs(distance) < 1e-5) cap.push(placedZ);
  }
  const bounds = (values: number[]) => [Math.min(...values), Math.max(...values)];
  return { bed: bounds(bed), cap: bounds(cap), capVertices: cap.length };
}

for (const [label, args, message] of [
  ["invalid object", [99, 0, z, true, false], "there is no object 99"],
  ["invalid instance", [0, 99, z, true, false], /instance/i],
  ["no kept result", [0, 0, z, false, false], /keep|result|policy/i],
  ["non-finite plane", [0, 0, Number.NaN, true, false], /finite|plane|number|invalid type/i],
] as const) {
  test(`Planar Cut rejects ${label} without changing the session`, async ({ page }) => {
    await loadSolid(page, prism);
    const before = await call<PublicScene>(page, "scene");
    const error = await page.evaluate(async (values) => {
      try {
        await (window as unknown as { plater: Harness }).plater.cut(...values);
        return "cut unexpectedly succeeded";
      } catch (failure) {
        return failure instanceof Error ? failure.message : String(failure);
      }
    }, args);
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    if (typeof message === "string") expect(error).toBe(message);
    else expect(error).toMatch(message);
  });
}
