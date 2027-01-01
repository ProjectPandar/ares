import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { customOnlyLane } from "./customOnlyOracle";
import { oraclePath } from "./oracleEnv";
import { normalize, WINDOW_AMS_COUNTS } from "./orcaGcode";
import { withoutCliGroups } from "./platerExport";
import { type NativeSelection, nativeSelection, PROJECT_CONFIG, presetSelectProbe } from "./presetSelectOracle";
import {
  cstyle,
  openedSelection,
  setConfigLine,
  withGuiProjectOptions,
  withSelectedPresets,
} from "./selectedPresetLines";
import { nativeConfigDef } from "./settingsOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

/** One build item of the oracle project: its plate identity and column-major matrix. */
export type OracleItem = {
  objectId: number;
  instanceId: number;
  identifyId: number;
  matrix: readonly number[];
};
/** One plate: the loaded plate (0-based) whose metadata it keeps, or `null` for an added plate, and its items. */
export type OraclePlate = { source: number | null; items: OracleItem[] };
/** The session's prime tower positions, `[wipe_tower_x, wipe_tower_y]` with one entry per plate. */
export type OracleTowers = readonly [readonly number[], readonly number[]];

/** The app session's tower positions from the viewport probe (`PlaterLayout.wipeTower`). */
export async function probedTowers(page: Page): Promise<OracleTowers> {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    wipeTower: OracleTowers;
  };
  return probe.wipeTower;
}

