# Enforcer-only facet paint with Manual Snug support on belts

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) maps `normal(manual)` to `stNormal` and `snug` to `smsSnug` (`src/libslic3r/PrintConfig.cpp:462,483`). The normal generator accepts both `stNormal` and `stNormalAuto` and constructs `SupportAnnotations` (`src/libslic3r/Support/SupportMaterial.cpp:2195–2202`). The constructor appends projected painted facets to the per-layer enforcer and blocker collections (`:1404–1413`, `src/libslic3r/PrintObject.cpp:5494–5519`). Projected enforcers contribute contacts independently of automatic overhang detection (`SupportMaterial.cpp:1674–1676,1741–1762`). Snug closes and smooths the contact polygons (`:923–936`), with dense-interface reduction disabled for Snug (`:1948–1956`).

## Ares boundary and scope

`crates/ares-core/src/project_slice/belt.rs:163–171` delegates paint admission to `belt/painted_support.rs`. Its style match admits Manual Grid but only Automatic Snug (`:23–44`). Admit enabled Normal Manual Snug with enforcer paint and no blocker or other facet state. Keep the existing bounds: one printable model volume and placement, by-layer slicing, one configured and used filament, X-axis 45° slice rotation, no brim, raft, enforced support layers, or separate annotation volumes. Reuse the existing facet projection and normal support generation, which already accepts `NormalManual` and forwards the projected enforcer polygons (`support_material/top_contacts.rs:35–44,134–172`).

Leave Manual Snug without paint, blocker-only or mixed Manual Snug paint, alternate rotations and placements, tree paint, and annotation volumes out of scope. Preserve existing painted Manual Grid and Automatic Snug behavior, including Automatic Snug with mixed paint.

## Parity checks

Use a synthetic stock-preset overhang with one painted enforcer facet on a belt. The witness is **Manual Snug with one painted enforcer**: it currently rejects support in Ares while Native emits both support base and interface. The two controls change one option at a time: **Manual Grid with the same enforcer** and **Automatic Snug with the same enforcer**. On the public saved-project slicing CLI, require each case to produce G-code and compare the complete ordered output against Native in both reference modes, using only the existing generator and vendor timestamp normalization. Require positive extrusion in both support roles for the witness.
