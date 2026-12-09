# Painted Grid support enforcers on two lateral belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) separates printable belt instances into individual `PrintObject`s (`src/libslic3r/PrintApply.cpp:193–218,1953–1959`). `PrintObject.cpp:5494–5519` selects the model volume's painted facets and projects them into each copy's own sliced frame and layer slabs. `Support/SupportMaterial.cpp:1404–1413,2195–2202` collects the projected enforcers in the normal support annotations. At `:1674–1677,1741–1762`, it intersects the painted enforcers with the layer, trims them against the lower layer, and adds the resulting contacts. `GCode.cpp:7673–7697` emits support from the instance origin.

## Ares rejection and scope

On `7d22c92930bef79647f54e2246fcbd00022bea53`, `crates/ares-core/src/project_slice/belt/painted_support.rs:61–65` requires `grid_blocker_only` for two placements. Enforcer-only Automatic Grid passes the paint-state match (`:68–72`), but the placement predicate is false. That triggers `belt.rs:168` and the `unsupported("support")` return at `:171`. The general Automatic Grid placement check already passes and the witness has no active brim.

Extend the two-placement predicate to accept **enforcer-only** as well as **blocker-only** paint for enabled Automatic Grid, under the same lateral-pair check and existing paint-state exclusions. The two printable copies must belong to one single-part object and differ only in position across the belt. Keep by-layer X-axis 45° slicing, one configured and used filament, no raft, enforced support layers, or separate annotations. Change placement admission only: the outer-brim exception remains blocker-only, and **enforcer + brim** and **mixed paint on two copies** remain out of scope. Single-placement behavior and other modes stay unchanged.

Reuse the [existing two-copy Grid paint path](belt-grid-blocker-two-placements.md), including per-copy facet projection (`support_material/project.rs:104–111`, `support_material/facet_projection.rs:37–81`) and the existing normal support contacts. Do not change support geometry. If admission reveals a whole-stream difference, record the first difference before changing scope.

## Parity checks

Use a synthetic stock-preset overhang with one enforcer-painted underside facet, no brim, and two lateral copies. Controls remove only the second copy, remove the paint from the two-copy project, or use the admitted blocker-only paint on the same two copies. Native must emit positive support and support-interface extrusion on both copies. Verify that the ordered Support base moves differ on each copy from the Native unpainted control; do not require a change in interface, which is unchanged for this fixture, or assert exact move counts.

Compare complete ordered saved-project CLI G-code using only existing generator and vendor timestamp normalization in official and seeded modes. Before the change, require the two-copy enforcer witness to fail at `belt_printer: support` without G-code and all three controls to pass. Afterward, require the witness to pass and the controls to remain passing.
