# Degenerate printable area and negative skirt-height validation

## Boundary and authority

Authority: OrcaSlicer v2.5.0 `40ecc66f7`.

Two domain edges where Native has a defined result and Ares aborts. Neither is
UB-derived: both follow deterministic upstream classification or validation
code.

### 1. Fewer than three printable-area points

Upstream:

- `src/libslic3r/BuildVolume.cpp:41-89`: bed classification. Rectangle
  requires `>= 4` points with matching area; the circle branch requires `> 3`
  points; the convex/custom branch requires `>= 3` points (`:77-80`). Fewer
  than three points leaves `m_type` at its initial `BuildVolume_Type::Invalid`
  (`BuildVolume.hpp:148`). `bounding_volume2d()` is the xy extent of the
  printable area (`BuildVolume.hpp:83`, filled from `get_extents(printable_area)`
  in `BuildVolume.cpp:30-32`).
- `src/libslic3r/Model.cpp:3973-4032`
  `ModelInstance::calc_print_volume_state`: per model-part volume it computes
  the transformed hull bounding box `bbox2d` and first checks
  `!build_volume.bounding_volume2d().inflated(BuildVolume::SceneEpsilon).overlap(bbox2d)`
  (`:3996-3997`); disjoint boxes set `ObjectState::Outside` before the type
  switch. When the boxes overlap, the switch sends Rectangle to
  `volume_state_bbox` and the other types to `object_state`, whose `Invalid`
  default returns `ObjectState::Inside` (`BuildVolume.cpp:423-425`).
  `BoundingBox.hpp:58-61` overlap is inclusive; `BoundingBox.cpp:209-213`
  offset expands min by `-delta` and max by `+delta`.
- `src/OrcaSlicer.cpp:6558-6573`: a zero inside-instance count logs
  `plate N: Nothing to be sliced, Either the print is empty or no object is
  fully inside the print volume before apply.`, records the `-50` result and
  exits 206. `OrcaSlicer.cpp:4418-4424` logs the bed-size reduction line
  earlier when the new extents are smaller.

Measured Native result for `--printable-area 0x0` on the stock mk4 save: exit
206, stdout `run found error, return -50, exit...`, empty stderr, only
`00000.log` (the reduction line followed by the nothing-to-slice line), no
`out/` directory and no `result.json`.

Ares boundary: `PrintVolume::at`
(`project_slice/state/print_volume.rs:79-120`) has no `< 3` classification. A
single point runs through `convex_hull` and satisfies
`hull.len() == area.len()`, becoming `BedShape::Convex` with a one-vertex hull.
`point_in_convex` (`project_slice/state/print_volume/convex.rs:54-60`) loops
over one edge whose cross product is always zero, so every object vertex is
accepted as inside. `calc_print_volume_state` (`print_volume.rs:334-380`) has
no bounding-box overlap precheck, so the instance state is `Inside`, the
pre-apply empty-volume check in `project_slice/state.rs:242-254` does not fire,
and brim clipping later indexes an empty polygon
(`project_slice/gcode_emit/brim/bed_area.rs:154` `clip_plate` `swap_remove`).

Rule: classify a printable area with fewer than three points as
`BedShape::Invalid` and keep the bed's translated bounding box. For the
Invalid case only, port the `Model.cpp:3996-3997` overlap precheck: transform
the volume vertices, build their xy bounding box, and when that box does not
overlap the bed bounding box inflated by `SCENE_EPSILON`
(`print_volume.rs:17`), return `ObjectState::Outside`; when they do overlap,
report `Inside` like Native's Invalid branch. Leave the existing classification
and containment path for three or more points unchanged (rectangle, circle,
convex, unported). Do not clamp the area, do not alter brim clipping, and do not
bypass the pre-apply empty-volume check.

Two-point areas such as `0x0,10x0` and `-5x-5,0x0` already produce Outside
through the two-vertex hull; they move to the Invalid plus overlap path and
keep the same Native log/output result. Four-point degenerate beds such as
`0x0,10x0,10x10,0x10` remain on the rectangle path. Three-point convex beds
such as `-100x-100,400x-100,-100x400` remain on the convex path. Valid 3+
point beds keep their existing behavior.

