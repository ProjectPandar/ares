# Painted Grid support blockers on two lateral belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses a separate `PrintObject` for each printable belt instance (`src/libslic3r/PrintApply.cpp:1953–1959,193–218`). Each object projects its source volume's painted facets into its own sliced transform and layer slabs (`PrintObject.cpp:5494–5519`). The normal generator subtracts the blockers from that copy's overhangs and sharp tails (`Support/SupportMaterial.cpp:1404–1413,1589–1597`), and `GCode.cpp:7673–7697` emits the support at the instance's origin. When outer brim is active, it uses the same owner's resulting support fills as obstacles, as in [Painted Grid support blocker with outer brim on a belt](belt-grid-blocker-outer-brim.md).

## Ares rejection and scope

On `b6a7b84f50b248d078209837edb65a270f03e5fb`, `crates/ares-core/src/project_slice/belt/painted_support.rs:46` rejects any painted path with `placements != 1`. In both the brim and no-brim projects, the false result triggers `belt.rs:168` and the `unsupported("support")` return at `belt.rs:171`. The existing Automatic Grid placement check (`belt.rs:146–162`) already passes; the outer-brim case also satisfies `brim::admits_support_brim` (`belt/brim/mod.rs:102–145`).

Extend only the placement check for blocker-only `NormalAuto` Grid: in addition to one placement, admit exactly two printable copies of the same single-part object that differ only in their position across the belt. For X-axis 45° slicing, the copies have distinct X positions and the same Y, Z, orientation, and scale. Keep by-layer slicing, one configured and used filament, the existing paint-state exclusions, and no raft, enforced layers, or separate annotation volumes. If brim is active, still require the existing support-brim predicate, including positive-width `outer_only` and no purge tower. Do not widen other paint or support modes, differing transforms, longitudinal offsets, distinct objects, or additional placements.

Reuse the existing single-placement paint path for each copy: `support_material/project.rs:104–111` invokes the existing blocker projection with the current plan, and `support_material/facet_projection.rs:37–81` uses that plan's centered belt transform and slice planes. For outer brim, keep the existing owner-local support spacing obstacles (`belt/brim/mod.rs:45–54`, `belt/brim/bands.rs:116–134`). Do not add projection or obstacle code. If admission exposes a whole-stream mismatch, record the first difference before changing scope.

## Parity checks

Use a synthetic stock-preset overhang with one painted underside blocker facet and two copies differing only in X. The two witnesses have the same paint and use either a 4 mm outer-only brim or no brim. Controls remove only the blocker paint from each witness, or remove only the second copy from the painted outer-brim witness. In Native, both painted copies must emit support and support interface, with fewer positive interface extrusion moves than their unpainted counterparts. Both copies must emit brim with brim enabled and none without it. Do not assert exact move counts.

Compare complete ordered saved-project CLI G-code in official and seeded modes, normalizing only the existing generator and vendor timestamps. Before the change, both witnesses must fail Ares admission at `belt_printer: support` with no G-code while all three controls pass. Afterward, both witnesses must pass and all three controls must remain passing.
