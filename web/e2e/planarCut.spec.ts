import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout, Scene } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { orcaPlate, orcaPlateReference, runOrcaPlate } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";
const z = 5;
const policies = { upper: [true, false], lower: [false, true], both: [true, true] } as const;
type Mode = keyof typeof policies;
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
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
  mode: Mode;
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

const sha1 = (bytes: Uint8Array) => createHash("sha1").update(bytes).digest("hex");
const columnMajor = (rows: number[][]) => rows.flatMap((_, column) => rows.map((row) => row[column] + 0));

function meshSha1(scene: PublicScene, volume: Scene["objects"][number]["volumes"][number]) {
  const vertexStart = volume.vertexOffset * 3;
  const positions = scene.positions.slice(vertexStart, vertexStart + volume.vertexCount * 3);
  const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
  const bytes = Buffer.alloc((positions.length + indices.length) * 4);
  positions.forEach((position, index) => bytes.writeFloatLE(position, index * 4));
  indices.forEach((vertex, index) => bytes.writeUInt32LE(vertex, (positions.length + index) * 4));
  return sha1(bytes);
}

function nativeCut(probe: string, mode: Mode, info: TestInfo) {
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
  const count = mode === "both" ? 2 : 1;
  expect(receipt).toMatchObject({
    schema: 3,
    source_pin: sourcePin,
    entry: "Cut::perform_with_plane",
    mode,
    bed_z: z,
    ok: true,
    object_count: count,
    volume_count: count,
  });
  expect(receipt.objects.map(({ bed_z_min, bed_z_max }) => [bed_z_min, bed_z_max])).toEqual(
    mode === "both"
      ? [
          [0, 7],
          [0, 5],
        ]
      : [[0, mode === "upper" ? 7 : 5]],
  );
  expect(sha1(readFileSync(project))).toBe(receipt.project_sha1);
  return { receipt, project };
}

function buildTransforms(project: string) {
  const model = strFromU8(unzipSync(readFileSync(project))["3D/3dmodel.model"]);
  const buildItems = /<build\b[^>]*>([\s\S]*?)<\/build>/.exec(model)![1];
  return [...buildItems.matchAll(/<item\b[^>]*\btransform="([^"]+)"[^>]*\/>/g)].map(([, transform]) => {
    const values = transform.trim().split(/\s+/).map(Number);
    expect(values).toHaveLength(12);
    return values.flatMap((value, index) => (index % 3 === 2 ? [value, index === 11 ? 1 : 0] : [value]));
  });
}

function nativeConflict(project: string, lane: Lane, info: TestInfo) {
  const work = info.outputPath(`native-${lane}`);
  mkdirSync(work, { recursive: true });
  let status: number | null = 0;
  try {
    runOrcaPlate(project, 1, lane, work);
  } catch (error) {
    const run = error as { status: number | null; stdout?: Buffer; stderr?: Buffer };
    status = run.status;
    writeFileSync(join(work, "stdout"), run.stdout ?? "");
    writeFileSync(join(work, "stderr"), run.stderr ?? "");
  }
  expect(status, `${lane} process exit for CLI_GCODE_PATH_CONFLICTS`).toBe(155);
  const { return_code, plate_index, error_string } = JSON.parse(readFileSync(join(work, "result.json"), "utf8"));
  expect(return_code, `${lane} return_code`).toBe(-101);
  expect(plate_index, `${lane} plate_index`).toBe(1);
  expect(error_string, `${lane} error_string`).toMatch(/^ G-code conflicts detected after slicing\./);
  expect(
    readdirSync(work).filter((path) => path.endsWith(".gcode")),
    `${lane} G-code files`,
  ).toEqual([]);
  // The CLI writes its generic message to result.json and logs the conflicting pair separately.
  const log = readFileSync(join(work, "00000.log"), "utf8");
  const pair = /gcode path conflicts found between ([^\n]+) and ([^\n]+)/.exec(log)?.slice(1);
  expect(pair, `${lane} conflicting pair`).toBeDefined();
  return { return_code, plate_index, error_string, pair: pair! };
}

