# Create the selected-project slice output directory

## Problem

The Native direct project form accepts a saved 3MF with `--slice 1 --outputdir out` when `out` is absent. It creates `out`, writes `plate_1.gcode`, and continues with the normal result report. Ares currently reaches the G-code file sink with an absent parent and returns an `ENOENT` write error.

Native creates one missing directory level. With `--outputdir missing/inner` and an absent `missing`, Native reports the filesystem error from `boost::filesystem::create_directory` and does not create either directory. Recursive creation would change that behavior.

The premise was reproduced with the repository's synthetic `k1-stock.3mf` in the Official and Seeded v2.5.0 environments. The one-level case returned Native success with `out/plate_1.gcode` and Ares `ENOENT`. The two-level control returned a Native directory-creation error and Ares `ENOENT` with no output directory.

## Upstream behavior

Orca's direct project path builds `outfile` as `outfile_dir + "/plate_" + std::to_string(index + 1) + ".gcode"` in `src/OrcaSlicer.cpp:7185-7190`. `Print::export_gcode` forwards that path to `GCode::do_export` in `src/libslic3r/Print.cpp:4012-4017`.

`GCode::do_export` derives the parent from the target path and checks it in `src/libslic3r/GCode.cpp:2904-2908`. When the parent is absent, it calls `fs::create_directory(folder)`, which creates one level. The subsequent temporary output path and file open begin at `src/libslic3r/GCode.cpp:2911-2928`.

## All `slice_plates::run` routes

`slice_plates::run` has two CLI entry routes. A direct invocation with `DirectSliceArgs.selection` (including direct saved-project `--slice 0`) reaches the selection branch in `crates/ares-cli/src/main.rs:143-151`. The `slice` subcommand has its own `SliceArgs.selection`; it reaches the same branch for every selected plate value, not only `0`. Thus the `slice_plates.rs:201-206` sink construction covers direct `--slice 0`, direct positive `--slice`, and the subcommand's positive or all-plates `--slice` forms. It creates one `PlateSink` per completed plate and now uses `AtomicFileSink::new_with_parent`, which creates at most one missing parent level.

Native uses the same one-level publication policy for all of these selected-plate routes. `plate_to_slice == 0` selects all plates at `src/OrcaSlicer.cpp:7297-7299`; each selected plate constructs `outfile_dir + "/plate_<n>.gcode"` at `:7185-7190` and exports through `:7192-7194`. `Print::export_gcode` forwards the target at `src/libslic3r/Print.cpp:4012-4017`, and `GCode::do_export` checks its parent at `src/libslic3r/GCode.cpp:2904-2908`, using non-recursive `fs::create_directory(folder)`. Therefore a missing immediate output directory is created for every route, while a missing grandparent fails without recursive creation.

The existing Ares export-failure mapping can match Native's observed POSIX exit status: `CliFailure::slice_export_error` assigns return code `-100` at `crates/ares-cli/src/failure/report.rs:245-259`, and `FamilyFailure::flush_and_exit` exits with that code at `:327-335`, producing shell status 156. It cannot match Native's exact Boost stderr through the existing mapping: the Ares detail is the Rust `io::Error` display (`No such file or directory (os error 2)`), while Native emits `boost::filesystem::create_directory: No such file or directory [system:2]: "missing/inner"`. The exit-code parity is therefore expected; the exact stderr wording remains a documented deferred difference unless a later slice explicitly changes failure text mapping.

## Ares destination

The behavior belongs in the CLI adapter because the output path is selected and opened there. The direct saved-project route is `crates/ares-cli/src/direct_project.rs:54-64`, which derives `plate_<n>.gcode` from `--outputdir`, and `crates/ares-cli/src/direct_project.rs:160-205`, which constructs `AtomicFileSink` for that destination.

`crates/ares-cli/src/gcode_file_sink.rs:37-70` owns the file sink's destination state. `AtomicFileSink::new_with_parent` prepares only the immediate parent with `fs::create_dir`; `AtomicFileSink::new` retains the no-directory-creation behavior for other routes. The selected saved-project route passes no error slot at `direct_project.rs:188`, while the multi-plate route passes its slot so an open failure retains the existing `-100` family mapping.

The one-level `std::fs::create_dir` behavior is implemented in the CLI adapter at the first G-code output operation, not when the command starts. For the streamed saved-project and all-plates paths this is `AtomicFileSink::open_if_needed` (`crates/ares-cli/src/gcode_file_sink.rs:91-116`), after loading, validation, and processing have succeeded. The buffered replacement path performs the equivalent creation immediately before its final G-code publication. It runs only when the final parent is absent, does not recreate an existing directory, and preserves the existing error path when an ancestor is absent or the parent is not creatable. No core filesystem API or recursive helper is involved; the core slicing and sink interfaces remain free of filesystem policy changes.

## Included behavior

- A saved 3MF entered through the direct positional CLI form with a positive `--slice` selection.
- A saved 3MF entered through the all-plates `--slice 0` route.
- A saved 3MF entered through the `slice` subcommand with any positive or all-plates `--slice` selection.
- An absent final `--outputdir` component is created at the first G-code output open/publication, after input loading, preset resolution, validation, and processing have succeeded, before `plate_<n>.gcode` is committed.
- An already existing output directory continues through the current path.
- A missing grandparent remains an error, and no recursive directory tree is created. The verification compares the Native and Ares exit codes as well as the absence of the output file and both directory levels. Both engines return shell status 156 through the slice-export family mapping; the exact Native Boost stderr wording remains deferred.
- Existing result reporting, atomic G-code publication, statistics, and failure mapping continue through their current adapter paths.

Verification order is strict: add the test-only failing-first cases in both lanes, implement the one-level creation, then run paired base/tip direct-project and outputdir suites with zero PASS-to-FAIL transitions. The control cases include a missing input and a selected-plate refusal; both compare Native/Ares failure status and require no output directory from either engine.

## Deferred behavior

- Exact Native Boost stderr wording remains deferred even though the existing `-100` mapping matches POSIX status 156.
- STL input and its direct adapter route.
- Exact Native Boost filesystem-error wording for the multi-plate output failure.
- 3MF export destinations, settings export, and other output files.
- Changes to `ares-core` or the public G-code sink contract.
