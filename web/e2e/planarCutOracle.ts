import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Scene } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { runOrcaPlate } from "./platerOracle";

const sourcePin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
export const sha1 = (bytes: Uint8Array) => createHash("sha1").update(bytes).digest("hex");

export type PublicScene = Omit<Scene, "positions" | "indices"> & { positions: number[]; indices: number[] };

type CutObjectReceipt = {
  name: string;
  instances: number[][][];
  bed_z_min: number;
  bed_z_max: number;
  volumes: {
    name: string;
    model_part: boolean;
    transform: number[][];
    vertices: number;
    triangles: number;
    open_edges?: number;
    mesh_sha1_f32le_indices_u32le: string;
    bed_bounds: number[][];
  }[];
};

interface CutReceipt {
  schema: number;
  source_pin: string;
  entry: string;
  mode: string;
  bed_z: number;
  cut_frame?: number[][];
  plane_center?: number[];
  plane_normal?: number[];
  rotation_degrees?: number[];
  ok: boolean;
  object_count: number;
  volume_count: number;
  project_sha1: string;
  objects: CutObjectReceipt[];
  reopened_objects?: CutObjectReceipt[];
}

export const columnMajor = (rows: number[][]) => rows.flatMap((_, column) => rows.map((row) => row[column] + 0));

export function indexedMeshSha1(positions: number[], indices: number[]) {
  const bytes = Buffer.alloc((positions.length + indices.length) * 4);
  positions.forEach((position, index) => bytes.writeFloatLE(position, index * 4));
  indices.forEach((vertex, index) => bytes.writeUInt32LE(vertex, (positions.length + index) * 4));
  return sha1(bytes);
}

export function volumePositions(scene: PublicScene, volume: Scene["objects"][number]["volumes"][number]) {
  const vertexStart = volume.vertexOffset * 3;
  return scene.positions.slice(vertexStart, vertexStart + volume.vertexCount * 3);
}

export function meshSha1(scene: PublicScene, volume: Scene["objects"][number]["volumes"][number]) {
  const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
  return indexedMeshSha1(volumePositions(scene, volume), indices);
}

function openEdgeCount(indices: number[]) {
  // Native pairs oppositely directed occurrences of the same indexed edge.
  const balance = new Map<string, number>();
  for (let i = 0; i < indices.length; i += 3) {
    for (let side = 0; side < 3; side++) {
      const from = indices[i + side];
      const to = indices[i + ((side + 1) % 3)];
      const key = `${Math.min(from, to)}:${Math.max(from, to)}`;
      balance.set(key, (balance.get(key) ?? 0) + (from < to ? 1 : -1));
    }
  }
  return [...balance.values()].reduce((total, count) => total + Math.abs(count), 0);
}

const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));

export function placedBounds(positions: number[], volume: readonly number[], instance: readonly number[]) {
  const point = (matrix: readonly number[], [x, y, z]: number[]) =>
    [0, 1, 2].map((axis) => matrix[axis] * x + matrix[axis + 4] * y + matrix[axis + 8] * z + matrix[axis + 12]);
  const points = Array.from({ length: positions.length / 3 }, (_, i) =>
    point(instance, point(volume, positions.slice(3 * i, 3 * i + 3))),
  );
  return [0, 1, 2].map((axis) => {
    const values = points.map((world) => world[axis]);
    return [Math.min(...values), Math.max(...values)];
  });
}

export function expectCutScene(scene: PublicScene, objects: CutObjectReceipt[]) {
  expect(scene.objects).toHaveLength(objects.length);
  for (const [index, object] of scene.objects.entries()) {
    const reference = objects[index];
    expect(object.name).toBe(reference.name);
    expect(object.instances).toHaveLength(1);
    expect(reference.instances).toHaveLength(1);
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
      const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
      const positions = volumePositions(scene, volume);
      expect(indexedMeshSha1(positions, indices)).toBe(expected.mesh_sha1_f32le_indices_u32le);
      if (expected.open_edges !== undefined) expect(openEdgeCount(indices)).toBe(expected.open_edges);
      expect(placedBounds(positions, volume.matrix, instance.matrix)).toEqual(expected.bed_bounds.map(close));
    }
  }
  expect(scene.plates[0].instances).toEqual(scene.objects.map(({ instances }) => instances[0].id));
}

