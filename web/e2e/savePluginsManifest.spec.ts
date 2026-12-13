// Save Project writes no empty plugins manifest: the GUI's save_to_json rebuilds it through the capability resolver
// it always installs and erases it when nothing resolves (Config.cpp:1592-1602). The CLI keeps "plugins": [].
// See docs/architecture/web-save-empty-plugins-manifest.md.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { openProject, saveProject } from "./mixedFilamentProject";
import { oraclePath } from "./oracleEnv";
import { nativeSelection, PROJECT_CONFIG, presetSelectProbe } from "./presetSelectOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = join(root, "tests/parity/mixed-filament-runtime/physical-control.3mf");
const config = (path: string) =>
  JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]!)) as Record<string, unknown>;

for (const leg of ["official", "seeded"] as const) {
  test(`Save Project of a ${leg} OrcaSlicer CLI resave writes the GUI's config without the empty plugins manifest`, async ({
    page,
  }, info) => {
    const probe = presetSelectProbe();
    test.skip(probe === null, "Requires the OrcaSlicer preset-select probe");
    const variable = leg === "official" ? "ORCA_APPDIR" : "ORCA_REPLAY_BIN";
    test.skip(
      oraclePath(variable, `${leg} OrcaSlicer 2.5.0`, "the pinned 3MF export reference") === null,
      `Requires the ${leg} OrcaSlicer`,
    );
    const work = info.outputPath("resave");
    mkdirSync(work, { recursive: true });
    const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
    execFileSync(
      join(root, "scripts", leg === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh"),
      ["--arrange", "0", "--orient", "0", "--outputdir", work, "--export-3mf", "resaved.3mf", fixture],
      {
        cwd: work,
        env: { ...process.env, ORCA_REPLAY_CPU: cpu, ORCA_REPLAY_SEED: "0" },
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
    const resaved = join(work, "resaved.3mf");
    expect(config(resaved).plugins, "the CLI keeps the empty manifest").toEqual([]);

    const gui = JSON.parse(
      nativeSelection(probe!, `${info.outputPath("native-opened")}/`, resaved, ["BBL"]).full_fff_config,
    ) as Record<string, unknown>;
    expect(gui.plugins, "the probe serializes without a capability resolver").toEqual([]);
    // The GUI's resolver resolves no capability, so save_to_json erases the manifest (Config.cpp:1596-1601).
    delete gui.plugins;

    await openProject(page, resaved);
    const saved = await saveProject(page, info.outputPath("saved", "physical-control.3mf"));
    expect(saved).toEqual(gui);
  });
}
