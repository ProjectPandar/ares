# Painted Grid support blocker with outer brim on a belt

## Native behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), normal support runs through `src/libslic3r/PrintObject.cpp:5116–5117`. `Support/SupportMaterial.cpp:2195–2202,1404–1413` collects projected paint in `SupportAnnotations`; `:1589–1597` subtracts the blockers from detected overhangs and sharp tails. `Print.cpp:3519–3537` finishes support before calling the belt brim generator. `BeltBrim.cpp:507–516` selects the outer brim region for `btOuterOnly`, `:423–430` takes the owner's installed support-fill spacing coverage as an obstacle, and `:561–595` uses it for both layer bands and the apron. The brim path consumes the resulting support fills without checking whether they came from painted or unpainted support.

## Ares rejection and scope

On `62df7a7a3fbb658076728c6f421f416a25266bfa`, `crates/ares-core/src/project_slice/belt/painted_support.rs:52` rejects active brim on the painted path. The false result triggers `!painted_support::admits(...)` at `crates/ares-core/src/project_slice/belt.rs:168`, and `belt.rs:171` returns `unsupported("support")`. The witness satisfies `brim::admits_support_brim` (`belt/brim/mod.rs:102–145`), so the separate `!support_brim && brim::enabled(...)` clause at `belt.rs:169` does not fire.

Allow brim on the painted path only for blocker-only `NormalAuto` Grid when the existing `admits_support_brim` result is true and all other paint guards pass. That keeps one printable volume and placement, one configured and used filament, by-layer X-axis 45° slicing, positive-width `outer_only` brim, and no purge tower, raft, enforced layers, or separate annotations. Enforcer or mixed paint with brim, other facet states, other support and brim modes, and additional placements remain out of scope. Do not broaden `admits_support_brim` or change paint admission without brim.

Reuse the [single-placement Grid and outer-brim path](belt-single-placement-grid-support-outer-brim.md): installed support is already passed to the belt brim planner (`belt/brim/mod.rs:45–54,271–275`), which uses owner-local `support_by_spacing` obstacles (`belt/brim/bands.rs:116–134`). Do not duplicate the obstacle calculation or change support or brim geometry. If the newly admitted case diverges, record the first whole-stream difference before changing scope.

## Parity checks

Use a synthetic stock-preset overhang with one painted underside blocker facet and a 4 mm outer-only brim. The witness emits positive support, support-interface, and brim extrusion in Native but currently fails at Ares belt support admission. Derive two controls by removing only the blocker paint or only the brim. Native brim extrusion differs between the witness and the unpainted outer-brim control; do not fix the exact move counts in assertions.

Run the public saved-project CLI and compare the complete ordered G-code for all three cases in both reference modes using only the existing generator and vendor timestamp normalization. Before the admission change, require the witness to fail at `belt_printer: support` with no G-code and both controls to pass; afterward, require the witness to pass and both controls to remain passing.
