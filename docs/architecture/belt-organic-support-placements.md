# Organic support across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream paths are relative to `src/libslic3r/`.

`Support/TreeSupport.cpp:1901–1908` dispatches `smsTreeOrganic` to the three-dimensional organic tree generator, while `:2023–2040` retains build-plate support ownership and `:3665–3795` derives tree support geometry and hybrid-specific overhang handling. The Rust admission boundary is `crates/ares-core/src/project_slice/belt.rs::admit`, followed by the existing tree-support layer generation and schedule.

This slice admits automatic organic tree support for multiple by-layer belt placements with the existing single-tool and build-plate-only requirements. It preserves restrictions for model landings, manual support, raft, brim with support, multiple support tools, painted support regions, and sequential printing. Support geometry remains owned by each placement and uses the existing organic tree schedule.

The public CLI witness uses the synthetic two-copy belt project with `support_type=tree(auto)`, `support_style=organic`, and `support_on_build_plate_only=1`. Native organic tree support must appear before model extrusion, and complete Ares G-code must match in Official and Seeded reference modes.
