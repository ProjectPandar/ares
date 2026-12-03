# Whole-object mixed-filament gradient curves

Port the whole-object gradient sampling in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on Ares `b83fed0fa4faec6e9b34747b78a3d4083eac37a1`.

## Source and Rust boundaries

- `src/libslic3r/FilamentMixer.cpp:232–267` (`compute_pchip_default_tangents`) builds tangents from adjacent secants, zeros flat intervals, and rescales steep tangents. `:357–402` (`sample_gradient_curve`) returns the endpoint ratios outside the curve and evaluates the containing Hermite segment with finite incoming and outgoing overrides, clamping the result to `[0.10, 0.90]`. Port this evaluation under `gcode_emit/tool_ordering/mixed/gradient`, reusing parsed anchors from `crates/ares-core/src/options/mixed_gradient.rs::parse_curve`. Default tangents depend only on the anchors and can be computed once per curve.
- `src/libslic3r/GCode/ToolOrdering.cpp:2314–2342,2553–2579` selects a parsed curve over the linear range and samples it at the midpoint of each layer's position in the existing slot run. `:2651–2671` carries the curve into per-object run metadata; `src/libslic3r/GCode.cpp:7914–7932,8023–8040` samples that run for the whole-object entry's Z and height. Replace the empty-curve runtime gate for whole-object slots in `mixed.rs` and extend the existing `mixed/gradient.rs` run state to select either the curve or the linear range at those sampling points. Leave the empty-curve calculation, run membership, tool order, and final-run-layer collapse unchanged. The first layer still selects from the linear starting ratio (`ToolOrdering.cpp:2707–2725`).
- Per-part curves use separate `(object, volume)` run metadata (`ToolOrdering.cpp:2622–2648`) and a tagged-region filtered emission with volume-local collapse (`GCode.cpp:7950–8010`). Leave per-part admission, region tagging, and volume resolution unchanged in this slice. Validation and embedded cleanup, new input syntax, editor behavior, and additional tower, support, and paint interactions are outside the port.

## Public parity

Use the towerless, by-layer X1 Carbon whole-object project with a two-component mixed slot and nominal 0.20 mm layers. The only option change is slot 3's curve: `0,0.8|0.5,0.3|1,0.8` with automatic tangents, or `0,0.8,,0|0.5,0.3|1,0.8` with the outgoing tangent set to zero at the first anchor. Keep the original empty-curve project as the linear control.

At nominal Z 0.40 mm Native uses physical filaments 1 and 2, with outer-wall heights of `0.157918 / 0.0420816` for automatic tangents and `0.159877 / 0.0401232` for the override. Before the port Ares keeps logical filament 3 and emits whole 0.20 mm walls. Compare complete ordered G-code from the public API and CLI against both Native lanes with generator-only normalization. Require both curves to fail and the linear control to pass before the fix; afterward require all three to pass, preserve raw linear-control output, and check raw output at one and four cores.
