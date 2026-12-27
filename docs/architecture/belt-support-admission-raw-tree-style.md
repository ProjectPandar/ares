# Belt support admission removal and raw tree style Z shift

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `Support/SupportMaterial.cpp:923-936,1592-1597,1741-1762` subtracts support
  blockers and adds enforcer contacts without a belt-printer refusal.
- `Support/TreeSupport.cpp:1174-1178,1254-1260,1275-1282,1901-1955,2980-3029,2408-2524,3527-3541`
  dispatches tree styles across placements and landing modes.
- `PrintObject.cpp:5134-5145` checks the raw `support_style` value for the
  belt global-Z shift: only `Default` and `Organic` receive the shift.
  `SupportParameters.hpp:208-221` resolves `grid` and `snug` with a tree
  support type to the default tree (organic) generator, so those raw styles
  still produce organic supports but remain unshifted. The resulting height
  gap is reported by `GCode.cpp:2440-2467` as an empty-layer error (156).
- `BeltBrim.cpp:391-448,507-595` clips belt brim against installed support
  fills independently of the support admission predicates.

## Ares destination boundary

- `crates/ares-core/src/project_slice/belt/admission.rs`
- `crates/ares-core/src/project_slice/belt/support_admission.rs` (removed)
- `crates/ares-core/src/project_slice/belt/painted_support.rs` (removed)
- `crates/ares-core/src/project_slice/support_material/project.rs`

## Included

- Remove the `multi_placement_support` and `support` admission checks and
  their helper modules.
- In `support_material/project.rs`, decide the belt global-Z shift from the
  raw `support_style` (`Default | Organic`) instead of the resolved style.
- Convert tree-manual support refusal coverage to Native comparisons, add
  support-style and multi-placement tree parity tests, and add single/two
  placement `tree(auto)` + `grid`/`snug` rows comparing exit code 156 and
  warning message in both lanes.

## Deferred

- No support generator geometry changes; `raft_layers > 0` remains the
  official `Print.cpp:2145-2161` raft validation error (205).

## Painted facet frame follow-up

- `Print.hpp:506` defines support as active when `enable_support ||
  enforce_support_layers > 0`; `PrintObjectSlice.cpp:203-206` and
  `MultiMaterialSegmentation.cpp:2264-2275` project painted facets through
  `trafo_sliced()` independently of `enable_support`.
- `support_material/facet_projection.rs` therefore uses the belt
  `centered_transform` whenever `plan.belt_slice` exists, including
  `enable_support = 0` with `enforce_support_layers > 0` and painted enforcers.
