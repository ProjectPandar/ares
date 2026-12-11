# Top-level `--export-stl` with multiple STL inputs

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:12757-12760`: `export_stl` is a boolean CLI
  action ("Export the objects as single STL.").
- `src/OrcaSlicer.cpp:6297`: the action loop iterates `m_actions` in argv
  order.
- `src/OrcaSlicer.cpp:6398-6404`: the `export_stl` arm adds default instances
  to each loaded model and calls `export_models(IO::STL)` with an empty
  directory.
- `src/OrcaSlicer.cpp:8332,8349-8365`: per model, per object, the STL branch
  writes `obj_<n>_<name>.stl` under `<outputdir>/stl/` (`:8440` ff.). Nothing
  limits the number of loaded models, so several positional STL inputs are
  exported together, numbered in positional order.
- Model loading rejects an input whose extension is not a model format:
  exit 250 (return code -6), stderr
  `<path>: Unknown file format: input file must have .stl, .obj, or .amf(.xml)
  extension.`, and a `result.json` with return code -6. With no inputs the
  export arm still succeeds: exit 0, a success `result.json`, and no STL
  files.
- `Model::read_from_file` (`Model.cpp:353-486`) dispatches by extension:
  `.stl`/`.oltp` to the STL loader, `.obj` to `load_obj`, `.glb`/`.gltf`/
  `.fbx` to the textured assimp loader, `.svg`, `.drc`, `.amf`, and `.3mf`
  to their loaders (plus Apple-only `.usd*`/`.abc`/`.ply` under
  `__APPLE__`); STEP loads through the separate `read_from_step` loader
  (`Model.cpp:240`). The unknown-format throw above is only the final
  `else` of that dispatch.

## Ares destination

`crates/ares-cli` top-level (`DirectSliceArgs`) `--export-stl` arm in
`export_stl.rs::run_direct`, stacked on the top-level `--export-stls` slice
(`cli-export-stls-top-level.md`). This is an admission change only: the
singular arm currently requires exactly one positional STL. The export
itself reuses the shared `export()` route over `ares_core::export_stls` —
the same merge the `slice` subcommand `--export-stl` route already matches
against Native (`cli_export_stl_merges_two_stls_*` in
`export_stls_multi_input.rs`). No new merge logic is added in the CLI.

## Included behavior

- Top-level `--export-stl` accepts one or more positional `.stl` inputs and
  exports each loaded object in positional order under
  `<outputdir>/stl/obj_<n>_<name>.stl`, byte-compared against Native under
  the canonical `--arrange 0 --orient 0` prefix (with explicit
  machine/process/filament presets), including the reversed-input-order
  shape.
- Zero positional inputs succeed like upstream: exit 0, success
  `result.json`, no STL files.
- A positional input with an extension upstream does not dispatch to any
  loader is refused like upstream model loading: exit 250 (return code
  -6), the unknown-format stderr line naming the input, and a
  `result.json` with return code -6.
- A positional input whose format upstream loads but this route does not
  port yet (`.obj`, `.amf`, `.amf.xml` by full-filename suffix, `.3mf`, `.svg`, `.drc`, `.glb`, `.gltf`,
  `.fbx`, `.step`, `.stp`, `.oltp`, and the Apple-only set) is refused
  loudly as an Ares deferral naming the format — never dressed as the
  upstream unknown-format output, which upstream does not produce for
  these inputs.
- The Linux `result.json` is compared with its two wall-clock fields masked,
  as in the existing multi-input export tests. The `slice` subcommand route
  and the top-level `--export-stls` arm are unchanged.

## Loud refusals (deferred with their upstream lines)

- `--convert-unit` combined with zero or multiple STL inputs is refused.
  Upstream applies unit conversion as a transform
  (`OrcaSlicer.cpp:4961`); the conversion branch is single-file, so the
  combination is deferred rather than silently converting only the first
  input.
- `--export-stl` combined with `--export-stls` stays a clap conflict.
  Upstream runs both actions in argv order (`OrcaSlicer.cpp:6286-6412`);
  the combination is deferred (see `cli-export-stls-top-level.md`).

## Deferred behavior

- Top-level admission of the deferred formats above, including `.obj`
  (the core export route loads only STL and plain 3MF today) and mixed
  STL+3MF inputs on the singular arm (the `slice` route already merges
  them; top-level admission is separate).
- Default-placement export bytes without `--arrange 0 --orient 0`: upstream
  bakes import placement into the exported vertices
  (`OrcaSlicer.cpp:6272-6280`); Ares writes raw mesh vertices. This gap
  already affects the single-input top-level arm today and is not changed
  here.
- Transforms combined with the export action beyond `--arrange 0` /
  `--orient 0`.