export function expectCutArchive(geometry: Awaited<ReturnType<typeof exportedGeometry>>, objects: CutObjectReceipt[]) {
  expect(geometry).toHaveLength(objects.length);
  for (const [index, object] of geometry.entries()) {
    const reference = objects[index];
    expect(object.buildMatrix).toEqual(close(columnMajor(reference.instances[0])));
    expect(object.volumes).toHaveLength(reference.volumes.length);
    for (const [part, { positions, indices, matrix }] of object.volumes.entries()) {
      const expected = reference.volumes[part];
      expect(matrix).toEqual(close(columnMajor(expected.transform)));
      expect(indexedMeshSha1(positions, indices)).toBe(expected.mesh_sha1_f32le_indices_u32le);
    }
  }
}

export function expectSceneGeometry(scene: PublicScene, geometry: Awaited<ReturnType<typeof exportedGeometry>>) {
  expect(scene.objects).toHaveLength(geometry.length);
  for (const [index, { instances, volumes }] of scene.objects.entries()) {
    const reference = geometry[index];
    expect(instances[0].matrix).toEqual(close(reference.buildMatrix));
    expect(volumes).toHaveLength(reference.volumes.length);
    for (const [part, volume] of volumes.entries()) {
      const { positions, indices, matrix } = reference.volumes[part];
      expect(volume.matrix).toEqual(close(matrix));
      expect(meshSha1(scene, volume)).toBe(indexedMeshSha1(positions, indices));
    }
  }
}

export function nativeCut(
  probe: string,
  fixture: string,
  mode: string,
  info: TestInfo,
  input = mode,
  groove = false,
  rejected = false,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", groove ? "cut-groove" : "cut-plane");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Cut probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe(sourcePin);

  const cwd = info.outputPath("native");
  const [home, config, data, cache] = ["home", "config", "data", "cache"].map((part) => join(cwd, part));
  for (const path of [home, config, data, cache]) mkdirSync(path, { recursive: true });
  const project = join(cwd, "cut.3mf");
  const manifest = join(cwd, "manifest.json");
  const args = [input, fixture, resources, data, project, manifest];
  const env = {
    HOME: home,
    XDG_CONFIG_HOME: config,
    XDG_DATA_HOME: data,
    XDG_CACHE_HOME: cache,
    LC_ALL: "C",
    TZ: "UTC",
  };
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu))
    throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the one CPU the Native probe runs on`);
  const run = spawnSync("taskset", ["-c", cpu, probe, ...args], {
    cwd,
    env: { ...process.env, ...env },
    encoding: "utf8",
    timeout: 120_000,
  });
  writeFileSync(join(cwd, "argv.json"), JSON.stringify({ argv: [probe, ...args], env, status: run.status }));
  writeFileSync(join(cwd, "stdout"), run.stdout ?? "");
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native ${mode} stderr: ${run.stderr}`).toBe(0);

  const receipt: CutReceipt = JSON.parse(readFileSync(manifest, "utf8"));
  expect(receipt).toMatchObject({
    source_pin: sourcePin,
    mode,
    ok: true,
  });
  if (rejected) {
    expect(receipt.entry).toBeUndefined();
    expect(existsSync(project)).toBe(false);
  } else {
    expect(receipt.entry).toBe(groove ? "Cut::perform_with_groove" : "Cut::perform_with_plane");
    expect(sha1(readFileSync(project))).toBe(receipt.project_sha1);
  }
  return { receipt, project };
}

export function nativeEmptyFirstLayer(project: string, lane: "official" | "seeded", info: TestInfo) {
  const work = info.outputPath("native", lane);
  mkdirSync(work, { recursive: true });
  let status = 0;
  try {
    runOrcaPlate(project, 1, lane, work);
  } catch (error) {
    const failure = error as { status: number; stdout?: Buffer; stderr?: Buffer };
    status = failure.status;
    writeFileSync(join(work, "stdout"), failure.stdout ?? "");
    writeFileSync(join(work, "stderr"), failure.stderr ?? "");
  }
  expect(status, `${lane} failed slicing plate 1`).toBe(156);
  expect(JSON.parse(readFileSync(join(work, "result.json"), "utf8"))).toMatchObject({
    plate_index: 1,
    return_code: -100,
    error_string: expect.stringMatching(/empty first layer/i),
  });
  expect(readdirSync(work, { recursive: true, encoding: "utf8" }).filter((name) => name.endsWith(".gcode"))).toEqual(
    [],
  );
}

export async function exportedGeometry(page: Page, project: string) {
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
