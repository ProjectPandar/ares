# ARD-0139: Remaining command-line parity causes

## Upstream boundary

All citations are OrcaSlicer v2.5.0:

- `OrcaSlicer.cpp:1451-1468,4973-5002,5270-5288`: after CLI option parsing,
  `CLI::run` orients every object marked by `--orient 1` before dispatching
  actions, including passive actions such as `--min-save` or
  `--export-slicedata` that neither slice nor write a report.
- `OrcaSlicer.cpp:1476-1486,8296-8327`: a command line without an action
  reports `Neither DISPLAY nor WAYLAND_DISPLAY set, GUI mode not available.`
  followed by the full help text beginning `OrcaSlicer-2.5.0:` and
  `Usage: orca-slicer [ OPTIONS ] [ file.3mf/file.stl ... ]`, exiting 1.
- `Config.cpp:1798-1832`: the CLI option table is built from every
  `PrintConfigDef` option; an unknown token is reported verbatim after its
  leading dashes are removed. A negative operand such as `-10%` is therefore
  printed as `Invalid option --10%`.
- `PrintConfig.cpp:9193-9225,9360-9388,10541-10562`: the legacy SLA
  `material_correction` and `relative_correction` vectors are command-line
  options and expand into their `_x`, `_y`, `_z` fields.
- `OrcaSlicer.cpp:3862-3868,3925-3935` with `Config.hpp:451-472`: when
  `--load-filaments` updates a vector with `set_at`, the vector grows to the
  targeted slot. If the flush rebuild enters and `filament_is_support` then
  differs from the `filament_colour` count, the CLI exits with
  `CLI_CONFIG_FILE_ERROR` (`-5`) before any later filament-count handling.
- `Model.cpp:2793-2810` and `Format/bbs_3mf.cpp:5425-5455,8375-8395`:
  `ModelVolume::center_geometry_after_creation` stores the f64 bounding-box
  center in `source.mesh_offset`, and 3MF export writes that `Vec3d` with
  double precision.
- `OrcaSlicer.cpp:3510-3561,3575-3622,3660-3866,3925-3935`: a saved first 3MF
  with `--load-filaments` keeps its embedded printer/process/bed settings and
  overlays loaded filament slots. On the `--assemble --export-3mf` route two
  loaded files against one embedded filament read `old_start_indice` past its
  one-entry vector; the reference v2.5.0 binary observes slot start 21840 for
  the second file, producing 21841-entry per-variant arrays whose first 21840
  entries repeat the first filament value and whose last entry is the second
  filament's value, with `filament_self_index` filled with `1`.

## Ares destination boundary

- `crates/ares-cli/src/dispatch.rs` runs the passive-action load and
  orientation diagnostic before returning.
- `crates/ares-cli/src/args.rs` and `args/orca_help.txt` own the no-action help
  text; `args/print_options.rs` and `options/registry.rs` register every print
  option and parse legacy SLA correction vectors.
- `crates/ares-core/src/project/domain/stl_units.rs`,
  `project/domain/profile_input/stl.rs`,
  `project/domain/multipart/cli_stl/objects.rs`,
  `project/export/geometry.rs`, `project/export/geometry/ground.rs` and
  `project/export/stl.rs` carry the f64 source offset.
- `crates/ares-core/src/project/domain/profile_input/three_mf_flush_guard.rs`
  owns the pre-refusal support-count check.
- `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs` and
  `profiles/entry/load_settings/compose.rs` own the saved-model export overlay
  and the observed overflow layout.

## Decision

1. Passive CLI actions still load the input; `--orient 1` prints the
   orientation table for them, and the report is unchanged.
2. A command line without an action always prints the v2.5.5 diagnostic text
   and the v2.5.0 help text, then exits 1.
3. Unknown option tokens are reported verbatim (including `--10%`), and every
   `PrintConfigDef` option, including the SLA legacy correction vectors, is
   registered with the CLI parser.
4. `material_correction` and `relative_correction` accept their vector operands
   and expand to the legacy `_x`, `_y`, `_z` fields.
5. When loaded filament files would otherwise be refused for exceeding the
   embedded count, Ares first applies the v2.5.0 flush support-count check and
   returns `CLI_CONFIG_FILE_ERROR` (`-5`) when that check fires.
6. STL source offsets remain f64 from the mesh bounding-box center through
   3MF export, without an f32 round trip.
7. The saved-project `--assemble --export-3mf` route keeps embedded settings and
   reproduces the observed Native overflow array layout instead of the slice
   route's typed refusal.
8. The slicing warning retention rule stays in ARD-0138.

## Relationship to earlier ARDs

- ARD-0123 still applies to the slice route's typed refusal for more loaded
  filaments than the project embeds. Its deferred UB note is narrowed by
  decision 7 for the saved-project export-assemble route, where the reference
  binary's observed layout is reproduced for archive parity.
- ARD-0138 records slicing-error warning retention, which is independent of
  these command-line causes.
