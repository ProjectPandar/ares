# Belt auto brim with installed automatic support

## Decision

Admit a positive-width `Auto` brim when automatic support is enabled on a valid
X/Y tilted belt floor. Remove the literal `OuterOnly` requirement from
`crates/ares-core/src/project_slice/belt/brim/mod.rs::admits_support_brim`.
Do not add an Auto-specific allow-list or duplicate Native's brim fallback in
admission.

This is the smallest repair at the first mismatch boundary. Native's
`Print.cpp:2187–2190` warns that Auto, mouse-ear, and painted brims fall back to
an outer brim for the belt. `BeltBrim.cpp:494–524` computes the configured
width and treats `btAutoBrim` as an outer ring. The existing Ares geometry path
already emits the outer geometry for non-inner-only modes
(`belt/brim/geometry.rs:146–175`). The refusal currently occurs before that
path at `belt/brim/mod.rs:123`.

## Native ordering and clipping

Native generates support before the brim (`Print.cpp:3524–3537`). Its brim
collector clips against installed support-fill polygons
(`BeltBrim.cpp:403–435`), and the layer/prologue paths reuse those obstacles
(`BeltBrim.cpp:561–595`). Neither support style, placement count, nor
build-plate-only routing is inspected by that clipping boundary. Support style
aliases remain owned by
`Support/SupportParameters.hpp:208–221`; Ares continues to resolve them in
`support_material::style::resolve` during support generation.

The implementation must preserve the existing independent admission checks:

- X/Y tilted floor and valid tilt range (`Print.cpp:857–867`,
  `BeltBrim.cpp:438–448`, and Ares `enabled`)
- exactly one owner and one logical filament, with the existing supported
  filament bound
- no managed belt purge tower
- positive-width, non-`NoBrim` brim eligibility
- support enabled
- no enforced support layers
- existing general support, paint, geometry, owner, filament, and purge
  admission

Only the `options.brim_type == ProcessBrimType::OuterOnly` predicate is removed.
The existing `enabled` predicate still excludes No-brim. Brim mode selection
stays in the generator, including for other eligible modes; this is not an
Auto-only allow-list. Do not change brim width, brim filament selection,
support routing, warning text, or geometry generation.

## Test contract

Add public Rust API parity witnesses with CLI parity through the existing
`compare_combination` harness. Each witness runs Native, CLI, and public API
and compares complete ordered G-code after removing only the generator banner.
Run Official and Seeded Native lanes.

The witnesses cover the accepted Auto + automatic-support scope:

- Normal Default with three placements
- Snug with one placement
- Tree Default with two placements and model-rest routing
- TreeSlim with one placement and plate-only routing
- Organic with three placements and plate-only routing
- Hybrid with two placements and model-rest routing
- TreeStrong with two placements and plate-only routing

For every witness retain three controls: support-only, Auto-brim-only, and the
existing explicit Outer-only + support control. Controls must remain admitted
and match Native. The combined Auto + support witnesses must be the only
failing cases before the production change. Keep the tests in
`normal_support/brim/installed_support.rs` so the existing brim module remains
within its line limit.

## Explicit non-scope

Do not admit other remaining belt rejection sites in this slice. In
particular, spiral mode, contoured toolpaths, ±180° belt rotation, purge
eligibility, extra owners or filaments, and enforced layers are outside this
change. The existing paint predicates stay in place. Auto with unpainted
automatic support is the measured combination; the deletion does not claim
parity for every brim mode or paint combination that can reach generation.

## Sources

- Native OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`
- `src/libslic3r/Print.cpp:857–867,2187–2190,3524–3537`
- `src/libslic3r/BeltBrim.cpp:403–448,494–524,561–595`
- `src/libslic3r/Support/SupportParameters.hpp:208–221`
- `crates/ares-core/src/project_slice/belt.rs:187–188`
- `crates/ares-core/src/project_slice/belt/brim/mod.rs:101–124`
- `crates/ares-core/src/project_slice/belt/brim/geometry.rs:146–175`
