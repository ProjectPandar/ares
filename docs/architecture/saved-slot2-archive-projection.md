# Single-filament projection in saved sliced 3MF

A saved Bambu project with one ordinary translated object, two logical
filament slots, and one physical nozzle can select logical slot 2 and still
run on that nozzle alone. The sliced archive must describe the actual
selection and material usage. The object selector, logical slice indices,
and the processor's saved filament record identity are distinct.

## Observed behavior

Using one synthetic solid prism, two copies of one filament preset, one
nozzle, and no brim or prime tower, both engines admit the full saved
selected-plate CLI `--slice 1 --export-3mf` route and preserve the
translation and the object selector `2`. Comparing all 13 members in
both reference modes finds these five fields:

| Member | Field | Native | Ares |
| --- | --- | --- | --- |
| `Metadata/plate_1.json` | `first_extruder` | `1` | `0` |
| `Metadata/slice_info.config` | layer `filament_list` | `1` | `0` |
| `Metadata/slice_info.config` | filament `used_m` | `0.20` | `0.00` |
| `Metadata/slice_info.config` | filament `used_g` | `0.61` | `0.00` |
| `Metadata/filament_sequence.json` | `plate_1.sequence` | `[2]` | `[1]` |

The stored `<filament id="1">` and empty plate `weight` already match.
The object selector, source provenance, per-slot `limit_filament_maps` and
`optimal_assignment`, all other archive members, and the G-code with its
verified checksum also match under the existing comparator. An affine
slot-2 instance is refused before an archive can be written; admission
is unchanged by this projection.

## Native field sources

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- **`first_extruder`**, zero-based logical filament index:
  `src/OrcaSlicer.cpp:7992` takes `Print::get_tool_ordering().first_extruder()`;
  `src/libslic3r/GCode/ThumbnailData.cpp:34` writes it to the plate JSON.
- **Layer `filament_list`**, zero-based logical filament indices:
  `src/libslic3r/GCode.cpp:4725,4807` records the ordered layer tools.
  `GCode::export_layer_filaments`, `4996–5009`, sorts each layer's recorded
  IDs and groups its contiguous ranges by the resulting set.
  `src/slic3r/GUI/PartPlate.cpp:8477` copies the result to `PlateData`;
  `src/libslic3r/Format/bbs_3mf.cpp:8967–8985` writes the list and ranges.
- **`used_m` and `used_g`**: `src/slic3r/GUI/PartPlate.cpp:8494–8495`
  invokes `PlateData::parse_filament_info` with the processor result.
  `src/libslic3r/Format/bbs_3mf.cpp:729–750` pairs the volume from
  `total_volumes_per_extruder` with that processor record's diameter and
  density. Meters are `0.001 × volume / (π × (diameter/2)²)` with the
  zero-area guard; grams are `volume × density × 0.001`. The processor
  stores diameter/density as floats (`GCode/GCodeProcessor.cpp:3204–3209`).
  `bbs_3mf.cpp:8721,8917–8927` writes the values with two decimal places.
  Plate `weight` is a different source, the `PrintStatistics::total_weight`
  path in `PartPlate.cpp:8483–8492`; it is not the per-record usage sum.
- **`plate_1.sequence`**, one-based logical filament indices:
  `src/libslic3r/GCode.cpp:5012–5028` traverses the same ordered layer tools
  and records the first or changed logical filament/nozzle pair.
  `src/slic3r/GUI/PartPlate.cpp:8478–8480` copies the result;
  `src/libslic3r/Format/bbs_3mf.cpp:8669–8683` adds one to the filament
  indices during serialization, independently of nozzle and assignment
  vectors.

## Ares port

Use live tool order and the processor result at the existing archive facts
capture/finalization seam (`crates/ares-core/src/project_slice/gcode_emit/archive.rs`).
The finalized plate facts are the one input to the affected projections.
Use the same ordered tools that feed G-code emission to describe the first
logical filament, the constant one-filament layer run in this scope, and
its singleton change sequence. Pair the existing saved filament record
with the corresponding processor volume, diameter, and density for the
per-record usage, not with the logical object selector or the writer's
plate-wide totals. The processor statistics already distinguish volumes
per record from the writer-filtered totals (`gcode_processor.rs` and
`project_slice/gcode_emit/processor/estimated_stats.rs`); preserve that
boundary and verify the volume-to-record association against the witness.

Pass these facts to the existing `project/export/xml/plate.rs` and
`project/export/xml.rs` writers alongside the resolved plate map. Keep
`first_extruder` and `filament_list` zero-based, convert the sequence to
one-based at serialization, and leave the record `id`, plate `weight`,
layer ranges, nozzle sequence, and assignment/restriction vectors alone.
No raw `extruder` reread, second selector resolver, second archive writer,
archive reopen, or public API is needed.

For the full saved Bambu selected-plate CLI slice with a single nozzle,
no wipe tower, and every printed layer using the same logical filament
`f`, the projected values are `f`, `f`, and `[f+1]` for `first_extruder`,
layer `filament_list`, and `sequence`, respectively. This applies to any
`f`, regardless of slot count, object/instance/volume count, or admitted
transform. Compute usage for the existing processor record zero. If
another processor record has nonzero volume, the one-record writer keeps
its existing output instead of folding usage into record zero.

Deferred plates keep their previous output: multiple logical filaments
across or within layers (multi-filament sets, layer ranges, and change
sequences in `GCode.cpp:4996–5028`), wipe towers, multiple nozzles,
dynamic mapping, and other export routes. Preparation, G-code, and the
admission rules—including for affine nondefault selectors—are unchanged.

## Verification

Use translation-only single-nozzle fixtures: one object with either
slot 1 or slot 2, one object with slot 3, and two objects both with slot 2.
Verify that both engines write the archive, check the five projected
fields and the unchanged record identity and plate weight, and compare
the whole archives with the unchanged strict comparator. The initial port
passed the two one-object controls for slots 1 and 2; failing-first for
the generalization must show the slot-3 and two-object cases diverging
on the projection only. Require all four passes in both reference modes
and exact-ID paired saved load, export, transform, and sliced archive
coverage against the merged parent scope. Report and stop if another
focused archive difference appears.
