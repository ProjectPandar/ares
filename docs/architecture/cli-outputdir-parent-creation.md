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

The implementation should add one-level `std::fs::create_dir` behavior in the CLI adapter at the first G-code output operation, not when the command starts. For the streamed saved-project path this is `AtomicFileSink::open_if_needed` (`crates/ares-cli/src/gcode_file_sink.rs:91-116`), after loading, validation, and processing have succeeded. The buffered replacement path performs the equivalent creation immediately before its final G-code publication. It must run only when the final parent is absent, must not recreate an existing directory, and must preserve the existing error path when an ancestor is absent or the parent is not creatable. Do not add a core filesystem API or recursive helper; the core slicing and sink interfaces remain free of filesystem policy changes.

## Included behavior

- A saved 3MF entered through the direct positional CLI form with a positive `--slice` selection.
- An absent final `--outputdir` component is created at the first G-code output open/publication, after input loading, preset resolution, validation, and processing have succeeded, before `plate_<n>.gcode` is committed.
- An already existing output directory continues through the current path.
- A missing grandparent remains an error, and no recursive directory tree is created. The verification compares the Native and Ares exit codes as well as the absence of the output file and both directory levels. Native currently returns its directory-creation error while Ares returns its existing `ENOENT` mapping; that exit-code difference is recorded as a known deferred mismatch unless this slice explicitly aligns the mapping.
- Existing result reporting, atomic G-code publication, statistics, and failure mapping continue through their current adapter paths.

Verification order is strict: add the test-only failing-first cases in both lanes, implement the one-level creation, then run paired base/tip direct-project and outputdir suites with zero PASS-to-FAIL transitions. The control cases include a missing input and a selected-plate refusal; both compare Native/Ares failure status and require no output directory from either engine.

## Deferred behavior

- **Known divergence:** the multi-plate adapter's `create_dir_all` calls in `crates/ares-cli/src/gcode_file_sink.rs:50-70,90-108` are recursive, while Native's `GCode::do_export` creates only one level on every G-code export route. That separate gap is not fixed here.
- STL input and its direct adapter route.
- The `slice` subcommand's multi-plate and all-plate output handling.
- 3MF export destinations, settings export, and other output files.
- Changes to `ares-core` or the public G-code sink contract.
