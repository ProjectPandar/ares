# Painted Automatic Grid support on belt copies

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) keeps each printable belt instance's XY shift in its `PrintInstance` and gives each copy a separate `PrintObject` (`src/libslic3r/PrintApply.cpp:193–218,1953–1979`). It does not group instances by row or require a common along-belt coordinate. Each object uses its own centered transform and belt pre-slice transform (`PrintObjectSlice.cpp:1738–1743`); the instance shift gives its layer print heights an along-belt offset (`:961–976,1017–1041`).

`PrintObject.cpp:5494–5519` projects the painted model facets into each copy's sliced frame and layer slabs. Normal support collects both states in the same per-copy annotations (`Support/SupportMaterial.cpp:1404–1413,2195–2202`). It subtracts projected blockers from automatic contacts (`:1589–1597`) and forms enforcer contacts by intersecting projected enforcers with that copy's layer slices (`:1741–1762`). The contact and separate enforcer polygons feed `SupportGridPattern` (`:1947–1954,2002–2011`), which selects Grid extraction by support style (`:733–748`). Enforcer-only and mixed paint use this per-copy path at each along-belt offset.

For belt brim, Native finishes support generation before calling `generate_belt_brim()` on each `PrintObject` (`Print.cpp:3519–3537`, `PrintObject.cpp:1019–1028`). For each coincident band and apron band (`BeltBrim.cpp:561–595`), it checks model obstacles at the band's print height, translates them into the brim owner's frame, and clips against that owner's support fills (`:403–430`). Neither the per-object loop nor band generation caps placements or groups copies by lateral line.

## Ares admission

On `cf62a0dbb3cdb39c55e275a47a39aa9a3f151dc6`, the general Automatic Grid placement check accepts more than two copies, but `crates/ares-core/src/project_slice/belt/painted_support.rs:62–67,84` accepts facet paint only on a single placement or an eligible pair. Thus three otherwise eligible painted copies reach `belt.rs:168–171` and fail with `unsupported project feature: belt_printer: support`.

On `9e91c5969fa8c6849b92f93d7181c4dff14cc996`, the lateral gate accepts blocker-only or enforcer-only paint, but mixed paint makes both `blocker_only` and `enforcer_only` false (`painted_support.rs:56–66`). The Automatic Grid state match already accepts both states (`:70–74`). Thus a mixed-painted pair reaches the same support rejection even when its lateral frame is valid and brim is disabled.

On `ae974b55792e6538a4f7d28f88036ba5fe8be30b`, either or both paint states are accepted on **N ≥ 2** copies of one single-part owner, but `painted_support.rs:61–64` still requires `lateral_copies_frame`. The frame check requires a common along-belt coordinate and globally distinct lateral offsets (`belt/support_admission.rs:25–45`), so a painted 2×2 plate reaches `belt.rs:168–171` and fails with the support error.

On `73cb37937f8958f381dfc5f8253c153257777515`, blocker-only Automatic Grid without brim uses `admits_distinct_xy_copies`. Enforcer-only and mixed paint still take `lateral_copies_frame` (`painted_support.rs:59–74`), whose common along-belt coordinate check rejects the 2×2 witnesses (`belt/support_admission.rs:17–21`).

For Automatic Grid without brim, use `admits_distinct_xy_copies` for blocker-only, enforcer-only, and mixed paint. The single-part owner must account for all printable placements. Its copies must share a linear transform and Z translation and have pairwise distinct `(X, Y)` translations. X may repeat at a different Y. The 2×2 witnesses exercise this predicate with two along-belt offsets. Reuse each copy's facet projection and normal-support geometry (`support_material/project.rs:104–111`, `support_material/facet_projection.rs:37–81` under `project_slice/`).

The extension applies to by-layer X/45° with one configured and used filament under the existing support and paint guards. Separate enforcer annotation volumes still use the lateral pair and volume separation checks (`belt/support_admission.rs:67–94`). Single placements, raft, enforced layers, and other support modes keep their current admission rules.

### Outer brim on distinct-XY copies

On `44ee259c38ab8756392e49475da8282cd55bbc4b`, two checks reject the brimmed 2×2:

- `belt/brim/mod.rs:102–114` limits Automatic Grid support with brim to one or two placements. `belt.rs:135` receives `support_brim = false` for either plate, and `belt.rs:169–171` rejects the bare one.
- With blocker paint, `belt/painted_support.rs:64–74` also requires `lateral_copies_frame` for multiple brimmed placements. The second along-belt offset fails that check, and the painted brim check still needs `support_brim`.

