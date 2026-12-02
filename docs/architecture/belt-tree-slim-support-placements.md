# TreeSlim support across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream paths are relative to `src/libslic3r/`.

`Support/TreeSupport.cpp:687–694` derives the slim tree mode from `support_style`, and `:1909–1921` stores the slim tree state while generating tree layers. `:2872–2880` applies the slim-specific movement limit during tree support construction. The Rust admission boundary is `crates/ares-core/src/project_slice/belt.rs::admit`, followed by the existing tree-support layer generation and schedule.

This slice admits automatic TreeSlim support for multiple by-layer belt placements with the existing single-tool requirement. The existing automatic-support gate permits TreeSlim with model support ownership, while raft, manual support, brim with support, multiple support tools, painted support regions, and sequential printing remain restricted. Support geometry remains owned by each placement and uses the existing slim tree schedule.

The public CLI witness uses the synthetic two-copy belt project with `support_type=tree(auto)`, `support_style=tree_slim`, and `support_on_build_plate_only=1`. Native slim tree base support must appear before model extrusion, and complete Ares G-code must match in Official and Seeded reference modes.
