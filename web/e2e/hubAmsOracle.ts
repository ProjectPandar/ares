import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import type { AmsSyncState } from "@ares-slicer/wasm";

const orca = process.env.ORCA_SLICER_DIR ?? fileURLToPath(new URL("../../OrcaSlicer/", import.meta.url));

export function save(path: string, value: unknown) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, JSON.stringify(value, null, 2));
}

export function observeAms(binary: string, cwd: string, ams_sync: Record<string, unknown>) {
  const data_directory = join(cwd, "data");
  const request = join(cwd, "request.json");
  const output = join(cwd, "native.json");
  save(request, { data_directory, output, ams_sync });
  const env = { LC_ALL: "C", ARES_PRESET_SELECT_REQUEST: request };
  save(join(cwd, "command.json"), { binary, resolvedBinary: realpathSync(binary), cwd, env });
  execFileSync(binary, { cwd, env: { ...process.env, ...env }, stdio: "pipe" });
  const observed = JSON.parse(readFileSync(output, "utf8"));
  expect(observed.upstream).toBe("40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19");
  return observed.ams_sync;
}

export const p1s = {
  printer: "Bambu Lab P1S 0.4 nozzle",
  process: "0.20mm Standard @BBL X1C",
  filaments: ["Bambu PLA Basic @BBL P1S 0.4 nozzle"],
  installed: ["Bambu PLA Basic @BBL P1S 0.4 nozzle", "Bambu PETG HF @BBL P1S 0.4 nozzle"],
};

export const amsMaterials = {
  ams_units: [
    {
      unit_id: "0",
      toolhead: "R",
      trays: [
        { tray_id: "0", type: "PETG", color: "ABFECD", multi_color: [], filament_id: "OFovEIbw", exists: true },
        { tray_id: "1", type: "PLA", color: "30BD60", multi_color: [], filament_id: "OFoiVqVM", exists: true },
      ],
    },
  ],
  external_spools: [],
};

export function observeP1s(binary: string, cwd: string): AmsSyncState {
  const system = join(cwd, "data", "system");
  mkdirSync(system, { recursive: true });
  mkdirSync(join(cwd, "defaults"));
  symlinkSync(join(cwd, "data"), join(cwd, "defaults", "data"));
  for (const name of ["BBL.json", "BBL"]) symlinkSync(join(orca, "resources/profiles", name), join(system, name));
  const state = {
    filaments: p1s.filaments,
    filament_colour: ["#26A69A"],
    filament_multi_colour: ["#26A69A"],
    filament_colour_type: ["1"],
    filament_map: [1],
    filament_nozzle_map: [0],
    filament_volume_map: [0],
    flush_multiplier: [],
    flush_volumes_matrix: [],
    flush_volumes_vector: [],
    support_filament: 0,
    support_interface_filament: 0,
  };
  const request = {
    printer: p1s.printer,
    process: p1s.process,
    installed_filaments: p1s.installed,
    state,
    mode: { kind: "overwrite" },
    trays: {},
    colour_witness: ["ABFECD", "30BD60"],
  };
  const { colour_witness, loaded_state } = observeAms(binary, join(cwd, "defaults"), request);
  // Plater.cpp:6110–6165: two adjacent slots in the main-extruder AMS.
  const trays = Object.fromEntries(
    amsMaterials.ams_units[0].trays.map((tray, slot) => [
      65536 + slot,
      {
        filament_id: tray.filament_id,
        tag_uid: `slot-${slot}`,
        ams_id: "0",
        slot_id: tray.tray_id,
        filament_type: tray.type,
        tray_name: `A${slot + 1}`,
        filament_colour: colour_witness[slot],
        filament_colour_type: "0",
        filament_multi_colour: [],
        filament_exist: true,
        filament_slot_placeholder: false,
        filament_is_support: false,
      },
    ]),
  );
  const result = observeAms(binary, cwd, { ...request, state: { ...loaded_state, filaments: p1s.filaments }, trays });
  expect(result.sync_count).toBe(2);
  expect(result.notices).toEqual([]);
  return result.state;
}