Preserve the existing one- and two-placement Automatic Grid support-brim path. Beyond two placements, allow support brim when one single-part owner accounts for all printable placements and its copies satisfy `admits_distinct_xy_copies`: common linear transform and Z translation, pairwise distinct XY. For blocker-only painted Automatic Grid with brim, use that same distinct-XY frame rather than `lateral_copies_frame` and still require `support_brim`. The frame check uses the XY translations directly. The parity witnesses have separated brim and support regions on a 2×2 plate.

Keep the existing by-layer X/45°, single configured and used filament, enabled support, positive-width `outer_only`, no purge tower, and no raft or enforced layers. This extension covers bare and blocker-only painted Automatic Grid without separate annotation volumes. Reuse the existing per-copy support fills and owner-local brim clipping (`belt/brim/mod.rs:45–54`, `belt/brim/bands.rs:116–134`). If either witness exposes a whole-stream difference after admission, record the first difference before changing scope.

### Enforcer-bearing paint with outer brim

OrcaSlicer intersects each copy's projected enforcer facets with its layer slices and adds the resulting overhang contacts to normal support. Mixed paint also subtracts blocker projections from automatic contacts. After support generation, the print runs belt brim on each `PrintObject`. Both the layer bands and the apron look up the owner's installed support fills by print height and clip the brim paths against their coverage. The clipping step reads the fill geometry independently of how the contact was created. (`Support/SupportMaterial.cpp:1589–1597,1741–1762`, `Print.cpp:3519–3537`, `PrintObject.cpp:1019–1028`, `BeltBrim.cpp:364–366,403–435,561–595`.)

The four-copy Automatic Grid projects with enforcer-only or mixed paint meet the support-brim and distinct-XY predicates but fail the `blocker_only` condition in `painted_support.rs:56–81`. This reaches `unsupported project feature: belt_printer: support` through `belt.rs:163–171`. Admit enforcer-only and mixed facet paint under the same Automatic Grid predicates that admit blocker-only paint with brim. Beyond one placement, the single-part source must account for all printable placements, with a common linear transform and Z translation and pairwise distinct XY offsets. The supported configuration uses the existing by-layer X/45° rotation, one configured and used filament, enabled Automatic Grid support, positive-width `outer_only` brim, disabled belt purge, and zero raft or enforced layers. Reuse the per-copy facet projection, support generation, and owner-local fill clipping in `belt/brim/bands.rs:116–135`.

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

### Two-line enforcer-only and mixed paint

On the same 2×2 placement without brim, use the enforcer facet alone for one witness and both painted facets for the other. Controls are the bare and blocker-only 2×2 plates and each of the two isolated rows for each witness's paint state. Use the isolated rows' disjoint slice-Z support bands and remapped X to identify each copy. Require positive Native Support and Support interface extrusion on every copy and zero brim. Compare ordered Support-base sequences per copy, with enforcer-only against bare and mixed against bare, blocker-only, and enforcer-only. Require a difference in each comparison. Do not require an interface difference or exact move counts.

In each lane, require both 2×2 witnesses to fail at `belt_printer: support` with empty output before admission and to match complete ordered saved-project CLI G-code after admission. Require complete parity for all six controls at both stages, using the existing normalization throughout.

### Outer brim on two lateral lines

Use the same 2×2 overhang with positive-width outer brim in two witnesses, one bare and one blocker-painted. The controls are both 2×2 plates with brim disabled and the two isolated blocker-painted rows with brim. Use the isolated slice-Z bands and remapped X to identify each copy. Require positive Native Support and Support interface on each copy, with Brim present on each copy only when enabled. Compare ordered Support-base and Brim moves on every copy of the two brimmed witnesses and require a difference in both roles without fixing exact counts.

In official and seeded modes, require only the two brimmed 2×2 witnesses to fail at `belt_printer: support` without output before admission. Afterward both witnesses must match complete ordered saved-project CLI G-code using the existing normalization. All four controls must match at both stages.

### Enforcer-only and mixed paint with outer brim

Use the same 2×2 overhang and painted facets with a 4 mm outer brim at zero gap. One witness has only the enforcer and the other has both paint states. The three controls are the enforcer-only and mixed projects with brim disabled and the unpainted project with outer brim. Locate the copies by the disjoint slice-Z bands of the two rows and remapped X. Require positive Native Support, Support interface, and Brim extrusion on each copy of both witnesses. Check that each copy's ordered Support base moves differ from the corresponding copy in the unpainted brim control.

In official and seeded modes, require both painted brim witnesses to fail at `belt_printer: support` with empty output before admission. After admission, require both to match complete ordered saved-project CLI G-code using the existing producer and timestamp normalization. Require complete parity for all three controls at both stages.
