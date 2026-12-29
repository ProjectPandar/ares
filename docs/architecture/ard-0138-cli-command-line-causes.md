# ARD-0138: Command-line causes on the 2.5.0 parity branch

## Upstream boundary

All citations are OrcaSlicer v2.5.0:

- `OrcaSlicer.cpp:8221-8226,6380-6510,7589-7620`: an option that takes a value
  may consume the only positional input, leaving no input files; the action
  loop admits that shape instead of rejecting it in argument parsing. Empty
  inputs must not be indexed by precheck or error closures.
- `OrcaSlicer.cpp:3851-3866`: the palette-growth and flush-matrix rebuild is
  gated on the project config having `filament_colour`; a CLI-only
  `--filament-colour` override reaches raw settings but does not create a
  project palette or trigger the flush rebuild.
- `OrcaSlicer.cpp:3516-3548`: `--uptodate` regenerates or empties
  `filament_self_index` for the current filament count, including zero
  filaments on a fresh STL, and settings export carries that refreshed index.
- `OrcaSlicer.cpp:1453-1467`: action conflicts with `--export-settings -` are
  checked in command-line order, including `--orient`, `--ensure-on-bed`,
  `--assemble`, `--scale`, and saved-project transforms.
- `OrcaSlicer.cpp:5143-5148,6380-6510`: non-positive or non-finite `--scale`
  is `CLI_INVALID_PARAMS` before actions; a saved `--slice N` selection above
  the plate count is validated only on the single saved-project input, while
  export actions run before the slice loop. `--skip-objects` has no upfront
  clap conflict rejection.
- `OrcaSlicer.cpp:535-586,4911-4935`: a failed `--export-3mf` writes
  `result.json` beside `--outputdir`, while its error line names the
  destination (`Project export to <destination> failed`). The UB3 refusal for
  assembling a multi-object/multi-plate saved BBL 3MF without `--arrange 1`
  applies only when the saved project has no stored assembly items.
- `OrcaSlicer.cpp:1451-1468,4973-5002,5270-5288`: after CLI option parsing,
  `CLI::run` orients every object marked by `--orient 1` before dispatching
  actions, including passive actions such as `--min-save` or
  `--export-slicedata` that neither slice nor write a report.
- `Config.cpp:1798-1832`: the CLI option table is built from every
  `PrintConfigDef` option; an unknown token is reported verbatim after its
  leading dashes are removed, so `-10%` prints `Invalid option --10%`. The
  usage text printed after the error is Ares's own and is an accepted
  difference.
- `PrintConfig.cpp:9193-9225,9360-9388,10541-10562`: the legacy SLA
  `material_correction` and `relative_correction` vectors are command-line
  options and expand into their `_x`, `_y`, `_z` fields.
- `Model.cpp:2793-2810` and `Format/bbs_3mf.cpp:5425-5455,8375-8395`:
  `ModelVolume::center_geometry_after_creation` stores the f64 bounding-box
  center in `source.mesh_offset`, and 3MF export writes that `Vec3d` with
  double precision.
- `OrcaSlicer.cpp:3510-3622`: a saved first 3MF with `--load-filaments` keeps
  its embedded printer/process/bed settings and overlays loaded filament slots
  onto that embedded configuration. When more filament files are loaded than
  the project embeds, the 2.5.0 loop reads old_start_indice past its one-entry
  vector; that behaviour is undefined and is not ported.

## Ares destination boundary

- `crates/ares-cli/src/args.rs`, `args/action_order.rs`, `args/print_options.rs`,
  `args/saved_transform.rs` and `direct_stl/{ground,skip_objects}.rs` own CLI
  admission, option ordering, exported STL settings, and parser text;
  `options/registry.rs` registers every option spelling.
- `crates/ares-cli/src/dispatch.rs`, `dispatch/preflight.rs`,
  `dispatch/passive.rs`, `export_3mf*.rs`, `export_stl/saved.rs` and
  `failure/export.rs` own action order, stdout conflicts, export reports and
  passive loading.
- `crates/ares-core/src/profiles/entry/load_settings.rs` and
  `load_settings/compose.rs` own settings export, `--uptodate` refresh and saved
  project composition.
- `crates/ares-core/src/options/flush_matrix/preparation.rs`,
  `project/raw_settings.rs`, `raw_settings/{deserialize,filament_variants,grown}.rs`
  and `project_slice/cli_stl.rs` own CLI-only palette handling and plate
  selector scope.
- `crates/ares-core/src/project/domain/stl_units.rs`,
  `project/domain/profile_input/stl.rs`,
  `project/domain/multipart/cli_stl/objects.rs`, `project/export/geometry.rs`,
  `project/export/geometry/ground.rs` and `project/export/stl.rs` carry the f64
  source offset; `project/export/assemble.rs` keeps saved-project embedded
  settings on the assemble route.
- `crates/ares-cli/src/failure/slicing.rs` and `batch 10b` own the
  process/export warning boundary.

## Decision

1. A value-taking option may consume the only positional input; the CLI admits
   zero-input runs and executes the normal action loop without indexing
   `args.inputs[0]`.
2. A CLI-only `--filament-colour` palette is load-local and never serialized;
   it keeps the default flush matrix and does not run support-count rejection.
3. `--uptodate` refreshes `filament_self_index` in exported STL settings,
   including empty-filament export.
4. `--export-settings -` rejects transforms and incompatible actions in argv
   order; scale validation runs before actions; saved plate selectors are
   scoped to the single saved input; `--skip-objects` has no clap route
   conflict.
5. Export failure reports go to the output directory while the error line names
   the destination; the UB3 assemble refusal is skipped for saved projects with
   assembly items.
6. Passive CLI actions still load the input; `--orient 1` prints the
   orientation table for them, and the report is unchanged.
7. Unknown option tokens are reported verbatim (including `--10%`), and every
   `PrintConfigDef` option, including the SLA legacy correction vectors, is
   registered with the CLI parser. `material_correction` and
   `relative_correction` accept vector operands and expand to `_x/_y/_z`.
8. STL source offsets remain f64 from the mesh bounding-box center through 3MF
   export, without an f32 round trip.
9. A saved first 3MF with loaded filament presets on `--assemble --export-3mf`
   composes against its embedded settings, so printer/process/bed and flush
   settings stay intact for defined loaded counts.
10. Loading more filament files than the project embeds stays a typed
    `LoadedFilamentsExceedProject` refusal on every route, including
    `--assemble --export-3mf`. Native's out-of-bounds output for that input is
    undefined and remains an accepted known difference.
11. Different usage/help text and the post-error usage body are accepted
    differences; the exit code and the diagnostic line before the usage text
    are kept. Native's undefined post-merge support-count check is not ported.
12. Slicing-warning retention at the process/export boundary stays with the
    batch-10b warning engine; the CLI tests only keep the two witnesses.
