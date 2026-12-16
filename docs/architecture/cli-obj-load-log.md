# CLI OBJ loader failure log records

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) loads direct
positional `.obj` inputs through `Model::read_from_file`
(`src/libslic3r/Model.cpp:357-360`), which calls `load_obj`
(`src/libslic3r/Format/OBJ.cpp:38-241`) with the resolved input path
(`src/OrcaSlicer.cpp:1724-1758`). Before loading, the CLI resolves every
positional input via `resolve_cli_input_path`
(`src/OrcaSlicer.cpp:8213-8217`, `src/libslic3r/utils.cpp:1577-1588`): an
absolute argument is unchanged, while a relative argument is completed against
the working directory and lexically normalized without consulting the
filesystem. `load_obj` logs that resolved path.

`load_obj` writes the following error records to the diagnostic log:

* `OBJ.cpp:45-48`: `objparse` returns false, then
  `load_obj: failed to parse <path>` (no message suffix).
* `OBJ.cpp:91-95`: a polygon has more than four vertices, then
  `load_obj: failed to parse <path>. The file contains polygons with more than 4 vertices.`
* `OBJ.cpp:96-100`: a polygon has fewer than three face vertices, then
  `load_obj: failed to parse <path>. The file contains polygons with less than 2 vertices.`
* `OBJ.cpp:140-143`: a face vertex index is outside the position table, then
  `load_obj: failed to parse <path>. The file contains invalid vertex index.`
* `OBJ.cpp:225-229`: the constructed mesh is empty, then
  `load_obj: This OBJ file couldn't be read because it's empty. <path>`.

The four specific messages are also assigned to `message`, which reaches CLI
stderr with the input path prefix; the diagnostic log records the full
`load_obj:` line before returning false.

## Ares boundary

`crates/ares-core/src/project/obj.rs::read` produces the matching messages as
`SliceError::InvalidInput(message)`, and
`crates/ares-core/src/project/domain/multipart/cli_stl.rs::CliModel::obj`
wraps them in `SliceError::ModelRead`. The messages already match the
upstream four specific texts.

`crates/ares-cli/src/direct_stl/inputs.rs::load_models` keeps the `read_obj`
branch's error in a `CliFailure::invalid_model_input` with stderr
`{path}: {error}`, but it never calls `DiagnosticLog`, so no `00000.log` or
`--logfile` record is written. `load_models` borrows `DirectSliceArgs`
immutably, while `FilamentIds` also holds a borrow into the same argument
structure; the diagnostics field must be mutably accessible when the OBJ
error is produced.

## Change

Add `DiagnosticLog::obj_load_error(&mut self, path: &Path, error: &SliceError)`:

* unwrap `SliceError::ModelRead` to its inner `SliceError::InvalidInput(message)`;
* for `"This OBJ file couldn't be read because it's empty."` log
  `load_obj: {message} {path}`;
* for `"The file contains polygons with more than 4 vertices."`,
  `"The file contains polygons with less than 2 vertices."`, and
  `"The file contains invalid vertex index."` log
  `load_obj: failed to parse {path}. {message}`;
* for other `InvalidInput` messages log
  `load_obj: failed to parse {path}`.

Resolve the logged path through `crate::positional_warnings::resolve_input`
(the existing equivalent of `resolve_cli_input_path`) before formatting the
record, so relative arguments display as completed, lexically normalized
paths while absolute arguments remain unchanged.

Change `crates/ares-cli/src/direct_stl/filament_ids.rs::FilamentIds` to store
its own ids rather than borrowing the argument slice, so
`direct_stl::run` can pass `&mut args` to `inputs::load_models`. In the
`read_obj` error path call `args.diagnostics.obj_load_error(path, &error)`
before returning the existing `CliFailure`. Keep exit code, stderr, report,
and artifact behavior unchanged.

## Scope and deferrals

Included: direct fresh positional OBJ load failures through the existing
four message classes plus the generic parse fallback; `--debug 0` and
`--logfile` behavior through the existing diagnostic sink; valid OBJ and STL
controls with no log record.

Deferred: assembly-list OBJ loading (`OrcaSlicer.cpp:896-903`), MTL parsing
records (`OBJ.cpp:71-80`), parser-internal `ObjParser:` records, and the
`Print.cpp:5637` wipe-tower footprint record.

## Verification

Extend `crates/ares-cli/tests/orca_parity/direct_stl_slice/obj.rs` to read the
cwd log file in both engines for each case: the four model-read fixtures must
produce the exact upstream `load_obj:` line with the resolved input path, and
the valid OBJ/STL cases must leave no log file. Also cover `--debug 0`
suppression and `--logfile` redirection. Run the module in both official and
seeded modes.
