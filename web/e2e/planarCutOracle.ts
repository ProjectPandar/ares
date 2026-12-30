import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Scene } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { runOrcaPlate } from "./platerOracle";
import {
  grooveRequest,
  planeRequest,
  runCut,
  shiftedCenter,
  type CutConnectorRequest,
  type CutRequest,
  type Vec3,
} from "./cutProbe";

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

const legacyOffset: Vec3 = [135.5, 136, 6];

function legacyConnector(
  entry: Record<string, unknown>,
  planeCenter: Vec3,
  rotationDegrees: Vec3,
): CutConnectorRequest {
  const center = entry.center as number[];
  let position: Vec3;
  if (center.length === 3) {
    position = [center[0] - legacyOffset[0], center[1] - legacyOffset[1], center[2] - legacyOffset[2]];
  } else {
    const [rx, ry, rz] = rotationDegrees.map((value) => (value * Math.PI) / 180);
    const [sx, cx] = [Math.sin(rx), Math.cos(rx)];
    const [sy, cy] = [Math.sin(ry), Math.cos(ry)];
    const [sz, cz] = [Math.sin(rz), Math.cos(rz)];
    const normal = [cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx];
    const dz = -(normal[0] * (center[0] - planeCenter[0]) + normal[1] * (center[1] - planeCenter[1])) / normal[2];
    position = [center[0] - legacyOffset[0], center[1] - legacyOffset[1], planeCenter[2] + dz - legacyOffset[2]];
  }
  const lower = (value: unknown) => String(value).toLowerCase();
  return {
    type: lower(entry.type) as CutConnectorRequest["type"],
    style: lower(entry.style ?? "Prism") as CutConnectorRequest["style"],
    shape: lower(entry.shape ?? "Circle") as CutConnectorRequest["shape"],
    position,
    radius: Number(entry.radius),
    height: Number(entry.height),
    radius_tolerance: Number(entry.radius_tolerance ?? 0),
    height_tolerance: Number(entry.height_tolerance ?? 0),
    z_angle: Number(entry.z_angle ?? 0),
  };
}

function legacyModeRequest(mode: string): CutRequest {
  const plane = { center: [135.5, 136, 5] as Vec3, rotation_degrees: [0, 0, 0] as Vec3 };
  const snap = { space: 0.3, bulge: 0.15 };
  const connector = (
    type: CutConnectorRequest["type"],
    style: CutConnectorRequest["style"],
    shape: CutConnectorRequest["shape"],
    position: Vec3 = [1.25, -1, -1],
    radiusTolerance = 0.25,
    heightTolerance = 0.5,
  ): CutConnectorRequest => ({
    type,
    style,
    shape,
    position,
    radius: 1.5,
    height: 1.5,
    radius_tolerance: radiusTolerance,
    height_tolerance: heightTolerance,
    z_angle: 0,
  });
  const second: Vec3 = [-1.75, 2, -1];
  const dowel = connector("dowel", "prism", "square");
  const plug = (style: CutConnectorRequest["style"], shape: CutConnectorRequest["shape"], pos?: Vec3) =>
    connector("plug", style, shape, pos);
  const snapC = (pos?: Vec3, radial = 0.25, axial = 0.5) => connector("snap", "prism", "circle", pos, radial, axial);
  let connectors: CutConnectorRequest[] = [];
  if (mode === "square-dowel" || mode === "dowel-one") connectors = [dowel];
  else if (mode === "dowel-two") connectors = [dowel, { ...dowel, position: second }];
  else if (mode === "plug-prism") connectors = [plug("prism", "square")];
  else if (mode === "plug-frustum") connectors = [plug("frustum", "square")];
  else if (mode === "round-plug-prism") connectors = [plug("prism", "circle")];
  else if (mode === "round-plug-frustum") connectors = [plug("frustum", "circle")];
  else if (mode === "two-plug-prism") connectors = [plug("prism", "square"), plug("prism", "square", second)];
  else if (mode === "snap") connectors = [snapC()];
  else if (mode === "single-snap") connectors = [snapC(second, 0.125, 0.375)];
  else if (mode === "two-snaps") connectors = [snapC(), snapC([-1.25, 1, -1])];
  else if (mode === "snap-one") connectors = [snapC()];
  else if (mode === "snap-two") connectors = [snapC(), snapC(second)];
  else if (mode === "single-plug") connectors = [plug("prism", "circle")];
  else if (mode === "plug-then-snap") connectors = [plug("prism", "circle"), snapC(second, 0.125, 0.375)];
  else if (mode === "snap-then-plug") connectors = [snapC(second, 0.125, 0.375), plug("prism", "circle")];
  else if (mode === "no-connector") connectors = [];
  else throw new Error(`unknown legacy cut mode ${mode}`);
  return planeRequest({ plane, connectors, snap, slice: false });
}

