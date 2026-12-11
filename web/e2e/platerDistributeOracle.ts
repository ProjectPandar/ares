import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

export type DistributeMode = "distribute-x" | "distribute-y";

export type DistributeReceipt = {
  source_pin: string;
  mode: "control" | DistributeMode;
  ok: boolean;
  plate0_center: number[];
  distribute_x?: {
    min_center_x: number;
    max_center_x: number;
    interval: number;
    entries_sorted: { object: number; instance: number; displacement: number[] }[];
    objects_selected: number;
  };
  distribute_y?: {
    min_center_y: number;
    max_center_y: number;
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

export function distributeProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_DISTRIBUTE_OFFICIAL_BIN" : "ARES_ORCA_DISTRIBUTE_SEEDED_BIN",
    `Orca distribute ${lane} probe`,
    "tools/chain-probe/distribute.nix",
  );
}

export function runDistributeProbe(
  probe: string,
  lane: "official" | "seeded",
  mode: DistributeMode,
  fixture: string,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "distribute-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Distribute probe resources at ${resources}`).toBe(true);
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
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as DistributeReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(1);
  const applied = mode === "distribute-x" ? receipt.distribute_x : receipt.distribute_y;
  expect(applied?.objects_selected).toBeGreaterThan(2);
  expect(applied?.entries_sorted).toHaveLength(3);
  return { receipt, gcode };
}

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

/** The probe model: object names, instance matrices and volume transforms. */
export function expectDistributeScene(scene: PublicScene, model: AlignModelReceipt) {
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
