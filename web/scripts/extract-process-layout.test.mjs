import assert from "node:assert/strict";
import { test } from "node:test";
import { FILAMENT_PAGES, PRINTER_PAGES } from "../app/src/sidebar/presetLayout.ts";

const basic = PRINTER_PAGES.find((page) => page.title === "Basic information");
const keys = (title) => basic.groups.find((group) => group.title === title).rows.map((row) => row.key);

test("printer rows stay with the Advanced receiver after scoped groups", () => {
  const advanced = keys("Advanced");
  assert.deepEqual(advanced.slice(advanced.indexOf("disable_m73")), [
    "disable_m73",
    "thumbnails",
    "use_relative_e_distances",
    "use_firmware_retraction",
    "time_cost",
    "build_plate_tilt_x",
    "build_plate_tilt_y",
  ]);
});

test("belt and machine frame groups retain their own rows and creation order", () => {
  const titles = basic.groups.map((group) => group.title);
  const start = titles.indexOf("Advanced");
  assert.deepEqual(titles.slice(start, start + 4), [
    "Advanced",
    "Belt printer",
    "Machine frame transforms",
    "Plugin Configuration",
  ]);
  assert.deepEqual(keys("Belt printer"), [
    "belt_printer",
    "belt_printer_infinite_y",
    "belt_slice_rotation_angle",
    "belt_slice_rotation",
    "belt_support_floor_offset",
  ]);
  assert.deepEqual(keys("Machine frame transforms"), [
    "gcode_remap_x",
    "gcode_remap_y",
    "gcode_remap_z",
    "belt_frame_tilt_decouple",
    "belt_frame_tilt_angle",
  ]);
  assert.deepEqual(keys("Plugin Configuration"), ["printer_plugin_config_overrides"]);
});

test("v2.5.5 layouts keep every audit row, including local and custom rows", () => {
  const keys = new Set();
  for (const page of [...FILAMENT_PAGES, ...PRINTER_PAGES])
    for (const group of page.groups)
      for (const row of group.rows) {
        if (row.kind === "separator") continue;
        if (row.kind === "line") for (const option of row.options) keys.add(option.key);
        else keys.add(row.key);
      }
  assert.equal(keys.size, 275);
  for (const key of [
    "required_nozzle_HRC",
    "extruders_count",
    "imex_pre_slice_warnings",
    "Modes",
    "retraction_length",
    "retract_restart_extra",
    "retraction_speed",
    "deretraction_speed",
    "retraction_minimum_travel",
    "retract_when_changing_layer",
    "wipe",
    "wipe_distance",
    "retract_before_wipe",
    "retract_after_wipe",
    "retract_lift_enforce",
    "z_hop_types",
    "z_hop",
    "travel_slope",
    "retract_lift_above",
    "retract_lift_below",
  ])
    assert.ok(keys.has(key), key);
});
