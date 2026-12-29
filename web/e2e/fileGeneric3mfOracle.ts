import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, type TestInfo } from "@playwright/test";
import { unzipSync } from "fflate";
import { oraclePath } from "./oracleEnv";

export type Generic3mfLane = "official" | "seeded";

export type Generic3mfProbe = {
  archive: Buffer;
  members: Map<string, Uint8Array>;
  order: string[];
};

export function export3mfProbeForLane(lane: Generic3mfLane) {
  return oraclePath(
    lane === "official" ? "ARES_ORCA_EXPORT_3MF_OFFICIAL_BIN" : "ARES_ORCA_EXPORT_3MF_SEEDED_BIN",
    `Orca export-Generic-3MF ${lane} probe`,
    "tools/chain-probe/export-3mf.nix",
  );
}

export function runExport3mfProbe(
  probe: string,
  lane: Generic3mfLane,
  fixture: string,
  info: TestInfo,
): Generic3mfProbe {
  const share = join(dirname(realpathSync(probe)), "..", "share", "export-3mf-actions");
  const resources = join(share, "resources");
  expect(existsSync(resources), `Export 3MF probe resources at ${resources}`).toBe(true);
  expect(readFileSync(join(share, "source-pin"), "utf8").trim()).toBe("3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a");
  const cwd = info.outputPath(
    "native",
    lane,
    fixture
      .split("/")
      .pop()!
      .replace(/\.3mf$/i, ""),
  );
  rmSync(cwd, { recursive: true, force: true });
  const out = join(cwd, "out");
  const data = join(cwd, "data");
  mkdirSync(out, { recursive: true });
  mkdirSync(data, { recursive: true });
  const manifest = join(cwd, "manifest.json");
  const cpu = process.env.ORCA_REPLAY_CPU;
  if (!cpu || !/^\d+$/.test(cpu)) throw new Error(`ORCA_REPLAY_CPU=${cpu ?? "(unset)"} must name the probe CPU`);
  const run = spawnSync("taskset", ["-c", cpu, probe, "generic", fixture, resources, data, out, manifest], {
    cwd,
    env: { ...process.env, ORCA_REPLAY_SEED: "0", LC_ALL: "C", TZ: "UTC" },
    encoding: "utf8",
    timeout: 120_000,
  });
  writeFileSync(join(cwd, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `Native export-3mf stderr: ${run.stderr}`).toBe(0);
  const receipt = JSON.parse(readFileSync(manifest, "utf8")) as { ok: boolean; path: string };
  expect(receipt.ok).toBe(true);
  const archive = readFileSync(receipt.path);
  const unpacked = unzipSync(archive);
  return { archive, members: new Map(Object.entries(unpacked)), order: Object.keys(unpacked) };
}
