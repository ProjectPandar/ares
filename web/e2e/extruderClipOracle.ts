import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { oraclePath } from "./oracleEnv";

type ExtruderClipReceipt = {
  source_pin: string;
  mode: "loaded" | "restore";
  ok: boolean;
  filament_count: number;
  loaded: { name: string; extruder: number | null }[];
  sliced: { name: string; extruder: number | null }[];
  slices: { label: string; path: string; bytes: number; sha1: string }[];
};

const sourcePin = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";

export function extruderClipProbeForLane(lane: "official" | "seeded") {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_EXTRUDER_CLIP_OFFICIAL_BIN" : "ARES_ORCA_EXTRUDER_CLIP_SEEDED_BIN",
    `Orca extruder-clip ${lane} probe`,
    "tools/chain-probe/extruder-clip.nix",
  );
}

/** Native's slice of `project` with every object's `extruder` set back to `extruder` after the load. */
export function runRestoreProbe(
  probe: string,
  lane: "official" | "seeded",
  project: string,
  extruder: number,
  info: TestInfo,
) {
  const share = join(dirname(realpathSync(probe)), "..", "share", "extruder-clip-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Extruder-clip probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe(sourcePin);

  const cwd = info.outputPath("native", lane);
  const data = join(cwd, "data");
  mkdirSync(data, { recursive: true });
  // The GUI reopens a save into a print preset holding `plugins = []` (Preset.cpp:1395,1773; Config.cpp:491).
  // The probe applies the save onto full_print_config(), which lacks it (PrintConfig.cpp:10305), so the input
  // gets that default when the save has no manifest; every other member stays byte-identical.
  const members = unzipSync(readFileSync(project));
  const settings = strFromU8(members["Metadata/project_settings.config"]!);
  if (!/^\t"plugins": /m.test(settings)) {
    const next = [...settings.matchAll(/^\t"([^"]+)": /gm)].find(([, key]) => key! > "plugins")!;
    members["Metadata/project_settings.config"] = strToU8(
      `${settings.slice(0, next.index)}\t"plugins": [],\n${settings.slice(next.index)}`,
    );
  }
  const input = join(cwd, basename(project));
  writeFileSync(input, zipSync(members));
  const gcode = join(cwd, "result.gcode");
  const manifest = join(cwd, "result.json");
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu)) throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the probe CPU`);
  const run = spawnSync(
    "taskset",
    ["-c", cpu, probe, "restore", `${extruder}`, input, resources, data, gcode, manifest],
    {
      cwd,
      env: { ...process.env, ORCA_REPLAY_SEED: "0", LC_ALL: "C", TZ: "UTC" },
      encoding: "utf8",
      timeout: 300_000,
    },
  );
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native extruder-clip stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as ExtruderClipReceipt;
  expect(receipt).toMatchObject({ source_pin: sourcePin, mode: "restore", ok: true });
  expect(receipt.slices).toHaveLength(1);
  return { receipt, gcode: readFileSync(gcode, "utf8") };
}
