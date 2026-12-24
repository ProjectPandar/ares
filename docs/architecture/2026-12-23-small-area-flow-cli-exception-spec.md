# Small-area flow compensation model CLI exception spec

## Owning upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `GCode.cpp:2548-2549,3578-3579`: `GCode::do_export` constructs one
  `SmallAreaInfillFlowCompensator` only when
  `small_area_infill_flow_compensation` is enabled and the configured
  `small_area_infill_flow_compensation_model` vector is non-empty.
- `GCode/SmallAreaInfillFlowCompensator.cpp:39-95`: parses the vector with
  C++ stream `getline(',')` and `std::stod`, validates the collected points,
  builds `PchipInterpolatorHelper`, logs and rethrows every exception.
- `GCode/PchipInterpolatorHelper.cpp:30-34`: rejects fewer than two points
  with `"Input vectors must have the same size and contain at least two points."`.
- `OrcaSlicer.cpp:7280-7285`, `Utils.hpp:92`, and
  `OrcaSlicer.cpp:535-586`: an uncaught slicing/export exception writes
  `ex.what() + "\n"` to stderr, records `CLI_SLICING_ERROR` (`-100`, POSIX
  `256 - 100 = 156`), writes the generic error string with applied-plate
  metadata, and exits 156.

## Native observable behavior

The vector is read in order before any length/factor check. For each line:

- Empty lines and entries whose first comma field is empty after trimming
  are skipped (`" ,bad"` is skipped even though the remainder is invalid).
- A line without a comma still parses its first field with `std::stod`
  (`"bad"` is a parse error; `"5"` parses and is then skipped because there
  is no second field).
- The second field is parsed with `std::stod`; fields after the second
  comma are ignored; a trailing empty second field (`"5,"`) is skipped as
  missing, while `"5, "` calls `std::stod(" ")` and is a parse error.
- `std::stod` accepts a numeric prefix (`"5abc"` -> 5), decimal or hex
  floats, `inf`/`infinity`, and `nan`; overflow and underflow to zero throw
  out-of-range. A parse failure message includes the original line and an
  embedded `\n`, so CLI stderr ends with two newlines.

Validation runs only after every line is read, in this order:

1. First extrusion length must be 0 (`nearly_equal`, adjacent doubles).
2. Each later extrusion length must not be 0 and must be greater than the
   previous length.
3. Flow compensation factors must strictly increase.
4. Final factor must be 1.0 (`nearly_equal`).
5. `PchipInterpolatorHelper` requires at least two points.

Witnesses (Native official lane, `stock-control.3mf` with mode enabled,
`--debug 0 --slice 1 --outputdir out`):

| Model value | Native stderr |
| --- | --- |
| `["0,0"]`, `["0,0","5,0.5","20,0.9"]` | Final compensation factor ... must be 1.0 |
| `["0,0","bad"]`, `["bad"]`, `["1,0","bad"]` | Error parsing data point ...: bad (two newlines) |
| `["1,0","5,1"]` | First extrusion length ... must be 0 |
| `["0,0","0,0.5","10,1"]` | Only the first extrusion length ... can be 0 |
| `["0,0","5,0.5","5,0.6","10,1"]` | Extrusion lengths for subsequent points must be increasing |
| `["0,0","5,0.5","10,0.4","20,1"]` | Flow compensation factors must strictly increase with extrusion length |
| `["0,1"]`, `[""]`, `["5"]` | Input vectors must have the same size and contain at least two points. |
| `["0,0","5abc,1"]`, `["0,0","0x1p2,1"]`, `[" ,bad","0,0","5,1"]` | success, rc 0 |
| `["1e999,1"]`, `["0,0","1e-999,1"]` | parse error with the original line (overflow/underflow) |
| option disabled with `["bad"]`, or `--slice 9` before emission | option disabled slices normally; earlier plate error (`-2`) wins |

Failure result metadata: `return_code:-100`, generic
`"Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading."`,
active `plate_index` (1 for stock control), `layer_height:0.20000000298023224`
(f32 widened), `wall_loops:2`, `sparse_infill_density:15.0`; only
`out/result.json` remains (no G-code or temporary export file). The same
failure on the two-plate fixture leaves only `out/result.json` and plate 1
metadata.

## Ares destination

`crates/ares-core/src/extrusions/small_area.rs` ports the upstream parse
loop, `nearly_equal`, validation order/messages, PCHIP point-count error,
and `std::stod`-compatible parsing. `project_slice/gcode_emit/small_area.rs`
maps the typed `SmallAreaFlowError` into the existing
`SliceError::Slicing { message, plate_index, layer_height, wall_loops, sparse_infill_density }`,
which already carries the applied settings from the traversal and maps
once through `failure/mapping.rs` to `-100`, stderr `message + "\n"`, and
complete result metadata. No new error variant or mapping arm is needed.

A Nan length on a later point reaches `std::sort` over a non-strict-weak
order in Native (`SmallAreaInfillFlowCompensator` construction); see
[the ARD](ard-cli-small-area-flow-nonfinite.md). Ares refuses that case
with a typed `-100` error instead of porting the undefined output.

## Included and deferred

Included: all seven Native validation witnesses, parser edge order,
numeric-prefix/hex/inf/nan parsing, overflow/underflow, option-disabled
success, earlier-error precedence, two-plate failure inventory, complete
result.json/exit/stderr parity, and valid control behavior.

Deferred: unrelated SAF/PCHIP interpolation changes, Flow spacing errors,
PressureEqualizer (W5), and invalid thumbnails (adjacent W6 chain).
