# Concentric bottom surface fill order

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects the
surface fill order in `src/libslic3r/Fill/Fill.cpp:1010–1014`. For full-density
Concentric fill, `Fill/FillConcentric.cpp:156–194` stably sorts Arachne lines by
ascending inset depth for inward order and descending depth for outward order.
Each offset domain starts its nearest-point selection at the origin. After
clipping, forced orders keep the resulting sequence. Default order uses the
shortest-traverse pass. `Fill/FillBase.cpp:202–222` preserves forced collection
order and marks the converted paths non-reversible.

The Rust entry is `crates/ares-core/src/project_slice/fill_entities/concentric.rs`
`append_configured`, with the Arachne generation and finalization steps in
`concentric/generate.rs` and `concentric/finalize.rs`. Use the projected order
through those steps, then preserve it in the existing fixed-order collection.
The scope is the full-density Concentric route, with bottom surface behavior
verified through the public slice API and CLI.

Use the same 10 mm cube project for both settings of `bottom_surface_fill_order`.
Measure the first bottom extrusion segment in Native G-code. The default order
starts on a short inner ring and inward order starts on the outer ring. Compare
the complete G-code from each setting with Native.
