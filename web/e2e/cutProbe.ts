import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { TestInfo } from "@playwright/test";

export const cutSourcePin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";

export type Vec3 = [number, number, number];
export type Axis = "upper" | "lower";
export type ConnectorType = "plug" | "dowel" | "snap";
export type ConnectorStyle = "prism" | "frustum";
export type ConnectorShape = "triangle" | "square" | "hexagon" | "circle";

export interface CutSide {
  keep: boolean;
  place_on_cut: boolean;
  flip: boolean;
}

export interface CutConnectorRequest {
  type: ConnectorType;
  style: ConnectorStyle;
  shape: ConnectorShape;
  position: Vec3;
  radius: number;
  height: number;
  radius_tolerance: number;
  height_tolerance: number;
  z_angle: number;
}

export interface CutCopyRequest {
  offset: Vec3;
  rotation_degrees: Vec3;
  mirror: Vec3;
}

export interface CutGrooveRequest {
  inverse_zoom: number;
  depth: number;
  width: number;
  flaps_angle_degrees: number;
  angle_degrees: number;
  depth_tolerance: number;
  width_tolerance: number;
  count: number;
  gap: number;
}

export interface CutRequest {
  operation: "plane" | "groove";
  plane: { center: Vec3; rotation_degrees: Vec3 };
  upper: CutSide;
  lower: CutSide;
  to_parts: boolean;
  keep_paint: boolean;
  snap: { space: number; bulge: number };
  connectors?: CutConnectorRequest[];
  copies?: CutCopyRequest[];
  groove?: CutGrooveRequest;
  slice?: boolean;
  move_lower?: Vec3;
}

export type PlaneRequestOptions = Omit<
  CutRequest,
  "operation" | "upper" | "lower" | "to_parts" | "keep_paint" | "snap"
> &
  Partial<Pick<CutRequest, "upper" | "lower" | "to_parts" | "keep_paint" | "snap">>;

const side = (overrides: Partial<CutSide> = {}): CutSide => ({
  keep: true,
  place_on_cut: false,
  flip: false,
  ...overrides,
});

export function planeRequest({
  plane,
  upper = side({ place_on_cut: true }),
  lower = side(),
  to_parts = false,
  keep_paint = false,
  snap = { space: 0.3, bulge: 0.15 },
  ...rest
}: PlaneRequestOptions): CutRequest {
  return { operation: "plane", plane, upper, lower, to_parts, keep_paint, snap, ...rest };
}

export function grooveRequest({
  plane,
  upper = side({ place_on_cut: true }),
  lower = side(),
  to_parts = false,
  keep_paint = false,
  snap = { space: 0.3, bulge: 0.15 },
  ...rest
}: PlaneRequestOptions & { groove: CutGrooveRequest }): CutRequest {
  return { operation: "groove", plane, upper, lower, to_parts, keep_paint, snap, ...rest };
}

export const cutBedOffset: Vec3 = [135.5, 136, 6];

export function cutPlane(z = 5, rotationDegrees: Vec3 = [0, 0, 0]) {
  return { center: [135.5, 136, z] as Vec3, rotation_degrees: rotationDegrees };
}

export function cutSide(keep = true, placeOnCut = false, flip = false): CutSide {
  return { keep, place_on_cut: placeOnCut, flip };
}

export function connectorAt(
  plane: { center: Vec3; rotation_degrees: Vec3 },
  entry: {
    type: ConnectorType;
    style?: ConnectorStyle;
    shape?: ConnectorShape;
    center: [number, number] | Vec3;
    radius: number;
    height: number;
    radius_tolerance?: number;
    height_tolerance?: number;
    z_angle?: number;
  },
): CutConnectorRequest {
  let position: Vec3;
  if (entry.center.length === 3) {
    position = [
      entry.center[0] - cutBedOffset[0],
      entry.center[1] - cutBedOffset[1],
      entry.center[2] - cutBedOffset[2],
    ];
  } else {
    const [rx, ry, rz] = plane.rotation_degrees.map((value) => (value * Math.PI) / 180);
    const [sx, cx] = [Math.sin(rx), Math.cos(rx)];
    const [sy, cy] = [Math.sin(ry), Math.cos(ry)];
    const [sz, cz] = [Math.sin(rz), Math.cos(rz)];
    const normal = [cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx];
    const dz =
      -(normal[0] * (entry.center[0] - plane.center[0]) + normal[1] * (entry.center[1] - plane.center[1])) / normal[2];
    position = [
      entry.center[0] - cutBedOffset[0],
      entry.center[1] - cutBedOffset[1],
      plane.center[2] + dz - cutBedOffset[2],
    ];
  }
  return {
    type: entry.type,
    style: entry.style ?? "prism",
    shape: entry.shape ?? "circle",
    position,
    radius: entry.radius,
    height: entry.height,
    radius_tolerance: entry.radius_tolerance ?? 0,
    height_tolerance: entry.height_tolerance ?? 0,
    z_angle: entry.z_angle ?? 0,
  };
}

