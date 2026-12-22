# Fill exception to CLI exit mapping

## Rewrite boundary

Authority: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

| Upstream | Behavior | Rust destination |
| --- | --- | --- |
| `Fill.cpp:1068-1116` | locked-zag skin and skeleton flows call `Flow::new_from_config_width` with `skin_infill_line_width` then `skeleton_infill_line_width` for non-bridge surfaces | `project_slice/group_fills/params/locked.rs` |
| `Flow.cpp:136-151` | `new_from_config_width` auto-calculates only when `!width.percent && width.value <= 0`; otherwise it takes `get_abs_value(nozzle_diameter)` and calls `rounded_rectangle_extrusion_spacing` | `perimeters/flow.rs::build_nonbridging_flow`; `perimeters/flow/fill.rs::build_role_flow` for `frTopSolidInfill` auto width (`Flow.cpp:27-42`) |
| `Flow.cpp:207-213`, `:20-21` | `spacing <= 0` throws `FlowErrorNegativeSpacing` with `"Flow::spacing() produced negative spacing. Did you set some extrusion width too small?"` | `perimeters/flow/spacing.rs::rounded_spacing` |
| `Flow.cpp:154-171`, `Flow.hpp:29-40` | non-bridge `with_spacing` throws `Slic3r::InvalidArgument` when the adjusted width is below height, with `"Invalid spacing supplied to Flow::with_spacing(), check your layer height and extrusion width."` | `perimeters/flow/spacing.rs::with_spacing` |
| `PrintRegion.cpp:33-62` | first layer uses `initial_layer_line_width` only when its raw value is positive; otherwise the role width is used, and a raw zero role width falls back to `line_width` before `new_from_config_width` | `perimeters/flow.rs::select_width` |
| `OrcaSlicer.cpp:7280-7285` | the slice loop catches `std::exception`: logs plain `found slicing or export error for partplate N`, writes `ex.what()` to stderr, records `CLI_SLICING_ERROR`, and exits | `failure/mapping.rs`, `failure/slicing.rs`, `diagnostics.rs` |
| `OrcaSlicer.cpp:535-586`, `Utils.hpp:92`, `:193-243` | `record_exit_reson` writes `return_code:-100`, generic `"Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading."`, active plate index, and `sliced_info` layer height, wall loops, and sparse density; `flush_and_exit(-100)` returns POSIX 156 | `failure/mapping.rs`, `failure/slicing.rs`, `failure/report.rs`, `result_json.rs` |

## Included

- Percent-zero width is not auto: `FloatOrPercent::Percent(0)` resolves to zero
  width, so `Flow::new_from_config_width` reaches
  `rounded_rectangle_extrusion_spacing` and throws `FlowErrorNegativeSpacing`.
  Only non-percent `Float(value <= 0)` uses the role auto width. This applies
  to locked-zag skin/skeleton widths and to standard role widths reached
  through `PrintRegion::flow`.
- Both Flow spacing exceptions, carried by
  `SliceError::FlowSpacing(FlowSpacingError::NegativeSpacing | InvalidSpacing)`
  with unchanged `Display` text, map to the `-100` family: stderr is the
  exception text plus one newline, `result.json`
  uses the generic `CLI_SLICING_ERROR` string, and `return_code` is `-100`
  (POSIX exit 156). The diagnostic log records the plain per-plate exception
  line from `OrcaSlicer.cpp:7280-7281`.
- Direct selected-plate failures populate `plate_index`, `layer_height`,
  `wall_loops`, and `sparse_infill_density` from the `SlicedPlate` report
  filled by `ReportConfig`; all-plates and STL routes keep using their
  existing `with_plate_batch` / `with_stl_reports` metadata population.
- The `with_spacing` text carries the v2.5.0 trailing period from
  `Flow.cpp:167`.

## Deferred

- Unrelated `SliceError::InvalidInput` producers (config, placement, plugin,
  export, and project-feature refusals) keep their existing `Legacy` mapping.
- `FlowErrorNegativeFlow`, `FlowErrorMissingVariable`,
  `new_from_config_width(height <= 0)`, validation preflight ordering, and
  other Fill algorithm parity are unchanged.

## Witness

Tracked `tests/parity/sparse-pattern-solid-anchor/mk4-lockedzag.3mf`
(SHA256 `771fdc9fd6de5a094f1b2476b8e27e61e968efaeaa03de8a2ae471e4b7f7f39e`),
sliced with `--slice 1 --outputdir out --skin-infill-line-width 0%
--skeleton-infill-line-width 0% --sparse-infill-density 40%`:

- Native exits 156 with stdout `run found error, return -100, exit...`,
  stderr `Flow::spacing() produced negative spacing. Did you set some extrusion width too small?`,
  `out/result.json` with `return_code:-100`, generic error string, plate 1,
  `layer_height:0.20000000298023224`, `wall_loops:3`,
  `sparse_infill_density:40.0`, and `00000.log` with
  `found slicing or export error for partplate 1`.
- Ares must match the exit, stdout, stderr, log, inventory, and complete
  `result.json` after wall-clock normalization.
