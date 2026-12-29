import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { strFromU8, unzipSync } from "fflate";
import { fileURLToPath } from "node:url";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, meshSha1, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

export type CloneMode =
  "control" | "clone1" | "clone2" | "group1" | "group2" | "paste_after_delete" | "paste_after_cut";

export type CloneObjectReceipt = {
  name: string;
  auto_drop: boolean;
  printable: boolean[];
  instances: number[][][];
  volumes: {
    name: string;
    type: number;
    vertices: number;
    triangles: number;
    mesh_sha1_f32le_indices_u32le: string;
    transform: number[][];
    bed_bounds: number[][];
  }[];
  bed_z_min: number;
  bed_z_max: number;
};

export type CloneReceipt = {
  source_pin: string;
  mode: CloneMode;
  ok: boolean;
  action?: { count: number; displacements: number[][] };
  after_action: { object_count: number; objects: CloneObjectReceipt[] };
  reopened: { object_count: number; objects: CloneObjectReceipt[] };
  slices: { label: string; path?: string; bytes?: number; sha1?: string; empty?: boolean; error?: string }[];
};

const sourcePin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

export function cloneProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_CLONE_SELECTION_OFFICIAL_BIN" : "ARES_ORCA_CLONE_SELECTION_SEEDED_BIN",
    `Orca clone-selection ${lane} probe`,
    "tools/chain-probe/clone-selection.nix",
  );
}

