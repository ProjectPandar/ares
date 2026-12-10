# Zero-angle belt slice rotation

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats a configured X or Y slice rotation within the identity-angle tolerance as inactive. `src/libslic3r/BeltTransform.hpp:56–60` defines the rotation predicate; `BeltTransform.cpp:20–45,121–133` returns identity and retains the original object height when rotation is inactive. `BeltSliceStrategy.cpp:17–31` then leaves the mesh transform alone. `BeltGCode.cpp:21–32` still serializes the configured belt axis and angle in the header; `BeltTransform.hpp:50–54` keeps belt axis remap enabled. `GCode/MachineFrameTransform.cpp:11–37` separately decides whether the effective machine-frame tilt is active.

## Rust boundary

`crates/ares-core/src/project_slice/belt.rs::admit` currently rejects the same finite identity angles that `BeltRotation::from_printer` already treats as inactive. Admit the finite X/Y identity-angle interval. Preserve the small-sine rejection for non-identity rotations and the non-finite-angle and singular-remap checks. The admission scaffold only limits the supported upstream path; it does not define new geometry or kinematics.

This change does not modify layer planning, forward/back transforms, machine-frame selection, configured axis remap, or output serialization. `none` and Z remain out of scope, as do additional support, brim, and purge combinations. The verified fixtures use coupled frame settings; there is no change to how decoupled configurations select their existing frame transform.

## Observable behavior

For each of the existing standard belt project and its IdeaFormer IR3 V2 stock-profile counterpart, slice identical synthetic cuboid placements with X at 0°, Y at 0°, and X at 45°. The zero-angle jobs must complete, keep their configured header axes and angles, and match Native's ordered G-code. The X45 result must remain equal to Native on the unchanged tilted path. The saved-project CLI is the public boundary under test. Run against official and seeded Native with installed profile resources and the existing generator/timestamp normalization only.

# Half-turn belt slice rotation

## Upstream boundary

The belt slice rotation angle range endpoints are −180° and 180° (`PrintConfig.cpp:7735–7746`), also the endpoints of the GUI Advanced range. At a half turn the machine-frame tilt is inactive because the sine vanishes (`GCode/MachineFrameTransform.cpp:35–39`), while the belt transform still applies the rotation with cosine −1; its floor shear term vanishes only when the cosine vanishes (`BeltTransform.cpp:99–105`). Native slices the half-turn placements on both saved axes.

## Rust boundary

`crates/ares-core/src/project_slice/belt.rs::admit` currently rejects every finite X/Y angle whose sine is within tolerance, which removes the half-turn endpoints the GUI can save. Admit all finite X/Y angles; keep the non-finite-angle rejection. Layer planning, transforms, and serialization are unchanged: the existing small-sine guards downstream already mirror the upstream machine-frame and floor-shear conditions.

The half turn also exposes a near-zero first layer Z. On the ordinary layer-change path upstream writes the tags with `%g`: `GCode.cpp:6681` selects `; Z_HEIGHT: %g` for BBL printers and `;Z:%g` otherwise, and the HEIGHT writer at `GCode.cpp:6684–6685` writes `;%s%g` with the reserved height tag (the apron path at `GCode.cpp:6212` uses the same `%g`). The layer Z and HEIGHT tags therefore use the same six-significant-digit `%g` formatter as emitted motion (`motion::format::ostream`), which agrees with C `%g` over the tag value ranges (layer heights and cumulative Z, including near-zero negatives in exponent form).

## Observable behavior

Slice the standard belt fixture with X at 180°, X at −180°, and Y at 180°. Each job must complete, keep its configured header axis and angle, and match Native's ordered G-code in both lanes. The existing zero-angle and 45° cases remain the controls.
