# Facet-paint routing on belts

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Paths below are relative to `src/libslic3r/`.

`PrintObject.cpp:5494–5519` projects support facet paint for the current object. Normal support applies projected blockers before extracting support regions (`Support/SupportMaterial.cpp:1589–1597`) and handles projected enforcers separately (`:1741–1762`). These steps do not select a paint route by belt slice angle.

Remove the numeric angle restriction from `crates/ares-core/src/project_slice/belt/painted_support.rs`. Keep the existing support type and style checks, paint states, placements, material limits, axis, enforced layers, brim, and general belt geometry validation. Leave paint projection and support generation unchanged. Do not admit styles or layouts that fail the remaining checks.

Use `tests/parity/belt-tree-support/slim-shelf.3mf` with automatic Grid support and plate-only routing. At X/+35° one painted blocker must reduce Native support-interface extrusion compared with the bare input. Retain the bare X/+35° input and the bare and painted X/+45° inputs as controls. Compare complete ordered Native, CLI, and public Rust API G-code in Official and Seeded after removing only the generator banner.
