# Saved plate options in CLI 3MF exports

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) keeps
plate-local settings separate from the effective print configuration. A
saved project can have an explicit zero sequence count on one plate and
no count on another. Both states survive a slice and export.

## Native behavior

`libslic3r/Format/bbs_3mf.cpp:4585–4593,4654–4661,4668–4673` reads
`first_layer_print_sequence` and `other_layers_print_sequence` as integer
vectors and `other_layers_print_sequence_nums` as one integer. It stores
`imex_parallel_mode` (also read from `ixex_parallel_mode`) and
`imex_head_filament_map` as strings. The last assignment wins.

The importer transfers each config into `PlateData` at `:2458`.
`OrcaSlicer.cpp:4701,7344–7345` and `slic3r/GUI/PartPlate.cpp:8548–8553,8422–8441`
apply that config to the plate and copy it back for export.
`bbs_3mf.cpp:8456–8483` writes each present vector with single spaces,
then the count if present. At `:8496–8504` it skips empty IMEX strings
and the `primary` mode (`libslic3r/IMEXHelpers.hpp:27`). The attribute
writer escapes quotes, ampersands and less-than signs and preserves tab,
CR and LF with character references (`libslic3r/utils.cpp:1661–1681`).

## Rust boundary

Use the loaded metadata keyed by `plater_id` in
`ares-core/src/project/export/saved_presets/plates.rs` and `package.rs`.
Extend `SavedPlate` and `EffectivePlate` with the plate's own options.
In `xml/plates.rs`, write those options after `print_sequence` and before
`filament_map_mode`. Keep slicing, map selection, image ownership, scene
saves and object IDs outside this change.

## Verification

Resave tracked projects with the Native CLI. Export each saved archive
with both CLIs, unsliced and with `--slice 1`. Compare the ordered plate
metadata and stable result fields. Exercise an IMEX head map, a mode
without a map, a custom sequence, an explicit zero and absent options.
Instance IDs and the order of object records can differ independently of
plate configuration.
