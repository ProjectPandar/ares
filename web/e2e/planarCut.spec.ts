import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout, Scene } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { orcaPlate } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const prism = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const frustum = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";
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
const lanes = ["official", "seeded"] as const;
type PublicScene = Omit<Scene, "positions" | "indices"> & { positions: number[]; indices: number[] };
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

interface CutReceipt {
  schema: number;
  source_pin: string;
  entry: string;
  mode: string;
  bed_z: number;
  ok: boolean;
  object_count: number;
  volume_count: number;
  project_sha1: string;
  objects: {
    name: string;
    instances: number[][][];
    bed_z_min: number;
    bed_z_max: number;
    volumes: {
      transform: number[][];
      vertices: number;
      triangles: number;
      mesh_sha1_f32le_indices_u32le: string;
    }[];
  }[];
}

function firstDifferentLine(actual: string, expected: string) {
  if (actual === expected) return null;
  const actualLines = actual.split("\n");
  const expectedLines = expected.split("\n");
  for (let index = 0; index < Math.max(actualLines.length, expectedLines.length); index++) {
    if (actualLines[index] !== expectedLines[index]) return index + 1;
  }
  throw new Error("Unequal G-code has no differing line");
}

const sha1 = (bytes: Uint8Array) => createHash("sha1").update(bytes).digest("hex");
const columnMajor = (rows: number[][]) => rows.flatMap((_, column) => rows.map((row) => row[column] + 0));

function meshSha1(scene: PublicScene, volume: Scene["objects"][number]["volumes"][number]) {
  const vertexStart = volume.vertexOffset * 3;
  const positions = scene.positions.slice(vertexStart, vertexStart + volume.vertexCount * 3);
  const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
  return indexedMeshSha1(positions, indices);
}

function indexedMeshSha1(positions: number[], indices: number[]) {
  const bytes = Buffer.alloc((positions.length + indices.length) * 4);
  positions.forEach((position, index) => bytes.writeFloatLE(position, index * 4));
  indices.forEach((vertex, index) => bytes.writeUInt32LE(vertex, (positions.length + index) * 4));
  return sha1(bytes);
}

function nativeCut(probe: string, fixture: string, mode: string, heights: readonly number[], info: TestInfo) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "cut-plane");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Cut probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe(sourcePin);

  const cwd = info.outputPath("native");
  const [home, config, data, cache] = ["home", "config", "data", "cache"].map((part) => join(cwd, part));
  for (const path of [home, config, data, cache]) mkdirSync(path, { recursive: true });
  const project = join(cwd, "cut.3mf");
  const manifest = join(cwd, "manifest.json");
  const args = [mode, fixture, resources, data, project, manifest];
  const env = {
    HOME: home,
    XDG_CONFIG_HOME: config,
    XDG_DATA_HOME: data,
    XDG_CACHE_HOME: cache,
    LC_ALL: "C",
    TZ: "UTC",
  };
  const run = spawnSync(probe, args, { cwd, env: { ...process.env, ...env }, encoding: "utf8", timeout: 120_000 });
  writeFileSync(join(cwd, "argv.json"), JSON.stringify({ argv: [probe, ...args], env, status: run.status }));
  writeFileSync(join(cwd, "stdout"), run.stdout ?? "");
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native ${mode} stderr: ${run.stderr}`).toBe(0);

  const receipt: CutReceipt = JSON.parse(readFileSync(manifest, "utf8"));
  if (fixture === frustum) expect(receipt.schema).toBe(4);
  else expect([3, 4]).toContain(receipt.schema);
  expect(receipt).toMatchObject({
    source_pin: sourcePin,
    entry: "Cut::perform_with_plane",
    mode,
    bed_z: z,
    ok: true,
    object_count: heights.length,
    volume_count: heights.length,
  });
  expect(receipt.objects.map(({ bed_z_min, bed_z_max }) => [bed_z_min, bed_z_max])).toEqual(
    heights.map((height) => (fixture === frustum ? [expect.closeTo(0, 8), expect.closeTo(height, 8)] : [0, height])),
  );
  expect(sha1(readFileSync(project))).toBe(receipt.project_sha1);
  return { receipt, project };
}

async function exportedGeometry(page: Page, project: string) {
  const entries = unzipSync(readFileSync(project), { filter: (entry) => entry.name.endsWith(".model") });
  const files = Object.fromEntries(Object.entries(entries).map(([name, bytes]) => [name, strFromU8(bytes)]));
  return page.evaluate((archive) => {
    const rootPath = "3D/3dmodel.model";
    const parser = new DOMParser();
    const rootModel = parser.parseFromString(archive[rootPath], "application/xml");
    const objectById = (document: Document, id: string) => document.querySelector(`resources > object[id="${id}"]`)!;
    const transform = (element: Element) => {
      const values = element.getAttribute("transform")!.trim().split(/\s+/).map(Number);
      return Array.from({ length: 4 }, (_, column) => [
        ...values.slice(column * 3, column * 3 + 3).map((value) => value + 0),
        column === 3 ? 1 : 0,
      ]).flat();
    };
    const coordinates = (elements: NodeListOf<Element>, axes: string[]) =>
      Array.from(elements).flatMap((element) => axes.map((axis) => Number(element.getAttribute(axis)!)));
    return Array.from(rootModel.querySelectorAll("build > item"), (item) => ({
      buildMatrix: transform(item),
      volumes: Array.from(
        objectById(rootModel, item.getAttribute("objectid")!).querySelectorAll("components > component"),
        (component) => {
          const path = component.getAttributeNS(
            "http://schemas.microsoft.com/3dmanufacturing/production/2015/06",
            "path",
          )!;
          const volumeModel = parser.parseFromString(archive[path.slice(1)], "application/xml");
          const object = objectById(volumeModel, component.getAttribute("objectid")!);
          return {
            matrix: transform(component),
            positions: coordinates(object.querySelectorAll("vertices > vertex"), ["x", "y", "z"]),
            indices: coordinates(object.querySelectorAll("triangles > triangle"), ["v1", "v2", "v3"]),
          };
        },
      ),
    }));
  }, files);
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
    const { receipt, project } = nativeCut(probe!, fixture, mode, heights, info);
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
    const laneDiffs = gcodeReferences.map((native, index) => ({
      lane: lanes[index],
      firstDifferentLine: firstDifferentLine(normalized, native!),
    }));
    writeFileSync(info.outputPath("gcode-comparison.json"), JSON.stringify(laneDiffs));
    expect(laneDiffs, `ordered ${mode} G-code matches each Native lane`).toEqual(
      laneDiffs.map(({ lane }) => ({ lane, firstDifferentLine: null })),
    );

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

for (const [label, args, message] of [
  ["invalid object", [99, 0, z, true, false], "there is no object 99"],
  ["invalid instance", [0, 99, z, true, false], /instance/i],
  ["no kept result", [0, 0, z, false, false], /keep|result|policy/i],
  ["non-finite plane", [0, 0, Number.NaN, true, false], /finite|plane|number|invalid type/i],
  ["multiple volumes", [0, 0, z, true, false], /volume|solid/i],
] as const) {
  test(`Planar Cut rejects ${label} without changing the session`, async ({ page }) => {
    if (label === "multiple volumes") {
      await call(page, "loadMultipart", [...readFileSync(cube)]);
    } else {
      await loadSolid(page, prism);
    }
    const before = await call<PublicScene>(page, "scene");
    if (label === "multiple volumes") {
      expect(before.objects).toHaveLength(1);
      expect(before.objects[0].volumes).toHaveLength(2);
    }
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
