# Report a disallowed Manual filament head in the CLI

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
checks the `filament_printable` bit for the mapped extruder of each filament
used on the plate in `src/OrcaSlicer.cpp:6891–6907`. An unset bit reports
`CLI_FILAMENTS_NOT_SUPPORTED_BY_EXTRUDER` (`src/libslic3r/Utils.hpp:89`,
`-68`) through `record_exit_reson` with the selected one-based plate and
`Some filaments cannot be printed on the extruder mapped to.` (`:238`).
This admission report has zero layer height, wall loops and infill density;
it does not write plate G-code. `ToolOrdering.cpp:102–115,3095` also
validates the used filaments after grouping, with its left/right nozzle
message for the rejected filament type.

Keep the existing `ares-core` ToolOrdering check in
`options/filament_map_recommend.rs` and `project_slice/gcode_emit/tool_ordering/recommend.rs`.
Carry the Manual rejection as a typed `SliceError` with the rejected filament
and extruder, preserving the existing human-readable message and slicing
metadata. The CLI must not classify a grouping failure by matching text or
recompute the bitmask/used-filament logic. For a saved project selected with
`--slice N`, translate that typed Manual failure in `ares-cli`'s
`direct_project` and `failure` boundaries to the Native admission report.
Other entry points retain their slicing error behavior.

This is an adapter translation, not a move of the check before ToolOrdering.
Ordering against the earlier Native CLI checks (`OrcaSlicer.cpp:6866–6891`)
is unchanged by this slice; it does not claim parity for combinations of
competing failures. `Nozzle Manual` explicit-map admission and its `-2` error,
`--slice 0`, replacement-preset projects, the catalog subcommand and generic
slicing failures are outside this slice.

Use the same synthetic H2C 0.8 mm, PLA and right-only TPU setup for both
Manual head assignments, plus an untouched stock 0.8 mm single-PLA project.
Compare Native and Ares `--slice 1` in the official and seeded lanes. The
left assignment reports `-68`, plate 1, Native error text and admission
metadata, without writing plate G-code. The right assignment and the
single-filament default both write a plate and match Native's complete
ordered G-code after normalizing only the generator line.
