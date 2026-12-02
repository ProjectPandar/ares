# H2C static Auto For Flush small enumeration

## OrcaSlicer boundary

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/libslic3r/FilamentGroup.cpp:955–976` collects sorted used filaments and
chooses enumeration only when `estimate_dedup_enum_count` is below 10,000.
The estimator (`215–243`) multiplies physical nozzle count once per used
filament, returning early if that product exceeds 10,000,000. Otherwise
it divides the product, using integer division, by the product of the
factorials of the equivalent nozzle counts. Nozzle equivalence depends on
volume type, whether the physical nozzle ID is zero, and the loaded
filament; in an empty inventory, every loaded-filament ID is `-1`.

`FilamentGroup.cpp:272–416` still enumerates the raw assignments in mask
order, deduplicates equivalent assignments and ranks the first occurrence
of each. `src/libslic3r/GCode/ToolOrdering.cpp:1838–1854` dispatches to the
solver and considers the legal master-preferred assignment first when
selecting against the loaded inventory. The master swap rules remain
`1682–1745`.

## Rust scope

Replace the two-used-filament restriction in
`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group`
with the source's small-enumeration predicate. Use the two-head static
physical nozzle counts and types that this module already expands, not
the logical extruder count or the number of configured filament slots.
Retain mask order, scoring, map publication and master preference. This
widens the existing bounded solver, not the surrounding tool ordering.

Assignments on the k-medoids side of the predicate remain unsupported.
Custom counts whose factorial divisor exceeds the source's signed integer
range are also ineligible for small enumeration. See the
[factorial overflow decision](ard-filament-group-factorial-overflow.md).
Loaded inventory, hybrid nozzles, plain TPU dispatch, dynamic grouping,
sequential whole-plate grouping and sequential incoming-tool priming are
outside this slice.

## Verification

On stock H2C 0.6 profiles with empty inventory, compare the full G-code
from Native, the public Core API and Ares CLI for three, four and eight
PLA slots used by synthetic cubes. Disable the prime tower and perimeter
avoidance for its approach. With seven Standard nozzles and eight used
slots, the raw count is 5,764,801 and the estimated count is 8,006; this
case must still enumerate. Run the comparisons with both reference
configurations and measure wall time for the eight-slot case.
