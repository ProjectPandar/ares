# Zero-angle belt slice rotation

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats a configured X or Y slice rotation within the identity-angle tolerance as inactive. `src/libslic3r/BeltTransform.hpp:56–60` defines the rotation predicate; `BeltTransform.cpp:20–45,121–133` returns identity and retains the original object height when rotation is inactive. `BeltSliceStrategy.cpp:17–31` then leaves the mesh transform alone. `BeltGCode.cpp:21–32` still serializes the configured belt axis and angle in the header; `BeltTransform.hpp:50–54` keeps belt axis remap enabled. `GCode/MachineFrameTransform.cpp:11–37` separately decides whether the effective machine-frame tilt is active.

## Rust boundary

`crates/ares-core/src/project_slice/belt.rs::validate` currently rejects the same finite identity angles that `BeltRotation::from_printer` already treats as inactive. Admit the finite X/Y identity-angle interval. Preserve the small-sine rejection for non-identity rotations and the non-finite-angle and singular-remap checks. The admission scaffold only limits the supported upstream path; it does not define new geometry or kinematics.

This change does not modify layer planning, forward/back transforms, machine-frame selection, configured axis remap, or output serialization. `none` and Z remain out of scope, as do additional support, brim, and purge combinations. The verified fixtures use coupled frame settings; there is no change to how decoupled configurations select their existing frame transform.

## Observable behavior

For each of the existing standard belt project and its IdeaFormer IR3 V2 stock-profile counterpart, slice identical synthetic cuboid placements with X at 0°, Y at 0°, and X at 45°. The zero-angle jobs must complete, keep their configured header axes and angles, and match Native's ordered G-code. The X45 result must remain equal to Native on the unchanged tilted path. The saved-project CLI is the public boundary under test. Run against official and seeded Native with installed profile resources and the existing generator/timestamp normalization only.
