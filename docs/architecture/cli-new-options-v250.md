# OrcaSlicer v2.5.0 CLI strict, inspection, and ground options

This slice ports the six CLI options declared by OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) for strict inspection output and
lay-on-face grounding. Upstream paths below are relative to `src/`.

## Upstream boundary

- `libslic3r/PrintConfig.cpp:12831` declares `strict` (`coBool`) and
  `:12862,:12873` declare the `inspect_mesh` and `inspect_paint` (`coBool`)
  actions. `:13004,:13012,:13021` declare `ground_largest_face` (`coBool`),
  `ground_face_normal`, and `ground_face_point` (`coString`) transforms.
- `libslic3r/Config.cpp:265-286,1758-1782,1784-1917` maps the option keys to
  flags, aliases boolean spellings (`1/true/yes/on/enabled` and
  `0/false/no/off/disabled`, case-insensitive), treats a bare or empty boolean
  as true, retains first-occurrence action order and last scalar values, and
  registers a supplied option even when its decoded boolean is false.
- `OrcaSlicer.cpp:1389-1457` enforces the global `strict` + `no_check`
  rejection and the inspection-action admission rules before model loading:
  compatible action membership, first-occurrence incompatibility diagnostics,
  and the missing-input/`--load-assemble-list` guard.
- `OrcaSlicer.cpp:1714-1981,3950-4080` loads positional files, rejects a BBL
  family 3MF that is not first with `CLI_FILELIST_INVALID_ORDER`, and merges
  multiple loaded models in input order before transforms.
- `OrcaSlicer.cpp:8216-8217` resolves every positional input after argv parsing
  with `resolve_cli_input_path` (`libslic3r/utils.cpp:1577-1588`): empty values,
  supported open-protocol URLs, and absolute paths stay unchanged; other paths
  complete lexically against the invocation directory without canonicalizing.
- `OrcaSlicer.cpp:4909-5132` executes transforms in argv order. Grounding
  uses `sscanf("%lf,%lf,%lf%n")` parsing followed by exact end-of-string,
  finite-value, and `EPSILON` normal-length checks (`:5088-5105`), then
  selects faces per object instance through `LayOnFace` and records the
  point-miss invalid-parameter error (`:5118-5130`). The shared geometry and
  placement boundary is `libslic3r/LayOnFace.cpp:21-242` and
  `LayOnFace.hpp:18-49`.
- `OrcaSlicer.cpp:6341-6387` emits `--inspect-mesh` and `--inspect-paint`
  JSON after loading/transforms/default instances and returns success without
  the generic completion line. The JSON producers are
  `slic3r/Utils/MeshInspect.cpp:23-63` and `PaintCLI.cpp:137-208`.
- `OrcaSlicer.cpp:7057-7088,7141-7161` carries `strict_mode` into the result
  report and elevates non-critical slicing warnings under `--strict`.

## Rust destination

- `crates/ares-cli/src/args.rs`, `args/admission.rs`, `args/booleans.rs`, and
  `args/saved_transform.rs` own argv parsing, presence/first-occurrence order,
  global admission, strict-only routing, and ordered transform collection.
- `crates/ares-cli/src/main.rs` and `inspect_load.rs` dispatch admission before
  loading, route strict-only successful runs, and adapt the core loader to
  file/preset I/O, diagnostics, stdout, and result reports.
- `crates/ares-core/src/project_slice/inspect_project.rs` (re-exported from
  `crates/ares-core/src/lib.rs`) is the shared multi-input inspection loader:
  `CliInspectOptions` and `load_cli_inspect_project*` parse/merge positional
  models, compose loaded presets and overrides, apply ordered transforms
  (`project/domain/cli_transform.rs`), repair/orient/arrange, and ensure the
  bed using the existing plater loader. `project_slice/option_stl.rs` keeps
  the single/default-stl slicing helpers while sharing the existing core
  loader implementation.
- `crates/ares-cli/src/mesh_inspect.rs` and `paint_inspect.rs` remain thin
  terminal adapters around the existing core JSON producers
  (`paint_summary_json` and the mesh inspection value) and delegate input
  loading/transforms to the shared loader.
- `crates/ares-cli/src/direct_stl/ground.rs`, `direct_stl/inputs.rs`, and
  `direct_stl.rs` own the CLI ground-vector scanner, ordered application,
  point-miss/parse diagnostics, and direct/unsliced/saved route wiring.
  Lay-on-face planes, selection, and rotation continue to come from
  `crates/ares-core/src/plater/lay_on_face.rs` and
  `lay_on_face/ground.rs`.
- Strict-mode propagation and warning admission continue through the existing
  direct, saved-project, and export routes by reading the decoded
  `strict_enabled()` value.

## Included behavior

- Full parsing/presence semantics for the six options, including aliases,
  `=false`/empty values, bool-valued `ground_largest_face`, first-occurrence
  action ordering, and `strict`/`no_check` global precedence.
- Exact inspection admission diagnostics and success emission for positional
  inputs, including multi-STL, mixed-format inputs with the BBL 3MF ordering
  rule, saved presets/overrides, and transforms/arrangement before inspection.
- Ordered `scale`, rotations, unit conversion, and all three ground options on
  direct STL, saved-project, strict-only, and inspection routes, using the
  upstream ASCII comma/whitespace parsing and `1e-4` normal threshold.
- Point-miss and malformed-ground diagnostics on the diagnostic log channel
  with the upstream invalid-parameter report/exit shape, and `strict_mode`
  reporting across result files.
- Relative positional inputs resolve to invocation-directory absolute paths
  before loading and diagnostics, matching Native missing-input messages.
- Native-backed byte-equality verification in the official and seeded lanes.

## Deferred behavior

- GUI labels/tooltips/i18n and interactive Lay-on-Face behavior.
- Linux CLI status-callback notifications (`--pipe`) and other platform-only
  callback streams; admission compatibility is kept, while existing process
  reporting remains unchanged.
- Loading an actual `--load-assemble-list` manifest for inspection routes; the
  upstream missing-input/admission guard is ported, while assembly-list-driven
  inspection output remains deferred as in the sibling inspection slices.
- Unrelated action implementations and slicing/geometry policy outside the
  shared loader, transforms, and existing Lay-on-Face API. Existing Ares
  scaffolding is retained only as the temporary compatibility shell for those
  neighboring actions; the option admission, inspection loader, and ground
  scan above follow the cited upstream boundaries.
