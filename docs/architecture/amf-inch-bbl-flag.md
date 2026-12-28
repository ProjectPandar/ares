# AMF `unit="inch"` Load Flag

## Upstream Source Boundary

- `libslic3r/Format/AMF.cpp:268,284,941-942,1021-1022`: parsing an AMF root with `unit="inch"` sets `m_use_inches`, returned through `load_amf`'s `use_inches` pointer.
- `libslic3r/Model.cpp:465-466`: `read_from_file` passes its `is_xxx` output pointer to `load_amf`; `OrcaSlicer.cpp:1740,1758` supplies that pointer as `is_bbl_3mf`, so an inch AMF sets the run's `is_bbl_3mf` flag.
- `OrcaSlicer.cpp:1759-1766`: a non-first input that sets the flag exits with `CLI_FILELIST_INVALID_ORDER` (252).
- `OrcaSlicer.cpp:1776,1969-1978,5051-5066`: the flag disables automatic arrangement and skips the load-time `ensure_on_bed` loop; explicit `--arrange 1` still forces arrangement.
- `OrcaSlicer.cpp:2770-2772,2820-2840`: the flag sets `fetch_upward_values` and `fetch_compatible_values`; the exported project settings carry the resulting `upward_compatible_machine` key, and without automatic arrangement the plate has no model-instance records.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: carry the AMF `use_inches` result on `CliModel::Amf`, set `ProjectDocuments`' run flag for a single inch AMF, and skip the load-time grounding in `CliModel::append` when the flag is set.
- `crates/ares-cli/src/direct_stl/inputs/read.rs`, `crates/ares-cli/src/first_3mf/models.rs`, `crates/ares-cli/src/first_3mf.rs`: preserve the flag and return `FileListInvalidOrder` when an inch AMF is not the first positional input.
- `crates/ares-cli/src/direct_stl/arrange.rs`, `crates/ares-cli/src/direct_stl.rs`: suppress automatic single-AMF arrangement when the flag is set, unless `--arrange 1` forces it.
- `crates/ares-core/src/project/export/geometry/load.rs`: `amf()` passes `ground = !use_inches` so the default export route does not arrange or ground an inch AMF.
- `crates/ares-core/src/project/export/geometry/many.rs`: reject a non-first inch AMF in the merged export route and update `CliModel::Amf` matches.
- `crates/ares-core/src/project/domain/profile_input.rs`, `profile_input/stl_settings.rs`, `profile_input/mapped_prime_tower.rs`: seed the BBL collection defaults when the run flag is set, pass the flag to the process `different_settings_to_system` column, and apply the single-filament prime-tower `enable_prime_tower` bookkeeping to slice profiles.
- `crates/ares-core/src/project/export/project_settings.rs`, `crates/ares-core/src/project_slice/cli_stl.rs`: export and slice paths seed/read the same run flag so G-code headers and exported project settings carry `upward_compatible_machine` like Native.

## Included Behavior

- Plain and ZIP `unit="inch"` AMF exports, MK4/P1S slices, and multi-input pairs where an inch AMF follows another input match Native's exit codes, 3MF members, G-code, and reports.

## Deferred Adjacent Behavior

- The existing `--convert-unit` scaling path (`Model.cpp:976-1040`) is unchanged; this slice only mirrors the loader's `use_inches`/`is_bbl_3mf` flag.
