# Premise: belt By-object printing with spiral mode enabled

## Scope

A belt plate with two distinct model objects may use By-object sequencing while
`spiral_mode` is enabled. The admission boundary is the sequential belt
predicate in `crates/ares-core/src/project_slice/belt/sequential_admission.rs`.

This premise covers spiral mode by itself. Generated support and spiral mode are
separate premises. Native rejects the combined support case, so this change does
not alter support admission or support generation.

The witness uses the existing two-object belt placement fixture with
`print_sequence = by object`, `spiral_mode = 1`, support disabled, no brim, one
used filament, no purge objects, and no custom layer G-code. The two objects
remain spatially separated for sequential clearance.

## Native behavior

The source boundary is OrcaSlicer v2.5.0 source, pinned to revision
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`GCode.cpp:3506–3531` accounts for object-local layer heights under
`PrintSequence::ByObject`, while `GCode.cpp:3614–3648` prepares object order
and sequential tool state. These paths remain available when spiral mode is
enabled.

`Print.cpp:1334–1341` applies a spiral-vase restriction to multi-copy By-layer
printing. That restriction does not reject the two-object By-object witness.

## Evidence

Native official runs before seeded Native. Both lanes accept the witness with
exit status `0` and emit G-code. The official and seeded ordered G-code streams
match after removing only the generated timestamp line. The official and seeded
streams each contain 87 object markers and 5 spiral references.

At the accepted support baseline `573f95c461`, Ares rejects the witness with
`UnsupportedProjectFeature("belt_printer: instances")` because the belt
sequential admission predicate still rejects spiral mode.

## Implementation boundary

Remove only the spiral-mode rejection from
`crates/ares-core/src/project_slice/belt/sequential_admission.rs`. Preserve the
used-material, marked-purge, custom-layer-G-code, and support predicates, along
with all other belt and sequential behavior.

At each sequential object boundary, reset the cooling parser position to the
writer position even when the next object keeps the same filament. Native calls
`CoolingBuffer::reset` for every object in the By-object loop before processing
that object's layers. This reset is required for the complete G-code parity
witness because otherwise the second object's first spiral body layer inherits
the previous object's position and receives a different cooling slowdown.

Do not change spiral generation, support internals, brim internals, or belt
support and brim internals. The complete ordered G-code comparison must pass
before this premise is accepted.
