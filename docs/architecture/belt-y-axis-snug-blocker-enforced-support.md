# Enforced support with painted Snug blockers on Y-axis belts

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) sets the lower-layer offset to zero for enforced support layers in `src/libslic3r/Support/SupportMaterial.cpp:1525–1535`. The detector subtracts projected blocker polygons from the overhangs and sharp tails at `SupportMaterial.cpp:1592–1597`. The Snug branch extracts support geometry at `SupportMaterial.cpp:923–936`. Painted facet projection uses the sliced object and volume transforms in `src/libslic3r/PrintObject.cpp:5494–5519`.

Extend `crates/ares-core/src/project_slice/belt/painted_support.rs::admits` to accept positive `enforce_support_layers` alongside blocker-only paint on a single Y-axis +45° placement with enabled Normal Auto Snug support. This slice covers one printable model volume, one configured and used filament, and a project without brim or raft. The existing Ares overhang detector and Snug generator handle the geometry.

## Verification

Slice the same cantilever with one and two enforced support layers and one underside blocker triangle. Compare the complete ordered saved-project CLI G-code against Native in both reference lanes. For each count, the corresponding unpainted input verifies that the blocker changes extrusion motion in both support roles while retaining them. The painted zero-count Snug and painted positive-count Grid projects provide adjacent controls. Before the admission change, the painted positive-count Snug projects produce Native G-code and fail at Ares belt support admission.
