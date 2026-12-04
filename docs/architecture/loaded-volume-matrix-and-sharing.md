# Loaded volume matrix and mesh sharing order

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads `matrix` and `mesh_shared` in a single loop over the selected part's metadata. The first two matching records share one budget, regardless of key. A later match within that budget replaces the earlier value for the same key. Other records do not consume the budget and continue to be handled by their respective metadata readers. The loop sits in `_generate_volumes_new` (`src/libslic3r/Format/bbs_3mf.cpp:5245–5267`).

## Loader and save behavior

Use a single ordered lookup in `project/load/volume_metadata.rs` for the part source transform and the mesh sharing key. Start with the identity source transform and the existing default sharing lookup for the leaf resource ID. Read `matrix` as a row-major transform and `mesh_shared` as the signed integer key using the existing field decoders. Stop once the combined count reaches two. Accept repeated `matrix` entries and use the last in-budget matrix. Leave metadata after the budget unread by this lookup, including any later sharing key or matrix. The part's name, type, source provenance and region overrides keep their respective metadata readers.

After each consumed matrix, apply Orca's `has_transform = !matrix.isApprox(Identity, 1e-10)` rule. If the last consumed matrix is approximately identity, the effective source transform is identity, including when an earlier matrix was nonidentity. `Eigen::Transform::isApprox` compares the complete 4×4 affine matrix (`Geometry/Transform.h:618–620` in Eigen 5.0.1). The identity comparison uses `sum((M − I)²) <= (1e-10)² × min(sum(M²), 4)` over all 16 coefficients (`Core/Fuzzy.h:20–27`). Retain the original coefficients when the comparison is false.

Resolve the selected sharing key through the existing mesh sharing path. Native resolves it and assigns the source transform at `bbs_3mf.cpp:5275–5291,5356–5368`. The component transform places the mesh, and saved part metadata emits one matrix equal to the volume transform multiplied by the effective source transform (`:8362–8372`). The scope is the metadata lookup and the saved output it feeds. This covers admitted ordinary saved models with valid finite matrices and uses existing archive admission, placement, source offset, and mesh resource rules.

## Verification

Use a separate regression per row and run against pinned Official and Seeded Orca. For the single-part rows, load through the unsliced CLI and inspect the decoded part matrix on save and resave. Check that exactly one matrix is emitted. Retain the absent, single A and single B controls on both saves, for six control invocations per producer. Use identical explicit source provenance in the synthetic inputs to isolate the matrix comparison. Verify the decoded geometry, build transform and component transform and verify the unsliced archives contain no G-code.

A, B and C are translations `(2,0,0)`, `(0,-3,0)`, and `(0,0,4)`. `I` is the identity and `T(x)` is an identity with X translation `x`. `S(id)` is a `mesh_shared` record.

| Ordered records for one part | Native effective source transform | Current Ares outcome |
|---|---|---|
| Absent (control) | I | I |
| A (control) | A | A |
| B (control) | B | B |
| A, B | B | Rejects repeated matrix |
| A, B, C | B | Rejects repeated matrix |
| B, I | I | Rejects repeated matrix |
| S(11), A, B | A | Rejects repeated matrix |
| S(11), S(11), A | I | A |
| A, T(1.5e-10) | I | Rejects repeated matrix |
| T(1.5e-10) | I | T(1.5e-10) |
| T(2e-10) | I | T(2e-10) |
| T(2.5e-10) (control) | T(2.5e-10) | T(2.5e-10) |

For the two-part rows, use the full sliced CLI with an existing synthetic pair of identical meshes under distinct resource IDs `11` and `12`. Apply the records to the second part, with `11` as the prior owner. Compare the saved part matrix and the relationship between component references and mesh definitions. Preserve world-space geometry and ordered G-code motion across these rows.

| Ordered records for the second part | Native effective source transform | Native saved matrix translation | Current Ares saved matrix translation | Component mesh resource IDs |
|---|---|---|---|---|---|
| S(12), S(11), A | I | `(27,0,3)` | `(29,0,3)` | `1,1` |
| S(11), S(12), A | I | `(27,0,3)` | `(29,0,3)` | `1,2` |
| S(11), A, S(12) (control) | A | `(29,0,3)` | `(29,0,3)` | `1,1` |
