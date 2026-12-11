# Top-level `--export-stls` directory export

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:12762`: `export_stls` is a string CLI action
  ("Export multiple STLs to directory").
- `src/OrcaSlicer.cpp:6405-6412`: the action records the directory, adds
  default instances to each loaded model, and calls
  `export_models(IO::STL, export_stls_dir)`.
- `src/OrcaSlicer.cpp:1969-2009` and `:6272-6280`: ordinary model import and
  the final placement before actions. Per-object binary emission and
  `obj_<n>_<basename>.stl` naming follow the `export_models` STL branch.

## Ares destination

`crates/ares-cli` top-level (`DirectSliceArgs`) argv, dispatched next to the
existing top-level `--export-stl` arm. The export itself reuses the core
export path the `slice` subcommand already uses for `--export-stls`
(`export_stl.rs` shared `export()` over `ares_core::export_stls`); no second
implementation is added. The top-level arm only adds the argument and
dispatch, keeping Native's placement-before-actions semantics as already
implemented by that shared path.

## Included behavior

- `--export-stls <dir>` on the Native-form argv, single or multiple
  positional inputs, with or without explicit machine/process/filament
  preset files.
- Written files are compared by inventory and full bytes (STL files exact;
  the Linux `result.json` compared with its two wall-clock fields masked,
  as in the existing multi-input export tests).
- The `slice` subcommand route is unchanged.
- `--allow-newer-file` is passed through to the shared export path, as
  upstream reads it for CLI runs (`OrcaSlicer.cpp:1613-1615`) and applies
  it in the file-version check (`OrcaSlicer.cpp:1776`).

## Loud refusals (deferred with their upstream lines)

- `--convert-unit` combined with `--export-stls` is refused. Upstream
  applies unit conversion as a transform (`OrcaSlicer.cpp:4961`); combined
  with the directory export it is deferred.
- `--export-stl` combined with `--export-stls` is a clap conflict. Upstream
  runs both actions in argv order (`OrcaSlicer.cpp:6286-6412`); the
  combination is deferred.

## Deferred behavior

- Top-level `--export-stl` (singular) with multiple inputs: the existing
  direct arm requires exactly one positional STL and stays that way unless
  the same dispatch falls out with no extra code.
- Transforms combined with the export action, saved-project top-level
  export, and the `--export-obj` action (its definition is commented out
  upstream).
