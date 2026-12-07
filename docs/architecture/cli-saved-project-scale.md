# Scale a selected saved 3MF plate from the CLI

This slice adds `--scale FACTOR` to `ares --slice N --outputdir DIR PROJECT.3mf`
when `N` is positive and an Orca/BBL project is sliced with its saved presets.
Omission keeps the saved geometry. Unit scale has no geometric effect. A
positive non-unit factor uniformly scales the imported volumes without
multiplying their offsets or the saved instance translations.

## Native source and order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in this section are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:13030–13034` declares `--scale` as a `coFloat`
   transform with default `1`. `OrcaSlicer.cpp:8203–8227` calls
   `DynamicConfig::read_cli` and collects explicitly supplied transform keys.
   `libslic3r/Config.cpp:1813–1820,1848–1855,1865–1872,1910–1917` accepts
   separated and equals values, records the key once and overwrites its scalar
   value on repetition. The default alone does not schedule a scale action.
2. `OrcaSlicer.cpp:1757–1769` passes the slice ID to the loader and disables
   automatic arrange for the loaded saved project. The positive-plate importer
   admits the objects named on that plate (`libslic3r/Format/bbs_3mf.cpp:2200–2222`).
   It retains the admitted objects' instances, not just the instances named
   by the plate. This admission precedes transforms and is not the final
   print-volume check.
3. The transform loop (`OrcaSlicer.cpp:4909`) narrows the scalar to `float`,
   rejects nonpositive ratios, and calls `ModelObject::scale` on each admitted
   object (`:5142–5153`). `libslic3r/Model.hpp:525–527` expands the ratio to
   the three axes. `libslic3r/Model.cpp:1950–1956,3054–3057` multiplies each
   volume's current scaling factors and invalidates object bounds. The
   volume offset, rotation and instances are not scaled. There is no drop or
   recenter step in this operation.
4. The `arrange` key in the same loop only records whether to pack
   (`OrcaSlicer.cpp:5051–5066`). The plate ID check (`:5291–5296`) and
   optional packing (`:5619–5622,5814–5847,6011–6012`) run after scale,
   regardless of flag order. Scale does not force arrangement. The `slice`
   action uses the transformed model and the requested plate
   (`:6441–6445,6468–6477,6522–6532`).

## Rust destination

Parse an optional scalar for the top-level CLI and admit it only on the saved
Orca/BBL preset route above. Accept both `--scale FACTOR` and `--scale=FACTOR`.
A repeated valid scalar supplies the last value, not a second multiplication.
Narrow to `f32` before validating or applying the ratio. Reject nonfinite or
nonpositive narrowed factors without publishing G-code. Exact malformed or
invalid-factor diagnostics and precedence are not part of this slice.

Pass the explicit ratio from `crates/ares-cli/src/direct_project.rs` through
`crates/ares-core/src/project_slice/streaming.rs::slice_cli_project_to_sink`.
In `project_slice/state.rs`, after saved config admission, prepare the positive
import scope with `project/domain/import_scope.rs::Project::prepare_import_scope`
before changing volumes. Apply scale once to that loaded model. Change volume
scaling while preserving the volume frame, existing mesh and annotations,
instance transforms, and saved plate mapping. Do not use the plater's
instance scale or drop path. Establishing import scope first prevents final
plate projection from rematerializing the original volume transforms.

Give the scaled model to the existing selected-plate packer if arrange is
forced. Otherwise continue to the final plate view and print preparation
without packing. Do not reopen or rewrite the 3MF. Keep the CLI's report and
G-code output handling on the existing saved-project path.

Deferred: rotate, other transforms, combined-transform test coverage,
`--slice 0`, replacement or refreshed presets, other 3MF modes, STL,
exports, the separate `slice` subcommand, and GUI/WASM actions.

## Verification

Generate a saved Orca/BBL project with stock Snapmaker U1 presets and the
same synthetic notched prism as in [selected-plate force arrangement](cli-saved-project-force-arrange.md#public-verification).
Restore the off-center build pose without changing plate membership. Run
`--slice 1 --outputdir out` against the same saved bytes in both engines.

| Scale | Native footprint | Native layers | Behavior on the implementation |
| --- | --- | --- | --- |
| Omitted | 28×12 mm | 10 | Retains saved geometry and matches Native |
| `1` | 28×12 mm | 10 | Matches omission and Native |
| `1.5` | 42×18 mm | 12 | Matches Native's scaled geometry |

Require process and report success, `plate_index: 1`, center `(66,66)`, and
full ordered `plate_1.gcode` equality with only the existing producer and
vendor timestamp normalization in the official and seeded lanes. Confirm the
scaled Native stream differs from omission. The pre-change CLI rejects both
explicit values at argv and publishes neither result JSON nor G-code. The
omitted control already passes. Do not commit Native outputs.