/** A column-major 4x4 matrix: rotations applied in order about the origin, then `offset`. */
export function matrix(
  rotations: readonly (readonly number[][])[],
  offset: readonly [number, number, number],
): number[] {
  const multiply = (a: readonly number[][], b: readonly number[][]) =>
    a.map((row) => [0, 1, 2].map((column) => row.reduce((sum, value, k) => sum + value * b[k][column], 0)));
  const linear = rotations.reduce<number[][]>(
    (acc, rotation) => multiply(rotation, acc),
    [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
  );
  return [0, 1, 2, 3].flatMap((column) =>
    column === 3 ? [...offset, 1] : [...[0, 1, 2].map((row) => linear[row][column]), 0],
  );
}

export const aboutX = (degrees: number) => {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  return [
    [1, 0, 0],
    [0, cos, -sin],
    [0, sin, cos],
  ];
};
export const aboutZ = (degrees: number) => {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  return [
    [cos, -sin, 0],
    [sin, cos, 0],
    [0, 0, 1],
  ];
};

const attribute = (element: string, name: string) => new RegExp(`${name}="([^"]*)"`).exec(element)![1];

/** `3D/3dmodel.model` build items with the plates' matrices (`bbs_3mf.cpp:8050-8073`, 3MF 3x4 column order). */
function rewriteBuild(model: string, items: OracleItem[]) {
  const seen = new Map<number, number>();
  return model.replace(/<item [^>]*\/>/g, (item) => {
    const objectId = Number(attribute(item, "objectid"));
    const instanceId = seen.get(objectId) ?? 0;
    seen.set(objectId, instanceId + 1);
    const { matrix: m } = items.find((entry) => entry.objectId === objectId && entry.instanceId === instanceId)!;
    const transform = [0, 1, 2, 3].flatMap((column) => [0, 1, 2].map((row) => String(m[column * 4 + row]))).join(" ");
    return item.replace(/transform="[^"]*"/, `transform="${transform}"`);
  });
}

/** `model_settings.config` plates (`bbs_3mf.cpp:7918`): a loaded plate keeps its metadata, an added one has the defaults. */
function rewritePlates(settings: string, plates: OraclePlate[]) {
  const blocks = [...settings.matchAll(/ {2}<plate>\n[\s\S]*?<\/plate>\n/g)].map(([block]) => block);
  const first = settings.indexOf("  <plate>");
  const last = settings.lastIndexOf("</plate>\n") + "</plate>\n".length;
  const written = plates.map(({ source, items }, index) => {
    const metadata =
      source === null
        ? ['    <metadata key="plater_name" value=""/>', '    <metadata key="locked" value="false"/>']
        : blocks[source]
            .split("\n")
            .filter((line) => line.startsWith("    <metadata") && !line.includes('"plater_id"'));
    const instances = items.map(
      ({ objectId, instanceId, identifyId }) =>
        `    <model_instance>\n      <metadata key="object_id" value="${objectId}"/>\n      <metadata key="instance_id" value="${instanceId}"/>\n      <metadata key="identify_id" value="${identifyId}"/>\n    </model_instance>\n`,
    );
    return `  <plate>\n    <metadata key="plater_id" value="${index + 1}"/>\n${metadata.map((line) => `${line}\n`).join("")}${instances.join("")}  </plate>\n`;
  });
  return `${settings.slice(0, first)}${written.join("")}${settings.slice(last)}`;
}

/** `filament_sequence.json`: one entry per plate, kept from its source plate. */
function rewriteSequences(sequences: string, plates: OraclePlate[]) {
  const old = JSON.parse(sequences) as Record<string, unknown>;
  const empty = { nozzle_sequence: [], optimal_assignment: [], sequence: [] };
  return JSON.stringify(
    Object.fromEntries(
      plates.map(({ source }, index) => [`plate_${index + 1}`, source === null ? empty : old[`plate_${source + 1}`]]),
    ),
  );
}

/**
 * `project_settings.config` with the session's tower positions: the GUI writes its whole project
 * config, each float as `ss << v` prints it (6 significant digits, `Config.hpp:974-976`).
 */
function rewriteTowers(settings: string, [x, y]: OracleTowers) {
  const serialized = (values: readonly number[]) => values.map((value) => String(Number(value.toPrecision(6))));
  return JSON.stringify(
    {
      ...JSON.parse(settings),
      wipe_tower_x: serialized(x),
      wipe_tower_y: serialized(y),
    },
    null,
    4,
  );
}

/**
 * `Metadata/custom_gcode_per_layer.xml` after plate changes: the GUI rekeys the plate-indexed
 * entries when a plate is deleted (`PartPlateList::remap_custom_gcodes`, `PartPlate.cpp:6763-6790`),
 * so each surviving loaded plate keeps its source plate's block under its new id; an added plate has none.
 */
function rewriteCustomGcodes(xml: string, plates: OraclePlate[]) {
  const blocks = [...xml.matchAll(/<plate>\n[\s\S]*?<\/plate>/g)].map(([block]) => block);
  if (blocks.length === 0) return xml;
  const byId = new Map<number, string>();
  for (const block of blocks) {
    const id = Number(/<plate_info id="(\d+)"\/>/.exec(block)?.[1]);
    if (Number.isFinite(id)) byId.set(id - 1, block);
  }
  const open = xml.indexOf("<plate>");
  const close = xml.lastIndexOf("</plate>") + "</plate>".length;
  const rewritten = plates.flatMap(({ source }, index) => {
    const block = source === null ? undefined : byId.get(source);
    return block ? [block.replace(/<plate_info id="\d+"\/>/, `<plate_info id="${index + 1}"/>`)] : [];
  });
  return `${xml.slice(0, open)}${rewritten.join("\n")}${xml.slice(close)}`;
}

/**
 * The project the GUI exports after plater edits: `fixture` with the plates' build item
 * matrices, plate map, filament sequences, remapped plate custom G-codes and the session's tower
 * positions; `outside` items lie on no plate. Every other entry is unchanged.
 */
export function guiExport(
  fixture: string,
  plates: OraclePlate[],
  towers: OracleTowers,
  outside: OracleItem[] = [],
): Uint8Array<ArrayBuffer> {
  const entries = unzipSync(readFileSync(`${repositoryRoot}${fixture}`));
  const items = [...plates.flatMap((plate) => plate.items), ...outside];
  const rewrite = (name: string, edit: (text: string) => string) => {
    if (entries[name]) entries[name] = strToU8(edit(strFromU8(entries[name])));
  };
  rewrite("3D/3dmodel.model", (model) => rewriteBuild(model, items));
  rewrite("Metadata/model_settings.config", (settings) => rewritePlates(settings, plates));
  rewrite("Metadata/filament_sequence.json", (sequences) => rewriteSequences(sequences, plates));
  rewrite("Metadata/custom_gcode_per_layer.xml", (codes) => rewriteCustomGcodes(codes, plates));
  rewrite("Metadata/project_settings.config", (settings) => rewriteTowers(settings, towers));
  return zipSync(entries) as Uint8Array<ArrayBuffer>;
}

/** `orcaPlate`'s copy of the oracle G-code of `plate` of `project` on `leg`. */
const oracleGcode = (project: string, plate: number, leg: "official" | "seeded") =>
  `${project.replace(/\.3mf$/, "")}-plate_${plate}-${leg}.gcode`;

export function orcaPlateReference(leg: "official" | "seeded") {
  return leg === "official"
    ? oraclePath(
        "ORCA_APPDIR",
        "the official plater oracle",
        "an extraction of the official OrcaSlicer AppImage, see scripts/orca-parity.sh",
      )
    : oraclePath(
        "ORCA_REPLAY_BIN",
        "the seeded plater oracle",
        "the seed-replay OrcaSlicer, see scripts/orca-seeded-parity.sh",
      );
}

export function runOrcaPlate(
  project: string,
  plate: number,
  leg: "official" | "seeded",
  work: string,
  lane: Record<string, string> = {},
  ensureOnBed = false,
) {
  runOrca(
    ["--slice", String(plate), "--outputdir", work, ...(ensureOnBed ? ["--ensure-on-bed"] : []), project],
    leg,
    work,
    lane,
  );
}

/**
 * The config `leg`'s command line holds after loading `project`: `--export-settings` saves m_print_config after the
 * load and its refresh (OrcaSlicer.cpp:6326-6334).
 */
export function orcaReloaded(project: string, leg: "official" | "seeded"): Record<string, unknown> {
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-reload-${leg}-`)}/`;
  runOrca(["--export-settings", `${work}settings.json`, project], leg, work);
  return JSON.parse(readFileSync(`${work}settings.json`, "utf8")) as Record<string, unknown>;
}

/**
 * The config lines the plater holds where the CLI cannot show them, each as [the line `leg`'s slice of `sliced` prints,
 * the plater's line]. A key qualifies when the plater's `capture` (a preset-select full_fff_config) and the CLI's
 * reload of it (`orcaReloaded`) differ: the CLI load rewrites `thumbnails` into the ", "-joined form
 * (PrintConfig.cpp:10046-10073) and writes the system value back only for a project that records a change
 * (OrcaSlicer.cpp:2778-2779, 3188-3192), while the plater refreshes after the rewrite for every project
 * (Preset.cpp:1106-1113, PresetBundle.cpp:5520-5532). A `sliced` project holding more than the capture is reloaded
 * through a copy holding the capture alone, so a value the CLI derives from its edits stays compared. The plater's
 * line prints `state`'s value, the config the plater slices, and both lines print as ConfigOption::serialize does
 * (Config.cpp:76-147).
 */
export function guiConfigLines(
  capture: Record<string, unknown>,
  state: Record<string, unknown>,
  sliced: string,
  leg: "official" | "seeded",
): [string, string][] {
  const entries = unzipSync(readFileSync(sliced));
  const reloaded = orcaReloaded(sliced, leg);
  let captureReloaded = reloaded;
  if (strFromU8(entries[PROJECT_CONFIG]) !== JSON.stringify(capture)) {
    const copy = sliced.replace(/\.3mf$/, "-capture.3mf");
    entries[PROJECT_CONFIG] = strToU8(JSON.stringify(capture));
    writeFileSync(copy, zipSync(entries));
    captureReloaded = orcaReloaded(copy, leg);
  }
  const defs = nativeConfigDef(repositoryRoot);
  return Object.entries(capture)
    .filter(([key, value]) => key in captureReloaded && JSON.stringify(captureReloaded[key]) !== JSON.stringify(value))
    .map(([key]) => [configLine(defs, key, reloaded[key]), configLine(defs, key, state[key])]);
}

/** The config line of `key` holding `value`, printed as ConfigOption::serialize does (Config.cpp:76-147). */
export function configLine(defs: ReturnType<typeof nativeConfigDef>, key: string, value: unknown) {
  return `; ${key} = ${
    typeof value === "string"
      ? value
          .replace(/[\\"]/g, (match) => `\\${match}`)
          .replace(/\r/g, "\\r")
          .replace(/\n/g, "\\n")
      : defs.get(key)!.type === "strings"
        ? cstyle(value as string[])
        : (value as string[]).join(defs.get(key)!.type === "points_groups" ? "#" : ",")
  }`;
}

/**
 * `gcode`, `leg`'s slice of `exported`, the plater export of `selection`, with the plater's `guiConfigLines`: the export
 * holds the config the plater slices. A replaced line must be the CLI's own.
 */
export function withGuiConfig(gcode: string, selection: NativeSelection, exported: string, leg: "official" | "seeded") {
  const plater = JSON.parse(strFromU8(unzipSync(readFileSync(exported))[PROJECT_CONFIG])) as Record<string, unknown>;
  const pairs = guiConfigLines(JSON.parse(selection.full_fff_config), plater, exported, leg);
  const lines = gcode.split("\n");
  const start = lines.indexOf("; CONFIG_BLOCK_START");
  const end = lines.indexOf("; CONFIG_BLOCK_END");
  for (const [cli, gui] of pairs) {
    const key = cli.slice(0, cli.indexOf(" = ") + 3);
    const at = lines.findIndex((line, index) => index > start && index < end && line.startsWith(key));
    if (at < 0) continue;
    expect(lines[at], "the CLI prints its reloaded value").toBe(cli);
    lines[at] = gui;
  }
  return lines.join("\n");
}

/**
 * The `guiConfigLines` of `saved`, a project the browser saved, as a JSON file for the parity runner
 * (ARES_GUI_CONFIG_LINES): the plater's capture is the preset-select probe opening `saved` with the `vendor` models
 * installed, and it is the config the plater slices.
 */
export function savedGuiConfigLines(saved: string, vendor = "BBL") {
  const probe = presetSelectProbe();
  if (!probe)
    throw new Error("ARES_ORCA_PRESET_SELECT_BIN is unset: the saved project's comparison needs the plater's load");
  const base = saved.replace(/\.3mf$/, "");
  const capture = JSON.parse(nativeSelection(probe, `${base}-gui/`, saved, [vendor]).full_fff_config);
  const path = `${base}-gui-lines.json`;
  writeFileSync(path, JSON.stringify(guiConfigLines(capture, capture, saved, "official")));
  return path;
}

function runOrca(args: string[], leg: "official" | "seeded", work: string, lane: Record<string, string> = {}) {
  // The replay stays on this run's first allowed CPU.
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
  const script = leg === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  execFileSync(`${repositoryRoot}scripts/${script}`, args, {
    cwd: work,
    stdio: ["ignore", "pipe", "pipe"],
    env: {
      ...process.env,
      ...lane,
      ORCA_REPLAY_SEED: "0",
      ORCA_REPLAY_CPU: cpu,
    },
  });
}

/**
 * Orca slicing plate `plate` of `project`: official, or the seeded replay with seed 0 as the browser slices. With
 * `opened`, the 3MF the app opened, slice with its GUI project options and project the selected preset lines:
 * the plater's export of these first-run projects names project-local presets, which the Native CLI rejects with
 * -17 (OrcaSlicer.cpp:2575-2620). With `installed` "custom", OrcaSlicer has only the vendors a first-run GUI has
 * (customOnlyLane).
 */
export function orcaPlate(
  project: string,
  plate: number,
  leg: "official" | "seeded",
  opened?: string,
  installed: "all" | "custom" = "all",
  ensureOnBed = false,
): string | null {
  const official = orcaPlateReference("official");
  const replay = orcaPlateReference("seeded");
  if (!(leg === "official" ? official : replay)) return null;
  const selection =
    opened === undefined
      ? undefined
      : openedSelection(opened, `${project.replace(/\.3mf$/, "")}-plate_${plate}-${leg}-selection/`);
  if (selection === null)
    throw new Error(
      `ARES_ORCA_PRESET_SELECT_BIN is unset while the ${leg} plater oracle is set: the comparison needs the plater's selected presets`,
    );
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-plater-${leg}-`)}/`;
  const input = selection ? withGuiProjectOptions(project, selection, work) : project;
  runOrcaPlate(
    input,
    plate,
    leg,
    work,
    installed === "custom" ? customOnlyLane(leg, (leg === "official" ? official : replay)!) : {},
    ensureOnBed,
  );
  const gcode = readFileSync(`${work}plate_${plate}.gcode`, "utf8");
  writeFileSync(oracleGcode(project, plate, leg), gcode);
  const native = normalize(gcode, "OrcaSlicer").replace(
    /^; extruder_ams_count = .*$/m,
    `; extruder_ams_count = ${WINDOW_AMS_COUNTS}`,
  );
  return selection ? withoutCliGroups(withSelectedPresets(native, selection), selection) : native;
}

/**
 * Orca slicing plate `plate` of the browser's save `saved` as the window slices it once reopened. The save names its
 * printer `<name>(<file>.3mf)`, which its print_compatible_printers lacks, and the Native CLI rejects that with -17
 * (OrcaSlicer.cpp:2575-2620): it slices a copy without the list, whose config line then comes from the save.
 */
export function orcaSavedPlate(saved: string, plate: number, leg: "official" | "seeded"): string | null {
  const entries = unzipSync(readFileSync(saved));
  const text = strFromU8(entries[PROJECT_CONFIG]);
  const config = JSON.parse(text) as Record<string, unknown>;
  const copy = saved.replace(/\.3mf$/, "-command-line.3mf");
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify({ ...config, print_compatible_printers: [] }));
  writeFileSync(copy, zipSync(entries));
  const native = orcaPlate(copy, plate, leg);
  if (native === null) return null;
  const lines = withoutCliGroups(native, { full_fff_config: text }).split("\n");
  setConfigLine(lines, "print_compatible_printers", cstyle(config.print_compatible_printers as string[]));
  return lines.join("\n");
}

/**
 * The oracle that ran `orcaPlate(project, plate, leg)`, whose result is `native`: its install and the version
 * its own G-code header names (`; generated by <version> on`), or "skipped".
 */
export function oracleRun(project: string, plate: number, leg: "official" | "seeded", native: string | null) {
  if (native === null) return "skipped";
  const header = /^; generated by (.+) on /m.exec(readFileSync(oracleGcode(project, plate, leg), "utf8"))!;
  return {
    path: process.env[leg === "official" ? "ORCA_APPDIR" : "ORCA_REPLAY_BIN"]!,
    version: header[1],
  };
}
