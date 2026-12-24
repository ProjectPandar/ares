# ARD: Non-finite small-area flow interpolation input

## Decision

Ares ports `SmallAreaInfillFlowCompensator.cpp:39-95` validation and
`PchipInterpolatorHelper.cpp:30-34` point-count refusal, but does not port
the undefined behavior caused by a NaN extrusion length reaching
`PchipInterpolatorHelper::sortData()`.

## Context

Native constructs `PchipInterpolatorHelper` after validation. Validation
uses `nearly_equal` and relational comparisons without a NaN check, so a
later length parsed as `nan` passes the length/factor checks. `sortData()`
then sorts `std::vector<std::pair<double, double>>` by default pair
comparison. NaN is not comparable; the comparator is not a strict weak
ordering and `std::sort` behavior is undefined. On the official v2.5.0
witness (`["0,0","nan,1"]`), Native happens to exit 0 and emit G-code, but
the ordering and resulting interpolator coefficients depend on the
standard-library sort implementation and are not a portable contract.

## Ares behavior

- `parse_stod` accepts `nan`/`inf` like `std::stod`, so parsing and the
  ordered validation messages match Native for all non-UB inputs.
- After validation succeeds, `extrusions/small_area.rs::parse_points`
  returns typed `SmallAreaFlowError::NonFiniteLength` when a collected
  extrusion length is NaN.
- `project_slice/gcode_emit/small_area.rs` maps it through the existing
  `SliceError::Slicing` with the traversal's applied plate metadata and a
  deterministic message:
  `Small Area Flow Compensation: Non-finite extrusion length cannot be interpolated deterministically`.
  CLI mapping therefore produces `-100` / POSIX 156, one stderr newline,
  and the complete result JSON with plate metadata. No output G-code is
  retained.
- NaN elsewhere in validation (for example `["nan,1"]` first length) still
  produces the upstream validation message before reaching this refusal.
  Non-finite factors remain accepted because they do not participate in the
  x-coordinate sort ordering.

## Consequence

For the `["0,0","nan,1"]` witness, Native rc 0 and Ares rc 156 intentionally
diverge; the divergence is confined to inputs that trigger C++ sort UB and
is recorded with a Native-backed test and the exact deterministic Ares
message. All other SAF witnesses remain byte/exit/result parity.
