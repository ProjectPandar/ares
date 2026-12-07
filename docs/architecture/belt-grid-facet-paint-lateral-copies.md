# Painted Automatic Grid support on lateral belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) iterates over all printable instances and prevents belt copies from sharing a `PrintObject` (`src/libslic3r/PrintApply.cpp:193–218,1953–1959`). `PrintObject.cpp:5494–5519` projects the painted model facets into each copy's sliced frame and layer slabs. Normal support collects both states in the same per-copy annotations (`Support/SupportMaterial.cpp:1404–1413,2195–2202`), subtracts projected blockers (`:1589–1597`), and separately adds projected enforcer contacts (`:1741–1762`). Mixed paint uses the same per-copy path as either state alone; there is no copy-count or paint-state exclusivity check in this path.

## Ares admission

On `cf62a0dbb3cdb39c55e275a47a39aa9a3f151dc6`, the general Automatic Grid placement check accepts more than two copies, but `crates/ares-core/src/project_slice/belt/painted_support.rs:62–67,84` accepts facet paint only on a single placement or an eligible pair. Thus three otherwise eligible painted copies reach `belt.rs:168–171` and fail with `unsupported project feature: belt_printer: support`.

On `9e91c5969fa8c6849b92f93d7181c4dff14cc996`, the lateral gate accepts blocker-only or enforcer-only paint, but mixed paint makes both `blocker_only` and `enforcer_only` false (`painted_support.rs:56–66`). The Automatic Grid state match already accepts both states (`:70–74`). Thus a mixed-painted pair reaches the same support rejection even when its lateral frame is valid and brim is disabled.

For **N ≥ 2** printable copies of one single-part owner with enabled Automatic Grid, let the lateral gate accept either or both paint states. Change only the paint-state predicate. The owner must still account for every printable placement. Keep `lateral_copies_frame`: all printable transforms must have the same linear part and the same Y and Z translations. Their X translations must be pairwise distinct. This places the copies on one line across the X-axis belt. Do not require sorted input, equal spacing, a minimum gap, or a new footprint check; leave existing placement validation unchanged. Keep the separate annotation-volume enforcer check pair-only.

Keep the existing by-layer X/45° setup, one configured and used filament, and all other support and paint guards. Single-placement behavior is unchanged. No brim is newly admitted: `painted_support.rs:67–69` still requires blocker-only Automatic Grid and the existing support-brim admission, which limits Grid to one or two placements (`belt/brim/mod.rs:102–114`). Mixed paint with brim and enforcer-only paint with brim remain rejected. Raft, enforced layers, separate annotations, and other support modes do not gain admission. Reuse per-copy facet projection and normal-support geometry (`support_material/project.rs:104–111`, `support_material/facet_projection.rs:37–81` under `project_slice/`). If admission reveals a whole-stream difference, record the first difference before changing scope.

## Parity checks

### Single-state paint

Use a synthetic stock-preset overhang with three lateral copies and no brim. Test blocker-only and enforcer-only paint separately. Controls are the same three copies without paint and the two painted pairs made by removing the third copy from each witness. Native must emit positive Support and Support interface extrusion on every witnessed copy. For each paint variant, check that the ordered Support base moves differ on every copy from the unpainted control. Do not require an interface change or exact move counts.

Compare complete ordered saved-project CLI G-code in official and seeded modes with only the existing generator/vendor timestamp normalization. Before admission, require both three-copy paint witnesses to fail at `belt_printer: support` without output and all three controls to pass. After admission, require both witnesses to pass and all controls to remain passing. Three is the smallest count that exercises the single-state copy-count extension, not an upper bound.

### Mixed paint

Use the same synthetic overhang on two lateral copies without brim, with an enforcer on one underside facet and a blocker on a different facet. Controls remove one copy from the mixed project, or keep both copies and retain only the blocker, only the enforcer, or neither. Native must print positive Support and Support interface extrusion on both mixed-painted copies without brim. Check that the ordered Support base moves on each copy differ from those in each of the three pair controls; do not require exact move counts.

Use the same complete ordered G-code comparison in official and seeded modes. Before mixed admission, require only the mixed pair to fail at `belt_printer: support` without output. Afterward, require it to pass and all four controls to remain passing. The pair exercises mixed admission; it does not establish whole-stream parity for larger mixed layouts.
