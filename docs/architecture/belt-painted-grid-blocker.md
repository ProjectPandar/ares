# Painted Grid support blockers on belt printers

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) dispatches normal support to `PrintObjectSupportMaterial::generate` in `src/libslic3r/PrintObject.cpp:5088–5117`. At `PrintObject.cpp:5494–5521`, `project_and_append_custom_facets` selects the painted enforcer or blocker triangles on each model part and projects them onto the layer slabs using the sliced object transform composed with the volume transform.

`src/libslic3r/Support/SupportMaterial.cpp:1404–1426` collects those projections in the per-layer support annotations. At `SupportMaterial.cpp:1592–1597`, painted blockers subtract from the detected support contacts and sharp tails. The resulting contacts feed `SupportGridPattern` at `SupportMaterial.cpp:1948–1958`. The Grid branch prepares the raster at `SupportMaterial.cpp:730–748`.

On a single-placement X45 overhang with automatic Grid support, Native prints fewer support and interface moves when two underside triangles are painted as blockers. Ares at `855b38e3b` rejects that project at `crates/ares-core/src/project_slice/belt.rs:148–154,215–248`. The `automatic_support` predicate requires an empty support-paint mapping. The unpainted control matches Native's complete ordered G-code in both lanes.

## Scope

Admit painted support blockers for by-layer X45 slicing with one placement, one printable model volume, one configured and used filament, and enabled Normal Auto Grid support. Classify the decoded paint states so that blocker leaves and unpainted leaves can coexist. Use the owner's sliced frame for projection into the existing normal support blocker path. Preserve the existing baseline when the mesh has no support paint.

Painted enforcers, manual support, other styles including tree and organic, additional placements or filaments, and interactions with brim, raft, enforced layers, or support annotation volumes are deferred.

## Verification

Use the public saved-project CLI in official and seeded Native lanes. Compare the painted blocker and its unpainted control against the full ordered Native G-code with the existing generator and vendor timestamp normalization. Verify that the blocker reduces both support and support-interface extrusion moves while leaving real support output. Before the fix, the painted case reaches the Native assertions and Ares rejects it at belt support admission. The unpainted control passes.

Compare the belt and support test inventories and statuses against `855b38e3b` in both lanes. Check the unpainted control's raw Ares G-code and run formatting, workspace all-target Clippy, and WASM checks.
