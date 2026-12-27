# Belt volume admission removal

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `PrintObjectSlice.cpp:170-175,482-513` slices every model part,
  parameter modifier, and negative volume; `PrintObjectSlice.cpp:497-510`
  subtracts each negative volume from its preceding regions in order.
- `PrintApply.cpp:1956-1959` creates one belt `PrintObject` per printable
  instance, so every placement carries its own modifier, cutter, and
  annotation geometry.
- `Support/SupportMaterial.cpp:923-936,1592-1597,1741-1762` subtracts
  support blockers and projects support enforcers independently of the
  volume count.
- `PrintObject.cpp:4378-4417` resolves per-part filament selectors, and
  `GCode.cpp:4641-4652,4710-4716` prints each by-object instance's layers in
  turn. There is no belt-printer volume-count refusal in `Print.cpp`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/belt/admission.rs`
- `crates/ares-core/src/project_slice/belt/volume_admission.rs` (removed)
- `crates/ares-core/src/project_slice/belt/support_admission.rs` (removed)

## Included

- Remove the `volumes` admission check, `volume_admission.rs`, and the
  remaining `support_admission.rs` helpers.
- Convert the support-enforcer and mixed-annotation refusal tests to Native
  comparisons, add parity coverage for single-placement enforcers,
  blocker+modifier, negative+blocker, and multi-slot part overrides, and keep
  the raft validation error (205) and no-model-part shared validation (206).
- Keep the upstream `Print.cpp:2145-2161` raft/draft-shield validation and
  spiral-vase brim check unchanged.

## Deferred

- No changes to `PrintObjectSlice` region subtraction or support projection
  geometry; the shared pipelines remain the implementation boundary.
