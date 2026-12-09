# Per-part mixed-filament gradient curves

Port the tagged-volume curve admission in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on the whole-object curve runtime at `91f61bc39a2abc9fe9ca7739650e583326310db6`.

## Source and Rust boundaries

- `src/libslic3r/PrintApply.cpp:2060–2079` enables an existing per-part gradient slot from its mixed, gradient, per-part, and two-component settings without checking whether a curve is present. Remove the empty-curve restriction in `crates/ares-core/src/project/region_graph/gradient.rs::enabled_slots`; keep the existing role tally, volume qualification, and `gradient_volume_id` tags.
- `src/libslic3r/GCode/ToolOrdering.cpp:910–943,2461–2481` collects each tagged volume's active layers and segments its runs. `:2622–2648` attaches the parsed curve and local run position to `per_volume_gradient`. In `project_slice/gcode_emit/tool_ordering/mixed.rs`, admit a parsed curve on the existing per-part route. `mixed/volumes.rs::VolumeRuns::sublayers` already samples `Gradient::ratio` at the local run midpoint, so reuse the sampler and volume runs rather than adding another planner.
- `src/libslic3r/GCode.cpp:7945–8010` collects `tagged_volumes_present`, looks up the local `per_volume_gradient` entry, and emits that region's height and Z. At a tagged volume's final run layer, the lower-ID dominant component can print it as one full-height pass while another volume still splits. Keep the existing volume-local collapse and filtered emission, as well as the untagged object route. The existing tower and sequence restrictions, parsing and invalid diagnostics, and new geometry or emission interactions are outside this slice.

## Public parity and defined inputs

Use the same towerless, by-layer X1 Carbon object with 3 mm and 6 mm parts for all four cases. Cross the slot 3 per-part flag with empty curve or `0,0.8|0.5,0.3|1,0.8`. With both options enabled, Native's T0/T1 outer-wall heights at nominal Z 0.40 mm are `0.152383 / 0.0476166` on the short part and `0.156437 / 0.0435631` on the tall part. At Z 3.00 mm the short part alone collapses to a `0.20` mm T0 pass, and the tall part still splits at `0.0609184 / 0.139082` mm. The object-wide curve control splits both parts at those tall-part heights. Require complete ordered Native/API/CLI comparison with generator-only normalization: only the per-part curve must fail before the fix; all four must match after it.

The fixtures use finite `0.5,0.5` component weights summing to one, so parsing cannot produce the positive-infinity normalization fault in `FilamentMixer.cpp:413–428`. Sublayer mode bypasses the snap at `ToolOrdering.cpp:2242,2303–2309`. Layer zero uses the finite gradient start `0.85` (`:2314–2339,2717–2720`) rather than the ordinary ratio accumulator at `:2722–2723`; later layers take the sublayer branch (`:2543–2544`). Nonfinite weights and the resulting invalid integer conversions are not ported.
