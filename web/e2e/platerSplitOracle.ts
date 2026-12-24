import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, meshSha1, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

type SplitVolumeReceipt = {
  name: string;
  vertices: number;
  triangles: number;
  transform: number[][];
  mesh_sha1_f32le_indices_u32le: string;
};

export type SplitObjectReceipt = {
  name: string;
  auto_drop: boolean;
  instances: number[][][];
  volumes: SplitVolumeReceipt[];
};

export type SplitReceipt = {
  source_pin: string;
  mode: "objects" | "objects-keep-z" | "parts";
  ok: boolean;
  after_split: { object_count: number; volume_count: number; objects: SplitObjectReceipt[] };
  reopened: { object_count: number; volume_count: number; objects: SplitObjectReceipt[] };
  slices: { label: string; path?: string; bytes?: number; sha1?: string; error?: string }[];
};

const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

export function splitProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_SPLIT_OFFICIAL_BIN" : "ARES_ORCA_SPLIT_SEEDED_BIN",
    `Orca split ${lane} probe`,
    "tools/chain-probe/split.nix",
  );
}

export function runSplitProbe(
  probe: string,
  lane: "official" | "seeded",
  mode: SplitReceipt["mode"],
  fixture: string,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "split-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Split probe resources at ${resources}`).toBe(true);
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
  expect(run.status, `Native split ${mode} stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as SplitReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(receipt.after_split.object_count);
  return { receipt, project };
}

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

export function expectSplitScene(scene: PublicScene, objects: SplitObjectReceipt[]) {
  expect(scene.objects).toHaveLength(objects.length);
  for (const [index, object] of scene.objects.entries()) {
    const expected = objects[index];
    expect(object.name).toBe(expected.name);
    expect(object.instances[0]?.auto_drop ?? true).toBe(expected.auto_drop);
    expect(object.instances).toHaveLength(expected.instances.length);
    for (const [instanceIndex, instance] of object.instances.entries()) {
      expect(instance.matrix).toEqual(closeMatrix(expected.instances[instanceIndex]));
    }
    expect(object.volumes).toHaveLength(expected.volumes.length);
    for (const [volumeIndex, volume] of object.volumes.entries()) {
      const reference = expected.volumes[volumeIndex];
      expect(volume.name).toBe(reference.name);
      expect(volume.vertexCount).toBe(reference.vertices);
      expect(volume.indexCount).toBe(reference.triangles * 3);
      expect(volume.matrix).toEqual(closeMatrix(reference.transform));
      expect(meshSha1(scene, volume)).toBe(reference.mesh_sha1_f32le_indices_u32le);
    }
  }
  expect(scene.plates[0].instances).toEqual(scene.objects.flatMap(({ instances }) => instances.map(({ id }) => id)));
}
