# Adaptive Infill Lobe Midpoint Division (`AdaptiveInfillField.cpp:330-338`)

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Fill/AdaptiveInfillField.cpp:330-338` (`AdaptiveInfillField::AdaptiveInfillField`): after clustering tied peaks of a body, computes the midpoint with direct componentwise division `middle /= double(tied.size())`, then selects the earliest tied peak minimizing `(position(i) - middle).squaredNorm()` under strict `<`.
- When `tied.size()` is not a power of two (e.g., `936` on `compound.stl`) and the exact midpoint lies equidistant between two grid-aligned peaks (`Y = 11.0` and `Y = 11.5`, exact midpoint `11.25`), direct IEEE-754 division yields the exact representable midpoint `11.25` and keeps the earlier peak (`Y = 11.0`), whereas multiplying by the rounded reciprocal `1.0 / 936.0` introduces +1 ULP (`11.250000000000002`), flipping the strict `<` tie-break to `Y = 11.5` and shifting the lobe center by one grid cell (`0.5 mm`).

## Rust Destination Boundary

- `crates/ares-core/src/fill/adaptive_infill_field/build.rs` (`lobe_from_tied`, lines 247-268): replace `let inv = 1.0 / tied.len() as f64; middle = [middle[0] * inv, middle[1] * inv, middle[2] * inv];` with direct componentwise division `let count = tied.len() as f64; middle = [middle[0] / count, middle[1] / count, middle[2] / count];`.

## Included vs Deferred

- Included: exact division parity with `AdaptiveInfillField.cpp:334` for 3D and 2D lobe midpoint tie-breaking (`lobes`, `distance_warp`, `normal_x/y/z`).
- Deferred: none; all other `AdaptiveInfillField` build, reach, and query paths already match upstream arithmetic.
