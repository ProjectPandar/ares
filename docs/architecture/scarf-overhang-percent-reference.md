# Resolve scarf speed against the capped overhang reference

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`GCode::_extrude` starts dynamic overhang estimation with the role's wall
speed, substitutes `filament_max_volumetric_speed / _mm3_per_mm` for an
automatic speed, and clamps to that quotient when the volumetric limit
is positive (`src/libslic3r/GCode.cpp:9696–9705`). For a sloped path, it
then clamps the resulting reference to
`scarf_joint_speed.get_abs_value(ref_speed)` (`:9706–9708`).
`FloatOrPercent::get_abs_value` uses that reference for percentages and
returns the configured value for absolute speeds (`src/libslic3r/Config.hpp:55`).
The estimator derives overhang speed sections from the resulting reference
(`GCode.cpp:9710–9764`, `GCode/ExtrusionProcessor.hpp:541–560`).

This is distinct from the initial extrusion speed selection. In that step,
`GCode::_extrude` resolves the scarf setting against the inner or outer
wall speed for the corresponding perimeter role (`GCode.cpp:9530–9544`).
A 50% scarf setting and an absolute 100 mm/s setting give the same initial
cap at a 200 mm/s wall speed, but different overhang reference caps when
the volumetric limit brings the reference below 200 mm/s.

## Rust destination and scope

On base `f13c30c2a0e3533dda9990893d9d47fa09c7cf1c`, `reference_speed` in
`crates/ares-core/src/project_slice/gcode_emit/motion/overhang.rs:123–145`
computes the effective-flow cap, then takes the minimum with `slope.speed`.
That already-resolved wall-speed cap comes from `scarf_speed` in the same
motion module's `scarf.rs:224–239`. It is a substitute for, not the same as,
resolving the configured scarf setting against the overhang reference.

In the overhang estimator only, resolve the region-effective
`MotionOptions::scarf.speed` after the existing volumetric cap and take the
minimum with the capped reference for a sloped path. Interpret a percent
relative to that reference and an absolute value as mm/s. Leave the
reference unchanged for an unsloped path. Keep the existing role selection,
automatic speed, effective-flow calculation, nominal extrusion speed, and
overhang tier interpolation. Do not change scarf admission, geometry,
extrusion amounts, the timing processor, or G-code formatting. No new
public interface or printer-specific branch.

## K1 witness and controls

Use the three unsliced projects derived from
`tests/parity/scarf-role-speed/k1-external.3mf`. They retain the external
scarf and 200 mm/s outer wall speed, set the filament volumetric limit to
8 mm³/s and the first two overhang speed tiers to 65%, and differ only in
`scarf_joint_speed`:

| Input | `scarf_joint_speed` | SHA-256 |
| --- | --- | --- |
| `percent-50.3mf` | `50%` | `e7288d1e5a61d544da6fee66d6429c24dcb75e2c258ede504c24c04a29be439a` |
| `absolute-100.3mf` | `100` mm/s | `170ef419e49520e84e21049f2c1e5ef8f57f1a584b0f725e85806039b6ea4938` |
| `percent-100.3mf` | `100%` | `44643734ecd5377beda00183328a935fd888f5a9a4d03de62707a0d2c34b396d` |

In both reference lanes, the 50% input first differs at line 562: Native
emits `G1 X89.006 Y107.498 F30000` where Ares emits `M73 P25 R6`. The first
differing motion command is at line 4365 on the Z5.2 layer, in a sloped
outer wall: Native emits `G1 F2100`, Ares `G1 F3900`, and both follow with
`G1 X130 Y114.79 Z5.144 E.02314`. Native changes that feedrate between 50%
and absolute 100 mm/s; Ares does not. The absolute 100 mm/s and 100%
controls already match Native in full in both lanes. The observed lines
locate the discrepancy; they are not substitutes for the Native comparison.

The X1C dome is out of scope. Its 50% variant differs in `M73` placement
without a matching feedrate or movement difference. Do not use it as a
regression case for this change or make any timing-specific correction.

## Verification

Register the K1 target and controls as public CLI cases in the existing
G-code regression group. Require the pinned Native and Ares CLI to slice
successfully in both Official and Seeded lanes. Verify that the Native
witness exercises a sloped outer wall feedrate change. Compare the entire
ordered G-code, including headers and `M73`, with only the canonical
slicer banner normalized. Do not commit Native output or assert private
estimator state.

Before the production change, run the committed tests in both lanes and
require the target to fail while the two controls pass. After the change,
require all three tests to pass in both lanes, no regressions in a paired
broader scarf/overhang run against the agreed base, and passing formatting,
Clippy, and WASM checks.
