# Top-level `--export-stl` arranged `--allow-rotations` / `--align-to-y-axis`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:1545`: `need_arrange` initialises to `true`; non-BBL-3MF loading forces it
  again at `:1926`. With `need_arrange` set the models are arranged before any
  action runs (`:5343-5346`, `:5619` global-arrange branch).
- `:1597-1603`: `allow_rotations` is read from the `allow_rotations` config
  option; `align_to_y_axis` is `std::optional` — set only when the key was
  given on the command line.
- `:5964`: `arrange_cfg.allow_rotations = allow_rotations;`
- `:5978-5981`: only an explicit `--align-to-y-axis` overrides the default;
  otherwise `arrange_cfg.align_to_y_axis` is
  `printer_structure == PrinterStructure::psI3`.
- `:6398-6404` (`export_stl` action) then `CLI::export_models`
  (`OrcaSlicer.cpp:8332-8365`): per object `store_stl(path, model_object, true)`
  at `:8358` (`Format/STL.cpp:53`), which writes `model_object->mesh()`.

`ModelObject::mesh()` (`Model.cpp:1675`) merges, for every instance,
`raw_mesh()` transformed by the instance matrix
(`ModelInstance::transform_mesh`, `Model.cpp:3184`):
`instance_matrix * volume_matrix * centered_vertices`. The volume matrix of a
fresh STL import is the translation to the volume center, so the instance
rotation turns the raw (center-restored) vertices about the raw origin, and
the arranged translation is added after. `apply_arrange_result`
(`Model.hpp:1531`) writes exactly that Z rotation and XY offset into the
instance.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level singular arm
  only): drop only the `arrange_default && args.arrange.allow_rotations` and
  `arrange_default && args.arrange.align_to_y_axis.is_some()` refusals.
  Plural `--export-stls` and explicit `--arrange 0` keep today's raw route.
- `ares_core::export_stls_arranged` /
  `export_stls_arranged_with_unit_conversion` gain their rotation-bearing
  inputs as one coherent options tuple
  `(allow_rotations, align_to_y_axis)` beside the existing entries in
  `crates/ares-core/src/project/export_stl.rs`. The omitted-align `None`
  passes through unchanged, so the printer-structure default is decided by
  the core arrange exactly as upstream (`:5978-5981`).
- `arranged_instance_placements`
  (`crates/ares-core/src/project_slice/cli_stl.rs:198`) stops hardcoding
  `(false, None, false)`: it forwards the same tuple into
  `load_profile_slice`, which already routes it to `arrange_cli_stl`
  (`OrcaSlicer.cpp:5964`, `:5978-5981` in core terms). No second arrange is
  written. It returns the full column-major instance matrix instead of the
  translation alone, and `placed_instance` no longer refuses a rotated
  instance.
- The export mesh (`project/export_stl/geometry.rs`) bakes the linear part:
  each placed vertex is `linear * raw + translation` in double precision,
  cast once to binary32 at the end, mirroring `transform_mesh`
  (`Model.cpp:3184`): one path for every matrix, identity included, as
  upstream. Unit conversion composes
  first (volume scale at `Model.cpp:1991`), rotation second, as upstream.

## Included behavior

- Single-input top-level `--export-stl` with omitted/auto `--arrange` and
  `--allow-rotations` exports the rotated arranged placement,
  byte-compared against Native in both lanes (official and seeded):
  notched-90 fixture on the small 170x150 bed used by the slice-route
  rotation witness.
- `--align-to-y-axis` on a corexy printer (Bambu Lab X1C presets) turns the
  long box (120x20x10) to 20x120x10.
- Omitted `--align-to-y-axis` on an i3-structure printer (Creality Ender-3
  presets) takes the printer-structure default and turns the same long box
  to 20x120x10.
- Explicit `--arrange 0` controls keep today's raw routes byte-identical
  (existing controls unchanged).

## Fixtures

The notched prism is the tracked
`tests/parity/direct-stl-allow-rotations/notched-90.stl`. The long box is
generated in the test from explicit corners (0..120, 0..20, 0..10) in binary
STL form. Native outputs are produced at run time only; no Native bytes are
committed.

## Loud refusals (unchanged)

- Non-STL inputs on the arranged arm stay refused (extension dispatch
  unchanged).
- Plural `--export-stls` and multi-input `--convert-unit` stay refused.
- Forced `--arrange 1` and `--orient` on this arm stay refused, as today.

## Deferred behavior

- Non-STL inputs on the arranged arm (`.obj` evaluation etc.).
- Plural `--export-stls` rotation and multi-input unit conversion.
