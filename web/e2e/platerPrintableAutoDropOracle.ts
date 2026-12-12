import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { columnMajor, type PublicScene } from "./planarCutOracle";
import { oraclePath } from "./oracleEnv";

export type PrintableAutoDropMode =
  | "control"
  | "toggle-printable-object0"
  | "toggle-printable-instance0-1"
  | "toggle-auto-drop-object0"
  | "set-printable-all-true"
  | "set-printable-all-false"
  | "set-auto-drop-all-true"
  | "set-auto-drop-all-false";

export type PrintableAutoDropReceipt = {
  source_pin: string;
  mode: PrintableAutoDropMode;
  ok: boolean;
  action?: { value: boolean; instance?: number };
  after_action: { object_count: number; objects: PrintableAutoDropObjectReceipt[] };
  reopened: { object_count: number; objects: PrintableAutoDropObjectReceipt[] };
  slices: { label: string; path?: string; bytes?: number; sha1?: string; empty?: boolean; error?: string }[];
};

type PrintableAutoDropObjectReceipt = {
  name: string;
  auto_drop: boolean;
  printable: boolean[];
  instances: number[][][];
  volumes: { name: string; transform: number[][] }[];
};

const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

export function printableAutoDropProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_PRINTABLE_AUTO_DROP_OFFICIAL_BIN" : "ARES_ORCA_PRINTABLE_AUTO_DROP_SEEDED_BIN",
    `Orca printable-auto-drop ${lane} probe`,
    "tools/chain-probe/printable-auto-drop.nix",
  );
}

export function runPrintableAutoDropProbe(
  probe: string,
  lane: "official" | "seeded",
  mode: PrintableAutoDropMode,
  fixture: string,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "printable-auto-drop-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Printable/Auto-Drop probe resources at ${resources}`).toBe(true);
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
  expect(run.status, `Native printable-auto-drop stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as PrintableAutoDropReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode, ok: true });
  expect(receipt.slices).toHaveLength(1);
  return { receipt, gcode };
}

/** The probe slice produced a G-code file (not an error/empty record). */
export const probeSliced = (receipt: PrintableAutoDropReceipt) => receipt.slices[0].path !== undefined;

const closeMatrix = (matrix: number[][]) => columnMajor(matrix).map((value) => expect.closeTo(value, 6));

/** Scene flags and instance matrices after the action, against the probe receipt. */
export function expectPrintableAutoDropScene(scene: PublicScene, receipt: PrintableAutoDropReceipt) {
  expect(scene.objects).toHaveLength(receipt.after_action.object_count);
  for (const [index, object] of scene.objects.entries()) {
    const expected = receipt.after_action.objects[index];
    expect(object.name).toBe(expected.name);
    expect(object.instances).toHaveLength(expected.instances.length);
    for (const [instanceIndex, instance] of object.instances.entries()) {
      expect(instance.printable, `object ${index} instance ${instanceIndex} printable`).toBe(
        expected.printable[instanceIndex],
      );
      expect(instance.auto_drop, `object ${index} instance ${instanceIndex} auto_drop`).toBe(expected.auto_drop);
      expect(instance.matrix).toEqual(closeMatrix(expected.instances[instanceIndex]));
    }
    expect(object.volumes).toHaveLength(expected.volumes.length);
    for (const [volumeIndex, volume] of object.volumes.entries()) {
      expect(volume.name).toBe(expected.volumes[volumeIndex].name);
      expect(volume.matrix).toEqual(closeMatrix(expected.volumes[volumeIndex].transform));
    }
  }
  // The stored archive round-trips the same flags and matrices.
  expect(receipt.reopened.object_count).toBe(receipt.after_action.object_count);
  for (const [index, object] of receipt.reopened.objects.entries()) {
    expect(object.printable).toEqual(receipt.after_action.objects[index].printable);
    expect(object.auto_drop).toBe(receipt.after_action.objects[index].auto_drop);
  }
}
