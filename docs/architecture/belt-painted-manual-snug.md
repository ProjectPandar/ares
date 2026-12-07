# Facet paint with Manual Snug support on belts

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) maps `normal(manual)` to `stNormal` and `snug` to `smsSnug` (`src/libslic3r/PrintConfig.cpp:462,483`). The normal generator accepts Manual and Automatic and collects projected facets in per-layer enforcer and blocker polygons (`src/libslic3r/Support/SupportMaterial.cpp:2195–2202,1404–1413`).

The threshold-based overhang branch runs only in Automatic mode (`SupportMaterial.cpp:1465,1545–1550`). Blocker subtraction acts on existing overhang polygons (`:1589–1597`). Projected enforcers produce contacts separately (`:1674–1677,1741–1762`). In the proposed fixture, blocker-only paint produces no support, and adding the blocker to an enforcer leaves the Native output unchanged.

## Ares boundary and scope

`crates/ares-core/src/project_slice/belt.rs:163–171` delegates paint admission to `belt/painted_support.rs`. Manual Snug already accepts enforcer-only paint. Extend its paint-state check (`:56–67`) to allow blocker-only and mixed paint, as Manual Grid does. Leave support generation unchanged.

Keep enabled support, by-layer slicing, one printable model volume and placement, one configured and used filament, and X-axis 45° slice rotation. Keep excluding unpainted Manual Snug, other facet states, brim, raft, enforced support layers, and separate annotation volumes. Do not change other support modes.

## Parity checks

Use one synthetic stock-preset overhang. The **blocker-only Manual Snug** witness has one painted underside blocker and no positive Support or Support interface moves in Native. The **mixed Manual Snug** witness adds an enforcer to the adjacent facet. Its complete Native G-code matches **enforcer-only Manual Snug** for this fixture, including positive extrusion in both support roles. The other controls are **mixed Manual Grid** and **mixed Automatic Snug**, each changing one setting from mixed Manual Snug.

Require the public saved-project CLI to produce G-code for all five cases. Compare the complete ordered output with Native in both reference modes using only the existing generator and vendor timestamp normalization. Preserve the existing enforcer-only cases.
