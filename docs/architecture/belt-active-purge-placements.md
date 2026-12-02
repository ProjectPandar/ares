# Admit active belt purge across ordinary model placements

This extends the prism-plus-model route in [active belt purge](belt-active-purge.md).
The [lone-prism route](lone-belt-purge-prism.md) is unchanged.

## OrcaSlicer boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/BeltPurge.cpp:48–61` activates belt purge when enabled for a
non-spiral belt print with more than one configured filament and a marked
object. It does not require exactly one ordinary placement.
`BeltPurge.cpp:85–135` selects the tallest ordinary object with layers and
shifts every printable object's layer grid to that reference, including the
marked prism. `BeltPurge.cpp:146–183` aligns the grids before tool ordering,
then scans the ordered visits for an actual tool change.
`src/libslic3r/Print.cpp:2304–2309` still rejects more than one marked
placement when belt purge is enabled.

## Ares destination

`crates/ares-core/src/project_slice/belt.rs::admit` rejects the active
prism-plus-model route unless it contains exactly two placements and two
resolved objects. One marked prism and two ordinary placements already
produce the same complete G-code as Native if that count check is removed.
Replace the count restriction with the existing distinction between a lone
marked prism and a marked prism accompanied by ordinary placements. Apply
the existing material checks to the ordinary placements and keep the
multiple-marker validation before admission. Leave the lone marked model
with tool changes outside admission.

Reuse `project_slice/belt/active_purge.rs::align_active_purge_plans` and
`project_slice/gcode_emit/tool_ordering/belt_purge.rs::ToolOrdering::plan_belt_purge`
unchanged. Do not alter eligibility for support, brims, volumes, material
mixing, custom layer grids, or print sequence. Do not add another layer
alignment or purge implementation.

## Verification

Exercise a synthetic plate with two ordinary placements and one separately
marked purge prism. Use two logical filaments on one nozzle and confirm
actual tool changes and purge output without a classic tower. Run the
standard belt parity and stock IdeaFormer IR3 V2 configurations through
Native, the core API, and the CLI in both reference modes. Compare ordered
whole output with the existing generator normalization and no config mask.
Both fixtures must fail at active-purge admission before the change. A lone
marked model with two used role filaments must remain rejected without
G-code; the existing multiple-marker test must retain its Native diagnostic.

Run the paired belt suite and compare selected names and outcomes with the
base inventory. Existing cases must not be removed or regress.
