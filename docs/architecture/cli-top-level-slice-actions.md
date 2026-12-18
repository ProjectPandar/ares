# Top-level CLI slice actions and `--export-stl` combinations

Native reads `export_slicedata` (`PrintConfig.cpp:12740-12744`), `load_slicedata`
(`:12746-12750`), `assemble` (`:12961-12965`), `load_assemble_list`
(`:13119-13123`) and `allow_mix_temp` (`:13252-13256`) independently of the
action flags; they are accepted at the top level as well as after the `slice`
subcommand. The action loop (`OrcaSlicer.cpp:6297-6460`) runs actions in argv
order. When `--export-stl` and `--slice` are both present, the STL action
(`:6398-6412`) and slicing both execute and the first failure aborts the run.
The final success report is written once (`record_exit_reson`,
`:8126-8136`).

## Upstream behavior

- `--allow-mix-temp` sets `allow_mix_temp` (`PrintConfig.cpp:13252-13256`) and
  is consumed by the slicing context, including saved-project slicing.
- `--assemble` and `--load-assemble-list` enter the transform/assembly path
  (`OrcaSlicer.cpp:4901-4910`, `:1717-1722`). `load_assemble_list` with input
  model files or transforms is rejected with `Invalid parameters to the
  slicer.` (-2, exit 254). Slicing a saved project after `assemble` without
  arrangement reaches the slicer and reports `Nothing to be sliced` (-50, exit
  206) (`:6563-6572`).
- `--export-slicedata DIR` runs inside each plate after G-code export
  (`OrcaSlicer.cpp:7245-7261`): `Print::export_cached_data`
  (`Print.cpp:6640-6705`) removes and recreates `DIR/<plate>` with a
  non-recursive `fs::create_directory`. When the parent directory is missing,
  creation fails with -53 (`Utils.hpp:74`, `OrcaSlicer.cpp:223`); the already
  written G-code is retained, `record_exit_reson` writes the -53 report with
  the plate metrics, and the run exits 203.
- `--load-slicedata DIR` runs before slicing (`OrcaSlicer.cpp:7093-7113`):
  when the cache directory is missing, Native logs the load error and
  continues with normal slicing.
- `--export-stl` combined with `--slice` runs both actions in argv order; the
  STL action itself does not write the final success report.

## Ares boundary

`crates/ares-cli/src/args.rs` `DirectSliceArgs` omits all five flags, and
top-level `export_stl` conflicts with `selection`. The `slice` subcommand
accepts the flags in `args/slice_args.rs`, but `export_stl::run` rejects
`--slice`, `--load-slicedata` and `--export-slicedata` before any action runs
(`export_stl.rs:35-38`). Saved-project slicing (`direct_project.rs`) and STL
slicing contexts (`direct_stl.rs`) do not apply `allow_mix_temp`. `assembly.rs`
takes `SliceArgs` directly and keeps an arrange-0 gate (`assembly.rs:103-107`)
that rejects saved-project `--assemble --slice 1`. Top-level dispatch runs only
the STL exporter when `--export-stl` is set, even with `--slice`.

## Change and verification

1. Admit `--allow-mix-temp`, `--assemble`, `--load-assemble-list`,
   `--export-slicedata` and `--load-slicedata` on `DirectSliceArgs` with the
   same shapes as the `slice` subcommand, and remove the `selection` conflict
   from top-level `--export-stl`. Thread `allow_mix_temp` into saved-project
   and STL slicing contexts.
2. Route `--assemble` and `--load-assemble-list` through the shared assembly
   path by converting parsed args into a request shared with `SliceArgs`, and
   drop the arrange-0 gate so saved-project assembly reaches the slicer.
3. Run `--export-stl` with `--slice` in argv order for the top level and the
   `slice` subcommand, suppressing the exporter's success report when the
   slice action already writes the final report.
4. After G-code is written, implement the cache leaf step for
   `--export-slicedata`: remove and recreate `DIR/<plate>`; on failure write
   the -53 report with plate metrics and exit 203. Exporting the per-object
   cache payload is not implemented and refuses loudly rather than claiming
   success.
5. For `--load-slicedata`, a missing cache directory falls back to normal
   slicing; an existing cache directory is refused loudly because cache payload
   loading is not ported.

Verification compares Native and Ares for the top-level rows
(`--export-slicedata` with missing cache parent, `--allow-mix-temp`,
saved-project `--assemble`, missing `--load-slicedata`,
`--load-assemble-list` misuse) and for the mapped `slice` subcommand rows
combining `--export-stl` with `--slice` and slicedata flags, in both parity
lanes.

## Deferred and shared scope

Per-object layer/region cache JSON serialization and cache payload loading are
not ported; the cache payload boundary remains the accepted slicedata cache
design. The stderr-to-diagnostic-log channel and `--outputdir` report
destination for early assembly failures remain with the early-failure report
work; this change preserves the existing assembly failure routing while making
exit codes and action admission Native-identical.