async function sliceOutcome(page: Page, info: TestInfo) {
  const result = await page.evaluate(async () => {
    try {
      const gcode = await (window as unknown as { plater: Harness }).plater.slice(1);
      return { gcode: gcode as string };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  });
  if (result.gcode !== undefined) writeFileSync(info.outputPath("ares.gcode"), result.gcode);
  const outcome = { error: result.error ?? null, gcodeBytes: Buffer.byteLength(result.gcode ?? "") };
  writeFileSync(info.outputPath("ares-outcome.json"), JSON.stringify(outcome));
  return outcome;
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

async function loadPrism(page: Page) {
  await call(page, "load", [...readFileSync(fixture)], "cut-prism.3mf");
  const scene = await call<PublicScene>(page, "scene");
  expect(scene.objects).toHaveLength(1);
  expect(scene.objects[0].instances).toHaveLength(1);
  expect(scene.objects[0].volumes).toHaveLength(1);
  return scene;
}

for (const mode of Object.keys(policies) as Mode[]) {
  const expected = mode === "both" ? "rejects slicing the overlap like Native" : "slices the replacement like Native";
  test(`Planar Cut keeps ${mode} and ${expected}`, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Cut chain probe was not provisioned");
    const { receipt, project } = nativeCut(probe!, mode, info);
    const references = lanes.map(orcaPlateReference);
    test.skip(references.includes(null), "Both OrcaSlicer references are required");
    const conflicts = mode === "both" ? lanes.map((lane) => nativeConflict(project, lane, info)) : null;
    const gcodeReferences = mode !== "both" ? lanes.map((lane) => orcaPlate(project, 1, lane)) : null;
    const receiptMatrices = receipt.objects.map(({ instances }) => instances.map(columnMajor));
    const exportedMatrices = mode === "both" ? buildTransforms(project) : null;
    if (conflicts) {
      expect(conflicts[0]).toEqual(conflicts[1]);
      expect(conflicts[0].pair).toEqual(receipt.objects.map(({ name }) => name));
      expect(exportedMatrices).toEqual(receiptMatrices.flat());
    }
    const before = await loadPrism(page);
    const layout = await call<PlaterLayout>(page, "cut", 0, 0, z, ...policies[mode]);
    const after = await call<PublicScene>(page, "scene");
    writeFileSync(info.outputPath("ares-scene.json"), JSON.stringify(after));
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
    if (exportedMatrices) expect(matrices.flat()).toEqual(exportedMatrices);
    expect(
      after.objects.map(({ volumes }) =>
        volumes.map((volume) => ({
          matrix: [...volume.matrix].map((value) => value + 0),
          vertices: volume.vertexCount,
          triangles: volume.indexCount / 3,
          digest: meshSha1(after, volume),
        })),
      ),
    ).toEqual(
      receipt.objects.map(({ volumes }) =>
        volumes.map(({ transform, vertices, triangles, mesh_sha1_f32le_indices_u32le }) => ({
          matrix: columnMajor(transform),
          vertices,
          triangles,
          digest: mesh_sha1_f32le_indices_u32le,
        })),
      ),
    );
    expect(after.plates[0].id).toBe(before.plates[0].id);
    expect(after.plates[0].instances).toHaveLength(receipt.object_count);
    expect(after.plates[0].instances).toEqual(
      expect.arrayContaining(after.objects.map(({ instances }) => instances[0].id)),
    );

    if (conflicts) {
      const outcome = await sliceOutcome(page, info);
      for (const [index, { pair }] of conflicts.entries()) {
        expect.soft(outcome, `Ares matches ${lanes[index]} plate 1 path conflict`).toEqual({
          error: `Found gcode path conflicts between object ${pair[0]} and ${pair[1]}`,
          gcodeBytes: 0,
        });
      }
    } else {
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath("ares.gcode"), gcode);
      const normalized = normalize(gcode, "Ares");
      for (const [index, native] of gcodeReferences!.entries()) {
        expect(normalized === native, `ordered ${mode} G-code matches ${lanes[index]} OrcaSlicer`).toBe(true);
      }
    }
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
      await loadPrism(page);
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