function legacyJsonRequest(path: string, groove: boolean): CutRequest {
  const input = JSON.parse(readFileSync(path, "utf8")) as Record<string, unknown>;
  const bedZ = Number(input.bed_z ?? 5);
  const rotation = (input.rotation_degrees as Vec3 | undefined) ?? [0, 0, 0];
  const center = shiftedCenter(
    [135.5, 136, bedZ],
    rotation,
    Number(input.local_x_shift ?? 0),
    Number(input.normal_shift ?? 0),
  );
  if (groove) {
    const g = (input.groove ?? {}) as Record<string, unknown>;
    return grooveRequest({
      plane: { center, rotation_degrees: rotation },
      groove: {
        inverse_zoom: Number(g.inverse_zoom ?? input.inverse_zoom ?? 1 / 16),
        depth: Number(g.depth ?? 1),
        width: Number(g.width ?? 4),
        flaps_angle_degrees: Number(g.flaps_angle_degrees ?? 60),
        angle_degrees: Number(g.angle_degrees ?? 0),
        depth_tolerance: Number(g.depth_tolerance ?? 0.1),
        width_tolerance: Number(g.width_tolerance ?? 0.1),
        count: Number(g.count ?? 1),
        gap: Number(g.gap ?? 10),
      },
    });
  }
  const connectors = ((input.connectors as Record<string, unknown>[] | undefined) ?? []).map((entry) =>
    legacyConnector(entry, center, rotation),
  );
  return planeRequest({
    plane: { center, rotation_degrees: rotation },
    connectors,
    snap: {
      space: Number(input.snap_space_proportion ?? 0.3),
      bulge: Number(input.snap_bulge_proportion ?? 0.15),
    },
    slice: false,
  });
}

function legacySchema(mode: string, input: string, fixture: string, groove: boolean): number {
  if (groove || input !== mode) return 10;
  if (mode === "square-dowel" || mode.startsWith("dowel-")) return 7;
  if (mode === "snap" || mode === "two-snaps" || mode === "snap-one" || mode === "snap-two") return 9;
  if (mode === "single-snap") return 10;
  if (mode === "plug-then-snap" || mode === "snap-then-plug" || mode === "single-plug") return 10;
  if (mode === "no-connector") return fixture.includes("cut-frustum") ? 8 : 9;
  if (mode.includes("plug") || mode.startsWith("plug-") || mode.startsWith("round-plug")) return 8;
  return 10;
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
  const request = groove || input !== mode ? legacyJsonRequest(input, groove) : legacyModeRequest(mode);
  const result = runCut(probe, fixture, request, info, { rejected });
  const receipt = result.receipt as unknown as CutReceipt & Record<string, unknown>;
  receipt.schema = legacySchema(mode, input, fixture, groove);
  receipt.mode = mode;
  const offset = legacyOffset;
  receipt.connector_bed_positions = (request.connectors ?? []).map((entry) => [
    entry.position[0] + offset[0],
    entry.position[1] + offset[1],
    entry.position[2] + offset[2],
  ]);
  return { receipt, project: result.project };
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
