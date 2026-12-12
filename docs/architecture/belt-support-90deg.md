# Belt support at a 90-degree rotation angle

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with rotation axis x, a 90-degree slice rotation angle,
and grid support enabled must slice through the CLI and emit the same
complete G-code stream as Orca, whether the shape needs support (the
cantilever fixture emits support and interface motion at 90 degrees)
or not (the cube fixture emits none, with or without the belt purge
tower enabled). Support at the existing 45-degree fixture angle is
already byte-identical and stays a control.

`admits_support_style` in `belt/support_admission.rs` carries an angle
term (`cos` above epsilon and `sin/cos` above epsilon) with no
upstream counterpart: upstream validation has no belt-angle support
condition, and every downstream belt-frame formula is defined at 90
degrees. This slice removes the angle term: the `cos` clause
unconditionally, and the shear clause if the 0-degree cantilever
witness below slices byte-identically without it.

## Upstream boundary

- `Print.cpp:2145-2163` (`Print::validate` belt validation): refuses
  only raft, draft shield, and brim with spiral mode. No belt-angle
  support refusal.
- `BeltTransform.cpp:94-103` (`belt_floor_shear`): the floor shear is
  `sin_a / cos_a` when `|cos_a| > EPSILON` and 0 otherwise, so at 90
  degrees the floor is flat by definition.
- `GCode/MachineFrameTransform.cpp:35-39`: `cot_a = cos / sin` with a
  guard only on `sin`; at 90 degrees `cot_a` is 0 and `inv_sin` is 1.
- `Support/SupportCommon.cpp:2197` clamps the build-plate tilt (a
  different setting, `build_plate_tilt_x/y`) to +-89 before `tan`; the
  belt angle never enters a `tan` in the support path. The support
  threshold angle is clamped separately at
  `Support/SupportMaterial.cpp:1471` (`min(thresh, 89)`), already
  ported, and is a config angle rather than the belt angle.

## Rust destination

- `belt/support_admission.rs` (`admits_support_style`): remove the
  angle term so admission depends only on the supported style. The
  remaining belt-frame sites already mirror upstream at 90 degrees:
  the floor filter in `belt.rs` (`BeltSlice::new`) drops the floor
  exactly when upstream shear is 0, and `belt/kinematics.rs` cotangent
  and `belt/back_transform.rs` rotation matrix are direct ports.
- `belt_print/purge.rs`: the 90-degree cube witness with purge and
  support enabled becomes a Native-compared parity test.
- `belt_print/normal_support.rs`: cantilever witnesses at 90 degrees
  (and 0 degrees for the shear clause) through the existing
  `fixture_on` edit pattern with one targeted
  `belt_slice_rotation_angle` edit.

## Remaining conditions and deferred upstream paths

- Angles near 0 and 180 degrees: if the 0-degree cantilever does not
  slice byte-identically with the shear clause removed, the shear
  clause stays and near-zero angles remain refused, deferred to the
  measured difference at those angles.
- Support generation differences at 90 degrees beyond the admission
  gate, if any witness shows one, are reported separately rather than
  absorbed into this slice.
- Negative volume with manual support and no enforcer, painted
  TreeStrong/Hybrid lateral second-used, the `slots == 1` arms,
  lateral landing layouts, and 3+ slots stay as they are.

## Verification

Native-compared parity tests in both reference modes: the cube at
90 degrees with purge and support enabled, the cantilever at
90 degrees with support and interface motion asserted, the
0-degree cantilever for the shear clause, and the 45-degree
cantilever control. The belt cohort runs in both modes against the
previous tip with no pass-to-fail changes.
