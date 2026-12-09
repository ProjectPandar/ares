# Painted Snug support blockers on Y-axis belt printers

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects painted facets through the sliced object and volume transforms in `src/libslic3r/PrintObject.cpp:5494–5519`. In `src/libslic3r/Support/SupportMaterial.cpp:1404–1417`, the detector collects the projected blockers as layer annotations. It subtracts them from the overhangs and sharp tails at `SupportMaterial.cpp:1592–1597` before the Snug branch extracts support geometry at `SupportMaterial.cpp:923–936`.

Ares already uses this detector for X-axis Auto Snug with painted blockers. Extend `crates/ares-core/src/project_slice/belt/painted_support.rs::admits` to admit blocker-only paint for a single Y-axis +45° placement with enabled Normal Auto Snug support, one printable model volume, one configured and used filament, zero enforced layers, and no brim or raft. Manual support, enforcer and mixed paint, multiple placements, and combinations with enforced layers or support annotation volumes are deferred.

## Verification

Compare the entire ordered G-code from the saved-project CLI with Native in both reference lanes. Use a Y-axis cantilever with one underside blocker triangle and the same cantilever without paint. Check that the blocker changes the printed support and interface extrusion motion while retaining both roles. Also compare the corresponding painted X-axis Snug project and the existing Y-axis Grid cases. Before the admission change, the painted Y-axis Snug project produces Native G-code and fails at Ares belt support admission.