export function runCloneProbe(
  probe: string,
  lane: "official" | "seeded",
  mode: CloneMode,
  fixture: string,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "clone-selection-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Clone selection probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe(sourcePin);

  const cwd = info.outputPath("native", lane, mode);
  const data = join(cwd, "data");
  mkdirSync(data, { recursive: true });
  const project = join(cwd, "result.3mf");
  const gcode = join(cwd, "result.gcode");
  const manifest = join(cwd, "result.json");
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu)) throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the probe CPU`);
  const run = spawnSync("taskset", ["-c", cpu, probe, mode, fixture, resources, data, project, gcode, manifest], {
    cwd,
    env: { ...process.env, ORCA_REPLAY_SEED: "0", LC_ALL: "C", TZ: "UTC" },
    encoding: "utf8",
    timeout: 420_000,
  });
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native clone-selection stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as CloneReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(1);
  return { receipt, gcode, stored: project };
}

/** The probe slice produced a G-code file (not an error/empty record). */
export const probeSliced = (receipt: CloneReceipt) => receipt.slices[0].path !== undefined;

/**
 * Arranges and slices the probe's stored clone archive with the Native CLI
 * (`--arrange 1` forces the arrangement, OrcaSlicer.cpp:5051-5062): the
 * stored-file arrange route the clone dialog's checkbox is compared over.
 */
export function nativeArrangedGcode(stored: string, lane: "official" | "seeded", info: TestInfo) {
  const work = info.outputPath("native-arrange", lane);
  mkdirSync(work, { recursive: true });
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
  const script = lane === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  execFileSync(
    `${repositoryRoot}scripts/${script}`,
    ["--arrange", "1", "--slice", "1", "--outputdir", `${work}/`, stored],
    {
      cwd: work,
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, ORCA_REPLAY_SEED: "0", ORCA_REPLAY_CPU: cpu },
    },
  );
  const gcode = readFileSync(`${work}/plate_1.gcode`, "utf8");
  // The CLI sizes nozzle_volume_type to one entry per nozzle (OrcaSlicer.cpp:3415-3495, 2dff8748),
  // while the plater's full_fff_config keeps the stored short vector (PresetBundle.cpp:4429-4449).
  const config = JSON.parse(strFromU8(unzipSync(readFileSync(stored))["Metadata/project_settings.config"])) as {
    nozzle_volume_type?: string | string[];
  };
  if (config.nozzle_volume_type === undefined) return gcode;
  const value = Array.isArray(config.nozzle_volume_type)
    ? config.nozzle_volume_type.join(",")
    : config.nozzle_volume_type;
  return gcode.replace(/^; nozzle_volume_type = .*$/m, `; nozzle_volume_type = ${value}`);
}

/** `ModelVolumeType` (Model.hpp:355-370) as the scene names it (precise-seam subtypes read as modifiers). */
const volumeTypeNames: Record<number, string> = {
  0: "ModelPart",
  1: "NegativeVolume",
  2: "ParameterModifier",
  3: "SupportBlocker",
  4: "SupportEnforcer",
  5: "ParameterModifier",
  6: "ParameterModifier",
  7: "ParameterModifier",
  8: "ParameterModifier",
  9: "ParameterModifier",
  10: "ParameterModifier",
};

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

/**
 * Scene after an arrange: object order may change and instance matrices are
 * the arranger's, but names, volume types and meshes are the clone's.
 */
export function expectCloneShapes(scene: PublicScene, receipt: CloneReceipt) {
  expect(scene.objects).toHaveLength(receipt.after_action.object_count);
  const unmatched = [...receipt.after_action.objects];
  for (const object of scene.objects) {
    const meshes = object.volumes.map((volume) => meshSha1(scene, volume));
    const at = unmatched.findIndex(
      (expected) =>
        expected.name === object.name &&
        expected.instances.length === object.instances.length &&
        expected.volumes.length === object.volumes.length &&
        expected.volumes.every((volume, index) => meshes[index] === volume.mesh_sha1_f32le_indices_u32le),
    );
    expect(at, ` scene object ${object.name} matched in receipt`).toBeGreaterThanOrEqual(0);
    unmatched.splice(at, 1);
  }
  expect(unmatched).toHaveLength(0);
}

/** Scene objects and volumes after the clone, against the probe receipt. */
export function expectCloneScene(scene: PublicScene, receipt: CloneReceipt) {
  expect(scene.objects).toHaveLength(receipt.after_action.object_count);
  for (const [index, object] of scene.objects.entries()) {
    const expected = receipt.after_action.objects[index];
    expect(object.name, `object ${index} name`).toBe(expected.name);
    expect(object.instances, `object ${index} instances`).toHaveLength(expected.instances.length);
    for (const [instanceIndex, instance] of object.instances.entries()) {
      expect(instance.matrix, `object ${index} instance ${instanceIndex} matrix`).toEqual(
        closeMatrix(expected.instances[instanceIndex]),
      );
    }
    expect(object.volumes, `object ${index} volumes`).toHaveLength(expected.volumes.length);
    for (const [volumeIndex, volume] of object.volumes.entries()) {
      const expectedVolume = expected.volumes[volumeIndex];
      expect(volume.name, `object ${index} volume ${volumeIndex} name`).toBe(expectedVolume.name);
      expect(volume.type, `object ${index} volume ${volumeIndex} type`).toBe(volumeTypeNames[expectedVolume.type]);
      expect(volume.matrix, `object ${index} volume ${volumeIndex} matrix`).toEqual(
        closeMatrix(expectedVolume.transform),
      );
      expect(meshSha1(scene, volume), `object ${index} volume ${volumeIndex} mesh`).toBe(
        expectedVolume.mesh_sha1_f32le_indices_u32le,
      );
    }
  }
  // The stored archive round-trips the same objects, volumes and matrices.
  expect(receipt.reopened.object_count).toBe(receipt.after_action.object_count);
  for (const [index, object] of receipt.reopened.objects.entries()) {
    const expected = receipt.after_action.objects[index];
    expect(object.name).toBe(expected.name);
    expect(object.instances).toEqual(expected.instances);
    expect(object.volumes.map(({ mesh_sha1_f32le_indices_u32le }) => mesh_sha1_f32le_indices_u32le)).toEqual(
      expected.volumes.map(({ mesh_sha1_f32le_indices_u32le }) => mesh_sha1_f32le_indices_u32le),
    );
  }
}