export type CutObjectReceipt = {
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
    [key: string]: unknown;
  }[];
  [key: string]: unknown;
};

export type PathConflict = { object_names: [string, string]; bottom_z: number };

export interface CutReceipt {
  source_pin: string;
  entry?: string;
  bed_z?: number;
  cut_frame?: number[][];
  plane_center?: number[];
  plane_normal?: number[];
  rotation_degrees?: number[];
  ok: boolean;
  object_count: number;
  volume_count: number;
  project_sha1?: string;
  objects: CutObjectReceipt[];
  reopened_objects?: CutObjectReceipt[];
  path_conflict?: PathConflict | null;
  attributes?: string[];
  [key: string]: unknown;
}

export function shiftedCenter(center: Vec3, rotationDegrees: Vec3, localXShift = 0, normalShift = 0): Vec3 {
  const [rx, ry, rz] = rotationDegrees.map((value) => (value * Math.PI) / 180);
  const [sx, cx] = [Math.sin(rx), Math.cos(rx)];
  const [sy, cy] = [Math.sin(ry), Math.cos(ry)];
  const [sz, cz] = [Math.sin(rz), Math.cos(rz)];
  const col0 = [cz * cy, sz * cy, -sy];
  const col2 = [cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx];
  return [
    center[0] + col0[0] * localXShift + col2[0] * normalShift,
    center[1] + col0[1] * localXShift + col2[1] * normalShift,
    center[2] + col0[2] * localXShift + col2[2] * normalShift,
  ];
}

export const sha1 = (bytes: Uint8Array) => createHash("sha1").update(bytes).digest("hex");

export function cutProbePaths(probe: string) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "cut-plane");
  const resources = join(share, "resources");
  if (!existsSync(resources)) throw new Error(`Cut probe resources at ${resources} do not exist`);
  const pin = readFileSync(join(share, "source-pin"), "utf8").trim();
  if (pin !== cutSourcePin) throw new Error(`Cut probe source pin ${pin} != ${cutSourcePin}`);
  return { share, resources };
}

let caseCounter = 0;

export function runCut(
  probe: string,
  fixture: string,
  request: CutRequest,
  info: TestInfo,
  options: { rejected?: boolean; gcode?: boolean } = {},
) {
  const { resources } = cutProbePaths(probe);
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu))
    throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the one CPU the Native probe runs on`);
  const cwd = info.outputPath(`native-${++caseCounter}`);
  const [home, config, data, cache] = ["home", "config", "data", "cache"].map((part) => join(cwd, part));
  for (const path of [home, config, data, cache]) mkdirSync(path, { recursive: true });
  const input = join(cwd, "case.json");
  writeFileSync(input, JSON.stringify(request));
  const project = join(cwd, options.gcode ? "plate.gcode" : "cut.3mf");
  if (options.gcode) writeFileSync(project, "");
  const manifest = join(cwd, "manifest.json");
  const args = [input, fixture, resources, data, project, manifest];
  const run = spawnSync("taskset", ["-c", cpu, probe, ...args], {
    cwd,
    encoding: "utf8",
    timeout: 120_000,
    env: {
      ...process.env,
      HOME: home,
      XDG_CONFIG_HOME: config,
      XDG_DATA_HOME: data,
      XDG_CACHE_HOME: cache,
      LC_ALL: "C",
      TZ: "UTC",
    },
  });
  writeFileSync(join(cwd, "argv.json"), JSON.stringify({ argv: [probe, ...args], status: run.status }));
  writeFileSync(join(cwd, "stdout"), run.stdout ?? "");
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  if (run.error) throw run.error;
  if (run.status !== 0) throw new Error(`Native cut probe failed (${run.status}): ${run.stderr}\n${run.stdout}`);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as CutReceipt;
  if (receipt.source_pin !== cutSourcePin) throw new Error(`Unexpected source pin ${receipt.source_pin}`);
  if (options.rejected) {
    if (receipt.entry !== undefined) throw new Error(`Expected rejected cut, got entry ${receipt.entry}`);
    if (existsSync(project)) throw new Error(`Rejected cut wrote ${project}`);
  } else if (receipt.ok && !receipt.entry) {
    throw new Error(`Cut probe returned no entry: ${JSON.stringify(receipt)}`);
  }
  return { receipt, project, request };
}
