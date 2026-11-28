# Create the selected-project slice output directory

## Problem

The Native direct project form accepts a saved 3MF with `--slice 1 --outputdir out` when `out` is absent. It creates `out`, writes `plate_1.gcode`, and continues with the normal result report. Ares currently reaches the G-code file sink with an absent parent and returns an `ENOENT` write error.

Native creates one missing directory level. With `--outputdir missing/inner` and an absent `missing`, Native reports the filesystem error from `boost::filesystem::create_directory` and does not create either directory. Recursive creation would change that behavior.

The premise was reproduced with the repository's synthetic `k1-stock.3mf` in the Official and Seeded v2.5.0 environments. The one-level case returned Native success with `out/plate_1.gcode` and Ares `ENOENT`. The two-level control returned a Native directory-creation error and Ares `ENOENT` with no output directory.

## Upstream behavior

Orca's direct project path builds `outfile` as `outfile_dir + "/plate_" + std::to_string(index + 1) + ".gcode"` in `src/OrcaSlicer.cpp:7185-7190`. `Print::export_gcode` forwards that path to `GCode::do_export` in `src/libslic3r/Print.cpp:4012-4017`.

`GCode::do_export` derives the parent from the target path and checks it in `src/libslic3r/GCode.cpp:2904-2908`. When the parent is absent, it calls `fs::create_directory(folder)`, which creates one level. The subsequent temporary output path and file open begin at `src/libslic3r/GCode.cpp:2911-2928`.

## Ares destination

The behavior belongs in the CLI adapter because the output path is selected and opened there. The direct saved-project route is `crates/ares-cli/src/direct_project.rs:54-64`, which derives `plate_<n>.gcode` from `--outputdir`, and `crates/ares-cli/src/direct_project.rs:160-205`, which constructs `AtomicFileSink` for that destination.

`crates/ares-cli/src/gcode_file_sink.rs:37-70` owns the file sink's destination state. Its existing directory-enabled constructor and `create_dir_all` calls at `:50-70` and `:90-108` are recursive and are used by the multi-plate adapter. The selected saved-project route currently uses `AtomicFileSink::new` at `direct_project.rs:173`, so the destination parent is never created.

The implementation should add a CLI-local one-level parent creation step for this selected saved-project destination. It should use the standard filesystem operation that creates one directory and preserve the existing error path when an ancestor is absent or the parent is not creatable. The core slicing and sink interfaces remain free of filesystem policy changes.

## Included behavior

- A saved 3MF entered through the direct positional CLI form with a positive `--slice` selection.
- An absent final `--outputdir` component is created before the selected plate writes `plate_<n>.gcode`.
- An already existing output directory continues through the current path.
- A missing grandparent remains an error, and no recursive directory tree is created.
- Existing result reporting, atomic G-code publication, statistics, and failure mapping continue through their current adapter paths.

## Deferred behavior

- STL input and its direct adapter route.
- The `slice` subcommand's multi-plate and all-plate output handling.
- 3MF export destinations, settings export, and other output files.
- Changes to `ares-core` or the public G-code sink contract.
