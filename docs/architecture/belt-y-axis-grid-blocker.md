# Painted Grid support blockers on Y-axis belt printers

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects painted blocker facets and projects them through the sliced object and volume transforms in `src/libslic3r/PrintObject.cpp:5494–5519`. `src/libslic3r/Support/SupportMaterial.cpp:1404–1417` collects the projected facets in the per-layer support annotations. The Grid support detector subtracts the blocker polygons from support contacts at `SupportMaterial.cpp:1589–1597`. The projection uses the sliced frame for either belt rotation axis.

Ares already projects painted blockers into the normal support detector. `crates/ares-core/src/project_slice/belt/painted_support.rs::admits` limits that path to X-axis rotation. Extend this admission to one placement with Y-axis rotation at positive 45°, enabled Normal Auto Grid support, one model volume, one configured and used filament, and blocker-only paint. The existing projection and normal support generator own the geometry.

The scope defers enforcer and mixed paint, other support modes, additional placements or filaments, and combinations with brim, raft, enforced layers or support annotation volumes.

## Verification

Slice a synthetic cantilever with one underside blocker triangle using the saved-project CLI. Compare the complete ordered G-code against Native in the official and seeded lanes with the existing comparator. Check that the blocker reduces both Native base and interface extrusion moves while retaining support. Use the same unpainted Y-axis project and the corresponding painted X-axis project as whole-output controls. The current admission rejects the painted Y-axis input after Native produces G-code. The controls pass.
