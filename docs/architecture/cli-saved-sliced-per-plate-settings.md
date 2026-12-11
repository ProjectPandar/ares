# Saved sliced export with per-plate bed type and print sequence

## Boundary

OrcaSlicer v2.5.0 carries per-plate `bed_type` and `print_sequence`
on a saved project: the plate settings dialog offers both per plate
(`PlateSettingsDialog.cpp:412-455`, applied through
`PartPlate::set_bed_type` at `PartPlate.cpp:285` and
`set_print_seq` at `PartPlate.cpp:325`), the 3MF loader stores them
on the plate config (`bbs_3mf.cpp:4641-4652`), and the sliced-package
writer emits them in every plate block of `model_settings.config`
(`bbs_3mf.cpp:8446-8454`), including plates a selection does not
slice. The same effective values drive `Metadata/plate_N.json`
(`OrcaSlicer.cpp:7982-8005`: plate value, else the global machine
value) and the slice-info timelapse state (below).

Included route:

```text
--debug 0 --slice 0|--slice N --arrange 0 --export-3mf export.3mf saved.3mf
```

on a saved multi-plate project, plus the single-plate saved sliced
route sharing the same writers. Ares currently drops the fields at
three writers: the sliced `model_settings` branch writes no
`bed_type` and never a `print_sequence`
(`crates/ares-core/src/project/export/xml/plates.rs:62-83,138-155`),
`plate_json` hardcodes `cool_plate` / `is_seq_print=false`
(`crates/ares-core/src/project/export/xml/plate.rs:60-65`), and
`slice_info` hardcodes `timelapse_type` to `0`
(`crates/ares-core/src/project/export/xml/slice_info.rs:68`). The
sliced route also discards the source: the selection route passes
empty saved plates and no bed type into `write_package`
(`crates/ares-core/src/project/export/sliced/selection.rs:172-194`;
single-plate route likewise at `sliced.rs:102-136`).

## Effective per-plate values (one source)

One computed record per loaded plate feeds all three writers; there
is no second lookup. The record is built from the loaded plate
records in `Metadata/model_settings.config`, keyed by `plater_id` —
the same lookup the unsliced saved route uses
(`saved_presets.rs:232-267`, `plate_bed_type` at `:354-365`):

- `bed_type` / `print_sequence` wire values, present only when the
  plate record carries the key (an unparseable bed type resolves to
  Cool Plate and an unparseable sequence to by layer, mirroring the
  loader defaults at `bbs_3mf.cpp:4643,4650`). These feed the
  `model_settings` plate blocks, emitted only when present, in
  upstream order after `locked` (`bbs_3mf.cpp:8446-8454`).
- Effective bed type for `plate_N.json`: the plate value resolved
  against the project `curr_bed_type` when the plate carries none
  (`OrcaSlicer.cpp:7994-8005`), mapped through
  `bed_type_to_gcode_string` (`PrintConfig.hpp:705-730`).
- Effective sequential printing for `plate_N.json`: the plate
  sequence is by-object, or the plate carries none and the global
  sequence is by-object (`OrcaSlicer.cpp:7982-7992`). When
  sequential, `first_extruder` is `-1` (the tool-ordering sentinel,
  `ToolOrdering.cpp:1247`); otherwise it keeps the logged filament.

The record is computed once per sliced export at the saved-route
entry points and travels with the sliced package data; the
direct-STL route has no loaded plate records and keeps its current
values.

## Slice-info timelapse state

Upstream computes `timelapse_warning_code` from the effective print
config (`GCode.cpp:2987-2997`): bit 0 for spiral vase on an i3
printer, bit 1 for by-object printing, bit 2 for smooth timelapse
without a prime tower. `GCodeProcessor.cpp:8325-8338` turns bits 0/1
into `not_generate_timelapse` warnings (`10014001`/`10014002`) and
bit 2 into the smooth-without-tower warning (`10018004`);
`bbs_3mf.cpp:8742-8746,8781` then writes `timelapse_type="-1"` when
a `not_generate_timelapse` warning is present, and the warnings
loop at `bbs_3mf.cpp:8941-8943` emits every warning before the
nozzle element.

Ares captures none of this today: `GCodeProcessorResult` carries
only `bed_temperature_too_high`, set in `complete_result` from the
same `ProcessorConfig` settings the slice ran with
(`project_slice/gcode_emit/processor.rs:333`). The code is a pure
config predicate over those settings, so the port adds the field
there — no new engine analysis — and the slice-info writer emits,
in upstream order after the bed-temperature warning, the bit
warnings and the `-1` state. All three bits port as one predicate;
the witness below exercises bit 1 (by-object) only, and bits 0 and 2
are ported from the same upstream lines without a witness here.

## Measured witness

Tracked two-plate fixture (`tests/parity/custom-gcode-overview/two-plates.3mf`):
control input is the fixture resaved unsliced through Native;
witness input additionally seeds plate 1 `Textured PEI Plate` /
`by object` and plate 2 `Engineering Plate` / `by layer` into the
plate records and is resaved unsliced through Native, so the
measured input is Native-written. (The seeded lines are the exact
serialization of the plate settings dialog above; the resave keeps
the distinct values.)

- Native, `--slice 0/1/2`: exit 0; every plate block retains its
  values (also the unselected plate under a single selection);
  `plate_1.json` is `textured_plate` / sequential / `-1`,
  `plate_2.json` is `eng_plate`; slice-info for a by-object plate
  carries `timelapse_type="-1"` and warning `10014002`.
- Ares at base: exit 0 with the same member order and
  banner-normalized G-code, but all four `model_settings` lines
  dropped, plate JSON collapsed to `cool_plate` / not sequential /
  `0`, and slice-info back to `timelapse_type="0"`. The control is
  archive-equal, isolating the per-plate fields as the single cause.

## Ares changes

1. `crates/ares-core/src/project/export/package.rs`: the effective
   per-plate record and its construction from a loaded project
   (plate records by `plater_id`, global fallbacks from project
   settings).
2. `crates/ares-core/src/project/export/sliced/selection.rs` and
   `sliced.rs`: compute the records once from the loaded project
   and pass them into the sliced package; `sliced/member.rs`
   forwards the sliced plate's record to the plate-JSON writer.
3. `crates/ares-core/src/project/export/xml/plates.rs`: the sliced
   branch emits each plate's own `bed_type` / `print_sequence`
   (all plates, selected or not) in upstream order.
4. `crates/ares-core/src/project/export/xml/plate.rs`: plate JSON
   takes bed type, sequential state and first extruder from the
   record instead of constants.
5. `crates/ares-core/src/gcode_processor.rs` and
   `project_slice/gcode_emit/processor.rs`: carry
   `timelapse_warning_code`, set from the effective settings per
   `GCode.cpp:2987-2997`.
6. `crates/ares-core/src/project/export/xml/slice_info.rs`: emit
   the timelapse warnings after the bed-temperature warning and
   `timelapse_type="-1"` when a not-generate warning is present.

Deferred: `first_layer_print_sequence` /
`other_layers_print_sequence(_nums)`, per-plate `spiral_mode` and
imex fields in `model_settings`, a distinct `filament_map_mode`,
`plater_name`/`locked` on the sliced route, `--arrange 1` with
per-plate settings, multi-object sequential ordering (engine-side;
not exercised by the single-object plates here), and the
traditional-timelapse support warnings upstream emits alongside.
