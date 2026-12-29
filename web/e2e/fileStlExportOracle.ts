import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { oraclePath } from "./oracleEnv";

export type ExportStlLane = "official" | "seeded";

export type ExportStlProbe = {
  mode: string;
  notices: string[];
  suggested?: string;
  files: Map<string, Uint8Array>;
};

export function exportStlProbeForLane(lane: ExportStlLane) {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_EXPORT_STL_OFFICIAL_BIN" : "ARES_ORCA_EXPORT_STL_SEEDED_BIN",
    `Orca export-STL ${lane} probe`,
    "tools/chain-probe/export-stl.nix",
  );
}

export function runExportStlProbe(
  probe: string,
  lane: ExportStlLane,
  mode: string,
  fixture: string,
  info: TestInfo,
): ExportStlProbe {
  const share = join(dirname(realpathSync(probe)), "..", "share", "export-stl-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Export STL probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe("3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a");
  const cwd = info.outputPath("native", lane, `${basename(fixture)}-${mode.replaceAll(":", "-")}`);
  rmSync(cwd, { recursive: true, force: true });
  const out = join(cwd, "out");
  const data = join(cwd, "data");
  mkdirSync(out, { recursive: true });
  mkdirSync(data, { recursive: true });
  const manifest = join(cwd, "manifest.json");
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu)) throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the probe CPU`);
  const run = spawnSync("taskset", ["-c", cpu, probe, mode, fixture, resources, data, out, manifest], {
    cwd,
    env: { ...process.env, ORCA_REPLAY_SEED: "0", LC_ALL: "C", TZ: "UTC" },
    encoding: "utf8",
    timeout: 120_000,
  });
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native export-STL stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as {
    notices: string[];
    suggested_stl?: string;
    written: { name: string; bytes: number }[];
  };
  const files = new Map<string, Uint8Array>();
  for (const entry of receipt.written) {
    const bytes = readFileSync(join(out, entry.name));
    expect(bytes.length).toBe(entry.bytes);
    files.set(entry.name, bytes);
  }
  return { mode, notices: receipt.notices, suggested: receipt.suggested_stl, files };
}
