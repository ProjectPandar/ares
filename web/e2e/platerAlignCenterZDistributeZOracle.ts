import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

export type AlignCenterZDistributeZMode = "align-center-z" | "distribute-z";

export type AlignCenterZDistributeZReceipt = {
  source_pin: string;
  mode: "control" | AlignCenterZDistributeZMode;
  ok: boolean;
  plate0_center: number[];
  align_center_z?: {
    selection_center_z: number;
    entries: { object: number; instance: number; displacement: number[] }[];
    objects_selected: number;
  };
  distribute_z?: {
    min_center_z: number;
    max_center_z: number;
    interval: number;
    entries_sorted: { object: number; instance: number; displacement: number[] }[];
    objects_selected: number;
  };
  before_action: { object_count: number; objects: AlignObjectReceipt[] };
  after_action: { object_count: number; objects: AlignObjectReceipt[] };
  reopened: { object_count: number; objects: AlignObjectReceipt[] };
  slices: { label: string; path: string; bytes: number; sha1: string }[];
};

type AlignObjectReceipt = {
  name: string;
  instances: number[][][];
  volumes: { name: string; transform: number[][] }[];
};

type AlignModelReceipt = { object_count: number; objects: AlignObjectReceipt[] };

const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

export function alignCenterZDistributeZProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official"
      ? "ARES_ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_OFFICIAL_BIN"
      : "ARES_ORCA_ALIGN_CENTERZ_DISTRIBUTEZ_SEEDED_BIN",
    `Orca align-centerz-distributez ${lane} probe`,
    "tools/chain-probe/align-centerz-distributez.nix",
  );
}

export function runAlignCenterZDistributeZProbe(
  probe: string,
  lane: "official" | "seeded",
  mode: AlignCenterZDistributeZMode,
  fixture: string,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "align-centerz-distributez-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Align-centerz-distributez probe resources at ${resources}`).toBe(true);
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
    timeout: 300_000,
  });
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native ${mode} stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as AlignCenterZDistributeZReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(1);
  const applied = mode === "align-center-z" ? receipt.align_center_z : receipt.distribute_z;
  expect(applied?.objects_selected).toBeGreaterThan(1);
  return { receipt, gcode };
}

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

/** The probe model: object names, instance matrices and volume transforms. */
export function expectAlignCenterZDistributeZScene(scene: PublicScene, model: AlignModelReceipt) {
  expect(scene.objects).toHaveLength(model.object_count);
  for (const [index, object] of scene.objects.entries()) {
    const expected = model.objects[index];
    expect(object.name).toBe(expected.name);
    expect(object.instances).toHaveLength(expected.instances.length);
    for (const [instanceIndex, instance] of object.instances.entries()) {
      expect(instance.matrix).toEqual(closeMatrix(expected.instances[instanceIndex]));
    }
    expect(object.volumes).toHaveLength(expected.volumes.length);
    for (const [volumeIndex, volume] of object.volumes.entries()) {
      expect(volume.name).toBe(expected.volumes[volumeIndex].name);
      expect(volume.matrix).toEqual(closeMatrix(expected.volumes[volumeIndex].transform));
    }
  }
}
