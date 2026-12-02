# Mass-aware Y acceleration and printed-mass limit

## OrcaSlicer boundary

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:5474-5505`, `PrintConfig.hpp:1685-1689`, and
`Preset.cpp:1597` define and carry three non-negative machine floats:
`machine_max_force_Y` (N), `machine_bed_mass_Y` (g), and
`machine_max_printed_mass` (g). All default to zero.

- **Layer-change template.** `GCode::process_layer_change_gcode`
  (`GCode.cpp:6106-6143`) runs for a nonempty `layer_change_gcode` after the
  layer change and before this layer's extrusion (`:6231-6234,6731-6746`,
  including the belt-brim-only caller). It uses the writer's per-filament
  `Extruder::extruded_volume()` (`Extruder.cpp:158-184`), adds the wipe
  tower's used-filament length times `2.4052f` when the caller reports an
  active tower, and sums positive `(volume_mm³ × density_g/cm³ × 0.001)`
  terms. The resulting `curr_accumulated_mass` is in grams. Subtract the
  total saved at the previous invocation and return zero for a delta
  `<= EPSILON`; expose the same delta as `previous_layer_mass` and
  `curr_layer_mass`. The saved total starts at zero each export (`:3442-3447`).
  These values are local to the after-layer hook (`PrintConfig.cpp:13594-13595,13683-13686`).
- **Y limit.** `GCode::mass_load_limited_machine_acceleration`
  (`GCode.cpp:6296-6324`) starts at `1e10` and takes the minimum over the
  configured `machine_max_acceleration_y` vector. Only when both force and
  bed mass and the accumulated print mass are `> EPSILON` (`1e-4`,
  `libslic3r.h:57`) does it also cap `curr_y_acceleration_limit` at
  `force_N × 1e6 / (bed_mass_g + accumulated_mass_g)` in mm/s². With zero
  force or bed mass, or before there is measurable print mass, the
  configured minimum remains available; the mass placeholders still work.
  With both knobs active but no measurable print mass, Orca logs at info
  level, not as a slicer warning. There is no printer-structure check.
- **Command and estimate.** The stock template, not `GCodeWriter`, emits
  `M201 N1 Y[curr_y_acceleration_limit]`. The template value does not
  change the writer's configured limits, startup envelope, or `M204`
  commands (`GCodeWriter.cpp:138-163`, `GCode.cpp:5462-5469`). The existing
  `GCodeProcessor::process_M201` (`GCode/GCodeProcessor.cpp:6754-6777`)
  takes its `Y` word as a live Y limit in time estimation. With no
  template consumer there is no mass-driven command. No `PrintObject`
  or writer path directly consumes these three settings.
- **Post-export check.** After processor finalization and
  `DoExport::update_print_estimated_stats` (`GCode.cpp:2564-2601,3039,3059-3079`),
  if `machine_max_printed_mass > EPSILON`, subtract the processor's flushed
  volume times the matching writer filament's density times `0.001` from
  `PrintStatistics::total_weight`, skipping unmatched IDs. Only a strict
  excess sets bit `1 << 11` in `gcode_check_result.error_code`.
  This uses final processor totals, not the layer-template counter, and
  does not depend on force, bed mass, or the template. It does not emit a
  G-code warning or abort `libslic3r` export: the file is
  renamed into place (`:3084-3102`). GUI print/export readiness requires
  zero bits (`src/slic3r/GUI/PartPlate.hpp:668-683`). The native CLI checks
  after export and retains the file but rejects with its generic
  `CLI_GCODE_PATH_IN_UNPRINTABLE_AREA` result (`src/OrcaSlicer.cpp:242,7193-7205`;
  `src/libslic3r/Utils.hpp:94`, `-102`, Unix status `154`). There is no
  separate mass-specific diagnostic.

## Stock preset

The only nonzero definitions in `resources/profiles` are in
`BBL/machine/Bambu Lab A2L 0.4 nozzle.json:47-77`: 29 N, 2700 g bed,
2000 g printed limit, and a Y acceleration vector of `[8000, 8000]`.
Its included `Bambu Lab A2L 0.4 nozzle template layer_change_gcode.json:5`
contains the `M201 N1 Y…` command. `BBL/machine/fdm_machine_common.json:67-69`
sets all three mass/force values to zero. With stock A2L values the force
cap only falls below 8000 mm/s² above 925 g of accumulated mass; a small
stock specimen cannot by itself demonstrate derating.

## Rust destination and scope

Materialize the existing registered fields in `ares-core`'s typed printer
machine settings. In `project_slice/gcode_emit`, the writer statistics in
`motion/extruder_registry.rs` and the after hook in
`layer_gcode.rs::append_layer_change` are the destination for the layer
calculation; use the existing wipe tower integration at that hook. The
stock template remains the command producer and the existing processor
`M201` path remains its consumer. Do not feed the layer limit back into
role/travel acceleration selection, change the before-layer context, or
reinterpret the live limit as a change to project settings.

Port the independent final mass check alongside processor statistics in
`processor.rs::process_to_sink` and `processor/estimated_stats.rs`. Combine
its bit with the existing geometry-check bits and use `retained_output.rs`
and the existing CLI retained-output adapter. The current `u8` check code
cannot hold bit 11; preserve all check bits at the typed result boundary.
These writer, template, and export paths are the existing adapters for the
cited `libslic3r` behavior. New printer heuristics, stock script edits,
GUI/print-queue handling, and changes to how unrelated writer or processor
statistics are collected are out of scope.

## `orca_parity` plan

Use synthetic multi-layer blocks, preset-derived settings, and the existing
whole-stream comparator with a live Orca reference in both official and
seeded modes. Compare the entire G-code stream, including time estimates;
command observations supplement it rather than replace it.

1. **Stock A2L.** Run a small, printable single-filament block using the
   stock A2L printer preset and its real layer template. Require successful
   output and the template's `M201 N1 Y8000` at layer changes. Use the same
   specimen and consumer with only force reduced (e.g. to 20 N) to exercise
   the load-dependent branch without building a near-kilogram specimen.
   Require a configured limit before extrusion, then smaller limits as
   the mass accumulates. Append template observations of cumulative mass
   and both previous-layer names in this derivative: cumulative mass must
   grow as layers print and the two previous-layer names must agree.
2. **Zero defaults.** Zero all three knobs in the same preset derivative,
   retaining the observable template. Require the configured minimum on
   every layer despite increasing mass and successful export. The zeros
   turn off compensation and rejection, not placeholder expansion.
3. **Rejection boundary.** Change only `machine_max_printed_mass` to a
   positive value below the small specimen's on-bed mass, using the stock
   acceptance case above the specimen's mass as the control. Require bit
   11 at the Ares public slice boundary and compare the native CLI exit,
   diagnostic channels, result JSON and complete retained G-code via the
   existing retained-output comparison. Also use a synthetic filament
   change with measurable flushed material and a threshold between on-bed
   and gross mass: it must succeed, proving flushed mass is not on the bed.

Generate Native streams at runtime. Establish the reference behavior
before editing runtime code; keep the existing comparator and its
normalization unchanged.
