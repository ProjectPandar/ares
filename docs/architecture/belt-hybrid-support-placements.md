# Hybrid support across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream paths are relative to `src/libslic3r/`.

`Support/TreeSupport.cpp:1901–1955` dispatches automatic tree support styles, and `:2532–2540` retains the hybrid belt-floor base-layer path. `Support/TreeSupport.cpp:3784–3795` selects hybrid support for large overhangs. The Rust admission boundary is `crates/ares-core/src/project_slice/belt.rs::automatic_support`, followed by the existing tree-support layer generation and schedule.

This slice admits automatic tree hybrid support for multiple by-layer belt placements when support is restricted to the build plate. It preserves the existing restrictions for model landings, manual support, raft, brim with support, multiple support tools, painted support regions, and sequential printing. Support geometry remains owned by each placement and uses the existing tree layer schedule.

The public CLI witness uses the synthetic two-copy belt project with `support_type=tree(auto)`, `support_style=tree_hybrid`, and `support_on_build_plate_only=1`. Native tree support extrusion must appear before model extrusion, and complete Ares G-code must match in Official and Seeded reference modes.