Failure model: panic in brim clipping, wrong containment fallback (for example
classifying a short area as Inside regardless of overlap, or changing valid 3+
bed containment), missing the nothing-to-slice log/stdout/exit channel, or
creating output files.

### 2. Negative `skirt_height`

Upstream:

- `src/libslic3r/PrintConfig.cpp:6744-6750`: `skirt_height` is `coInt` with
  maximum `10000` and no minimum, so `-1` passes option deserialization; the
  generic range loop (`PrintConfig.cpp:12619-12663`) does not reject it.
- `src/libslic3r/PrintConfig.cpp:12415` `validate(const FullPrintConfig &cfg,
  bool under_cli)` checks `if (cfg.skirt_height < 0)` at `:12519-12521` and
  records `skirt_height: invalid value <int>` from `std::to_string`. CLI setup
  validation wraps the map as `Params in command line error: \n<key>: <msg>\nsetup
  params error` and exits 254 (`OrcaSlicer.cpp:8230-8248`).

Measured Native result for `--skirt-height -1` on the stock mk4 save: exit 254,
empty stdout, stderr `Params in command line error: \nskirt_height: invalid
value -1\nsetup params error\n`, no files. The existing maximum check for
`--skirt-height 10001` (`skirt_height: 10001 not in range [-3.40282e+38, 10000]`)
is unchanged.

Ares boundary: `SliceOptions::validate_skirt_and_bridge_flow_options`
(`options/validation/flow.rs:9-22`) already records `skirt_height < 0` as
`invalid value <int>`, but only the loaded-options path runs it. The CLI setup
path `ConfigOverrides::validate_cli_config` (`options/overrides.rs:124-168`)
checks threshold keys (`options/overrides/cli.rs:16-52`), enums, spiral
options, metadata ranges and mixed options; `skirt_height` has no metadata
minimum, so `-1` produces no error and slicing reaches
`gcode_emit/spiral_vase.rs:66-67`, where
`usize::try_from(print.skirt_height.0)` panics with `TryFromIntError(NegOverflow)`.

Rule: add the `skirt_height < 0` check to the CLI setup validation path,
producing the exact integer `invalid value -1` message through the existing CLI
error wrapper (exit 254). Keep the metadata range check unchanged (the
over-maximum message stays as-is), keep the loaded-options check, and do not
clamp or silence the conversion in spiral-vase code.

Failure model: panic, wrong message formatting (for example a six-decimal float
or range text), wrong exit code or stdout/stderr channel, or changed
maximum/non-negative behavior.

## Fixture and public CLI coverage

Fixtures are the stock mk4 project
`tests/parity/adaptive-cubic-bodies/mk4-stock.3mf`, resaved in-test by Native
`--export-3mf saved.3mf <stock>`. Both engines run the identical argv
`--slice 1 --outputdir out <option argv> saved.3mf` in a fresh working
directory.

Cases (live Native comparison, no hardcoded Native output):

- `--printable-area 0x0`: exit 206, same stdout/stderr, same cwd inventory
  (`00000.log` only), same log text, no output files.
- `--printable-area 0x0,10x0`,
  `--printable-area 0x0,10x0,10x10,0x10`,
  `--printable-area -5x-5,0x0`, and
  `--printable-area -100x-100,400x-100,-100x400`: same 206 comparison of exit
  status, stdout/stderr, inventory and log files.
- `--skirt-height -1`: exit 254, same stdout/stderr, empty cwd inventory.
- `--skirt-height 10001`: same 254 comparison.
- `--skirt-height 2`: exit 0 with whole G-code normalized only by the generator
  banner, plus result.json, stdout/stderr, inventory and log files compared.

The tests live in a nested module under the existing
`crates/ares-cli/tests/orca_parity/cli_slice_plates.rs` child module (the root
`orca_parity.rs` stays frozen), reusing the CLI invocation and result
comparison helpers.
