# Snug support across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream paths are relative to `src/libslic3r/`.

`Support/SupportMaterial.cpp:416–451` owns support generation for normal support, and `:697–806,923–934,1185–1200` dispatches the `smsSnug` style and its morphological closing. `PrintObject.cpp:5139–5164` retains the support style in the object support preparation. The Rust admission boundary is `crates/ares-core/src/project_slice/belt.rs::automatic_support`, followed by the existing support layer generation and schedule.

This slice admits normal automatic snug support for multiple by-layer belt placements when the existing belt support floor and model-volume conditions hold. It keeps raft, enforced-layer, tree-style, brim-with-support, multi-tool, painted support regions, and sequential-print restrictions in their existing gates. Support geometry remains owned by each placement and uses the existing support layer and tool-ordering paths.

The public CLI witness uses the synthetic cantilever support mesh on two copies across the belt with `support_type=normal(auto)` and `support_style=snug`. Native support and interface extrusions must appear before model extrusion, and complete Ares G-code must match in Official and Seeded reference modes.
