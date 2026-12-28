# Assembled sliced export keeps volume offsets in place

## Decision

For a fresh `--assemble` project with `--slice N`, Native imports the model
once and slices the assembled plate without repeating the 3MF importer's
single-volume offset normalization (`Format/bbs_3mf.cpp:2337-2358`). The
unarranged instance transform and the volume matrix therefore keep their
loaded split, which determines the floating-point transform order used by
placement and slicing.

The Ares `--slice N --export-3mf` path re-entered `Project::select_plate`
with a selected plate, which treated the already assembled project as a
fresh selected saved import. `selected_import_objects` then called
`normalize_volume_offsets`, folding the volume offset into every instance
transform and zeroing the volume matrix. That changed the final G-code in
the last digits of extrusion and moved an `M73` line compared with the
direct `--slice N` run.

## Ares boundary

When slicing an assembled CLI project (`Project::is_cli_assembled`), select
the target plate for validation with `plate_view(id, false)`, matching the
direct STL slice precheck path, instead of the importer-selected
`select_plate(Some(id))` path.

## Verification

Parity tests compare Native and Ares G-code for a single STL input with
`--assemble --slice 1` both with and without `--export-3mf out.3mf`.
