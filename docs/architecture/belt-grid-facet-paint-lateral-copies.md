# Painted Automatic Grid support on lateral belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) iterates over all printable instances and prevents belt copies from sharing a `PrintObject` (`src/libslic3r/PrintApply.cpp:193–218,1953–1959`). `PrintObject.cpp:5494–5519` projects the painted model facets into each copy's sliced frame and layer slabs. Normal support subtracts projected blockers and adds projected enforcer contacts (`Support/SupportMaterial.cpp:1589–1597,1741–1762`). Neither copy separation nor facet projection imposes a copy-count limit.

## Ares admission

On `cf62a0dbb3cdb39c55e275a47a39aa9a3f151dc6`, the general Automatic Grid placement check accepts more than two copies, but `crates/ares-core/src/project_slice/belt/painted_support.rs:62–67,84` accepts facet paint only on a single placement or an eligible pair. Thus three otherwise eligible painted copies reach `belt.rs:168–171` and fail with `unsupported project feature: belt_printer: support`.

Admit **N ≥ 2** printable copies of one single-part owner with enabled Automatic Grid and either blocker-only or enforcer-only facet paint. The owner must account for every printable placement. Generalize `lateral_pair_frame` for the facet-paint check: all printable transforms must have the same linear part and the same Y and Z translations. Their X translations must be pairwise distinct. This places the copies on one line across the X-axis belt. Do not require sorted input, equal spacing, a minimum gap, or a new footprint check; leave existing placement validation unchanged. Keep the separate annotation-volume enforcer check pair-only.

Keep the existing by-layer X/45° setup, one configured and used filament, and all other support and paint guards. Single-placement behavior is unchanged. No brim is newly admitted: the existing outer-brim exception still applies only to eligible blocker-only Automatic Grid on one or two placements. Enforcer paint with brim, mixed paint on multiple copies, raft, enforced layers, separate annotations, and other support modes do not gain admission. Reuse per-copy facet projection and normal-support geometry (`support_material/project.rs:104–111`, `support_material/facet_projection.rs:37–81` under `project_slice/`). If admission reveals a whole-stream difference, record the first difference before changing scope.

## Parity checks

Use a synthetic stock-preset overhang with three lateral copies and no brim. Test blocker-only and enforcer-only paint separately. Controls are the same three copies without paint and the two painted pairs made by removing the third copy from each witness. Native must emit positive Support and Support interface extrusion on every witnessed copy. For each paint variant, check that the ordered Support base moves differ on every copy from the unpainted control. Do not require an interface change or exact move counts.

Compare complete ordered saved-project CLI G-code in official and seeded modes with only the existing generator/vendor timestamp normalization. Before admission, require both three-copy paint witnesses to fail at `belt_printer: support` without output and all three controls to pass. After admission, require both witnesses to pass and all controls to remain passing. Three is the smallest count that exercises the new admission, not an upper bound.
