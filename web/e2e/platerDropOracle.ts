import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

export type DropReceipt = {
  source_pin: string;
  mode: "control" | "drop" | "drop-multi" | "drop-instance" | "drop-one" | "drop-part";
  ok: boolean;
  drop?: {
    before: { min: number[] };
    min_z: number;
    can_drop: boolean;
    displacement: number[];
    after: { min: number[] };
  };
  after_action: { object_count: number; objects: DropObjectReceipt[] };
  reopened: { object_count: number; objects: DropObjectReceipt[] };
  slices: { label: string; path: string; bytes: number; sha1: string }[];
};

type DropObjectReceipt = {
  name: string;
  instances: number[][][];
  volumes: { name: string; transform: number[][] }[];
};

const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

export function dropProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_DROP_OFFICIAL_BIN" : "ARES_ORCA_DROP_SEEDED_BIN",
    `Orca drop ${lane} probe`,
    "tools/chain-probe/drop.nix",
  );
}

export function runDropProbe(
  probe: string,
  lane: "official" | "seeded",
  fixture: string,
  info: TestInfo,
  mode: "drop" | "drop-multi" | "drop-instance" | "drop-one" | "drop-part" = "drop",
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "drop-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Drop probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe(sourcePin);

  const cwd = info.outputPath("native", lane);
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
  expect(run.status, `Native drop stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as DropReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(1);
  expect(receipt.drop?.can_drop).toBe(true);
  return { receipt, gcode };
}

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

/** The probe object after dropping: one object, its instance matrices and volume transforms. */
export function expectDropScene(scene: PublicScene, receipt: DropReceipt) {
  expect(scene.objects).toHaveLength(receipt.after_action.object_count);
  for (const [index, object] of scene.objects.entries()) {
    const expected = receipt.after_action.objects[index];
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
