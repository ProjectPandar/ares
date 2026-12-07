# Painted enforcers with Organic support on a belt

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects painted enforcer and blocker facets in `TreeSupport::detect_overhangs`. The detector subtracts blockers from automatic overhangs, then appends the overhangs contributed by enforcers where the current layer extends beyond the previous layer. ([TreeSupport.cpp:1174–1178](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Support/TreeSupport.cpp#L1174-L1178), [TreeSupport.cpp:1254–1284](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Support/TreeSupport.cpp#L1254-L1284))

`TreeSupport::generate` dispatches Organic support to `generate_tree_support_3D`. That generator calls the shared detector, consumes its per-layer overhangs, and adds contacts for projected vertical enforcer points. ([TreeSupport.cpp:1901–1908](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Support/TreeSupport.cpp#L1901-L1908), [TreeSupport3D.cpp:3527–3556](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Support/TreeSupport3D.cpp#L3527-L3556))

## Ares boundary

Extend `crates/ares-core/src/project_slice/belt/painted_support.rs` to admit enforcer-only and mixed enforcer/blocker paint for explicit Organic Automatic tree support. The blocker-only check is the temporary admission restriction at this boundary. Reuse the existing facet projection in `support_material/project.rs` and the Organic generator inputs in `support_material/project/tree_input.rs`.

The slice covers build-plate-only support, a single printable model volume and placement, one configured and used filament, a 45° X-axis belt slice rotation, and by-layer printing with brim, raft, and enforced support layers disabled. Default and other tree styles with enforcer paint, manual tree support, model landings, separate annotation volumes, and additional placements are deferred.

## Parity checks

Slice the same synthetic overhang with Native and Ares through the saved-project CLI. Use enforcer-only and mixed paint as witnesses. Use the unpainted part and the blocker-only part as their respective controls. Each Native witness must extrude support and change its positive-extrusion support motion relative to its control.

Require matching exit status, whole ordered G-code with the existing generator and vendor timestamp normalization, and a matching `result.json` with the existing wall-clock normalization in both official and seeded modes. Run the existing belt Grid, brim, and tree blocker cases as regressions.
