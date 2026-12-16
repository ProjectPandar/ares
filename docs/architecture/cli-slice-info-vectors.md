# Plate vectors in sliced 3MF exports

OrcaSlicer v2.5.0 (`40ecc66f7`) writes each valid sliced plate in
`src/libslic3r/Format/bbs_3mf.cpp:8715–8740`. Its metadata vectors can
have different lengths. A saved two-head project can have one nozzle
volume type, two diameters and three filament slots.

## Serialization

`bbs_3mf.cpp:576–583` writes integers in vector order with one space
between entries. The following fields keep their positions in the plate.

- At lines 8750–8760, `extruder_type` and `nozzle_volume_type` contain
  every numeric enum value in the export config. `PrintConfig.hpp:613–630`
  reserves nozzle volume value 4.
- After the printer model, `nozzle_diameters` uses the complete
  `nozzle_diameter` option (`bbs_3mf.cpp:8762–8765,8779–8780`).
  `Config.hpp:909–918,974–983` joins default-stream doubles with commas.
- `filament_maps` takes the plate map when nonempty and the project
  config map otherwise (`bbs_3mf.cpp:8802–8807`). `OrcaSlicer.cpp:6809,
  7117–7132` sets the plate map. `slic3r/GUI/PartPlate.cpp:5807–5820,8432`
  reads it back after automatic grouping.
- `limit_filament_maps` follows only when the processor has entries
  (`slic3r/GUI/PartPlate.cpp:8476`, `bbs_3mf.cpp:8809–8813`).
  `GCode.cpp:3023–3030` calls `GCodeProcessor::check_multi_extruder_gcode_valid`
  after the export pass with the runtime `filament_map`, plate printable
  area and height, per-extruder printable-area differences and nullable
  heights, and the physically unprintable filaments of used slots.
  `GCode/GCodeProcessor.cpp:2938–2944` clears the result vector and
  resizes it to `filament_map.size()` zeroes. The check records
  non-custom `Extrude` moves by `(object_label_id, filament_id)`
  (`:2985–3004`; `store_move_vertex:7514–7516` uses `get_filament_id()`),
  then for each nonempty path group (`:3038–3047`) computes the full
  geometric restriction mask:
  - Area bits use each extruder's unprintable difference
    `diff(printable_area, extruder_printable_area[i])`
    (`Print.cpp:5001–5012`). The group's path bbox is inflated by
    `SCALED_EPSILON`, translated by `-plate_offset`, and bit `i` is set
    when the extruder's unprintable polygon list is nonempty, its bbox
    overlaps, and the exact polygon intersection with `bbox.polygon()` is
    nonempty (`GCodeProcessor.cpp:3023–3032`). The full mask is ORed into
    `limit_filament_maps[filament_id]` for the group (`:3110`), including
    heads other than the assigned extruder.
  - Height bits use the assigned `extruder_id = filament_map[filament_id] - 1`
    (`:3038–3042` skips map entries below 1). On non-belt printers, when
    `extruder_id` is within `extruder_printable_height` and
    `max_print_z > height[extruder_id]`, bit `extruder_id` is ORed into
    that filament's limit (`:3099–3108`). `PrintConfig.hpp:2062` declares
    the height option `ConfigOptionFloatsNullable` (`Config.hpp:1016`).
  The same pass keeps the existing error bits: bit 0 assigned area, bit 1
  assigned height, bit 2 plate area, bit 3 plate height.

  After geometry, static physical filament restrictions are ORed into the
  same vector (`:3115–3121`): on multiple heads, `Print.cpp:4913–4947`
  takes the first clear bit in each used filament's `filament_printable`
  mask among the first 32 installed heads. Unused slots retain zero. A
  project map with one entry can have two limits.

## Rust boundary and evidence

In `ares-core`, the export's single `PrintableAreaTracker` pass over the
emitted G-code keeps the path groups already used for the export check.
Its completion check returns both the error code and the per-filament
geometric masks, sized to the runtime filament map, using the exact
unprintable-polygon/path-bbox intersection above. Carry those masks out
of the processor result into the archive only after the G-code has been
processed; do not finalize `limit_filament_maps` in the pre-emission
archive facts. After processing, OR the processor masks with the static
`filament_printable` bits into a vector of the runtime map length and
store it in `SliceInfoVectors` for `project/export/xml/slice_info.rs`.
Keep `project/export/sliced/member.rs`'s final plate map sharing, model
settings, plate JSON and filament sequence intact.

Run `export_3mf_sliced` in both parity lanes. Each new case asks Native
to save a tracked project, then slices the same save with both engines.
Compare stable reports and the five XML lines in wire order. Cover
unequal widths, nonzero enum values, automatic reassignment, restricted
and unused slots, config fallback, geometric left/right/second-head
masks, and already-matching nonzero static controls.
