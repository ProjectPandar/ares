# Painted Automatic Grid support on belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) keeps each printable belt instance's XY shift in its `PrintInstance` and gives each copy a separate `PrintObject` (`src/libslic3r/PrintApply.cpp:193–218,1953–1979`). It does not group instances by row or require a common along-belt coordinate. Each object uses its own centered transform and belt pre-slice transform (`PrintObjectSlice.cpp:1738–1743`); the instance shift gives its layer print heights an along-belt offset (`:961–976,1017–1041`).

`PrintObject.cpp:5494–5519` projects the painted model facets into each copy's sliced frame and layer slabs. Normal support collects both states in the same per-copy annotations (`Support/SupportMaterial.cpp:1404–1413,2195–2202`), subtracts projected blockers (`:1589–1597`), and separately adds projected enforcer contacts (`:1741–1762`). Mixed paint uses the same per-copy path as either state alone; there is no copy-count or paint-state exclusivity check in this path.

## Ares admission

On `cf62a0dbb3cdb39c55e275a47a39aa9a3f151dc6`, the general Automatic Grid placement check accepts more than two copies, but `crates/ares-core/src/project_slice/belt/painted_support.rs:62–67,84` accepts facet paint only on a single placement or an eligible pair. Thus three otherwise eligible painted copies reach `belt.rs:168–171` and fail with `unsupported project feature: belt_printer: support`.

On `9e91c5969fa8c6849b92f93d7181c4dff14cc996`, the lateral gate accepts blocker-only or enforcer-only paint, but mixed paint makes both `blocker_only` and `enforcer_only` false (`painted_support.rs:56–66`). The Automatic Grid state match already accepts both states (`:70–74`). Thus a mixed-painted pair reaches the same support rejection even when its lateral frame is valid and brim is disabled.

On `ae974b55792e6538a4f7d28f88036ba5fe8be30b`, either or both paint states are accepted on **N ≥ 2** copies of one single-part owner, but `painted_support.rs:61–64` still requires `lateral_copies_frame`. The frame check requires a common along-belt coordinate and globally distinct lateral offsets (`belt/support_admission.rs:25–45`), so a painted 2×2 plate reaches `belt.rs:168–171` and fails with the support error.

For blocker-only Automatic Grid without brim, accept **any same-owner copies sharing a linear transform and Z translation**, with pairwise distinct `(X, Y)` translations. The owner must still account for all printable placements. X may repeat at a different Y. Do not group by rows, require aligned columns, or add any ordering, spacing, or footprint check; leave existing placement validation unchanged. Reuse each copy's facet projection and normal-support geometry (`support_material/project.rs:104–111`, `support_material/facet_projection.rs:37–81` under `project_slice/`). The 2×2 fixture is evidence for this placement change, not a required layout.

Keep by-layer X/45°, one configured and used filament, and all other support and paint guards. Single-placement behavior and the existing line restriction for enforcer-only or mixed paint remain unchanged. With brim, retain the existing single-line requirement for copies and the blocker-only Automatic Grid outer-brim exception on one or two eligible placements (`painted_support.rs:65–67`, `belt/brim/mod.rs:102–114`). The separate annotation-volume enforcer check stays pair-only. Raft, enforced layers, separate annotations, and other support modes do not gain admission. If the new layout reveals a whole-stream difference, record the first difference before changing scope.

## Parity checks

### Single-state paint

Use a synthetic stock-preset overhang with three lateral copies and no brim. Test blocker-only and enforcer-only paint separately. Controls are the same three copies without paint and the two painted pairs made by removing the third copy from each witness. Native must emit positive Support and Support interface extrusion on every witnessed copy. For each paint variant, check that the ordered Support base moves differ on every copy from the unpainted control. Do not require an interface change or exact move counts.

Compare complete ordered saved-project CLI G-code in official and seeded modes with only the existing generator/vendor timestamp normalization. Before admission, require both three-copy paint witnesses to fail at `belt_printer: support` without output and all three controls to pass. After admission, require both witnesses to pass and all controls to remain passing. Three is the smallest count that exercises the single-state copy-count extension, not an upper bound.

### Mixed paint

Use the same synthetic overhang on two lateral copies without brim, with an enforcer on one underside facet and a blocker on a different facet. Controls remove one copy from the mixed project, or keep both copies and retain only the blocker, only the enforcer, or neither. Native must print positive Support and Support interface extrusion on both mixed-painted copies without brim. Check that the ordered Support base moves on each copy differ from those in each of the three pair controls; do not require exact move counts.

Use the same complete ordered G-code comparison in official and seeded modes. Before mixed admission, require only the mixed pair to fail at `belt_printer: support` without output. Afterward, require it to pass and all four controls to remain passing. The pair exercises mixed admission; it does not establish whole-stream parity for larger mixed layouts.

### Two-line blocker-only paint

Use the same synthetic overhang and blocker facet on a 2×2 placement without brim. Compare against the unpainted 2×2 and each painted row in isolation. Locate both rows by their disjoint layer-Z ranges and both copies on each row by remapped X. Native must emit positive Support and Support interface extrusion on every copy without brim. Check that the ordered Support base moves on every copy differ from the unpainted 2×2; do not assert exact move counts.

Compare complete ordered G-code with the same normalization in official and seeded modes. Before admission, only the painted 2×2 must fail at `belt_printer: support` without output. After admission, require that witness to pass and all three controls to remain passing.
