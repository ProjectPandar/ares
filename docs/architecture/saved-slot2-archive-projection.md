# Single-nozzle slot-2 projection in saved sliced 3MF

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
slot-2 instance is refused before an archive can be written. This change
covers only projection for the already-admitted translated shape.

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

Scope is the full saved Bambu selected-plate CLI sliced route with an
otherwise-admitted ordinary translated object, static single-nozzle
mapping, and one logical filament actually used. Preserve slot-1 export,
existing admission, preparation, and G-code. Defer affine nondefault
selector admission, multiple used filaments, tool-change/dynamic mapping,
multiple nozzles, general material statistics, and other export routes.

## Verification

Generate independent translation-only two-slot fixtures that differ only
in the object selector (`1` or `2`), with the same single-nozzle assumptions.
In both reference modes verify that both engines write the archive, verify
the five fields and the unchanged record identity/plate weight for the
slot-2 case, and compare both whole archives using the unchanged strict
comparator. The initial slot-1 comparison must pass and the slot-2 field
comparison must fail only on the five recorded differences. After the port,
require both passes in both lanes and exact-ID paired saved load, export,
transform, and sliced archive coverage against the merged parent scope.
Report and stop if another focused archive difference appears.
