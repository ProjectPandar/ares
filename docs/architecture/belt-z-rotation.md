# In-plane Z rotation for belt slicing

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats a Z rotation outside the identity-angle tolerance as active mesh rotation, not physical tilt (`src/libslic3r/BeltTransform.hpp:56–70`). `BeltTransform.cpp:20–45` selects `UnitZ` and builds the forward rotation; `BeltSliceStrategy.cpp:17–31` applies it before slicing. This changes XY while preserving vertex Z. The vertex scan still applies ordinary Z lift when needed (`BeltSliceStrategy.cpp:53–79`), but the Z axis yields zero floor shear (`BeltTransform.cpp:90–110,181–189`), so it contributes no tilted floor or frame margin. The separate height estimate uses the rotated bounding-box corners and the zero-height plane (`BeltTransform.cpp:121–168`).

`BeltGCode.cpp:21–32` serializes the configured `z` token and angle. Its origin hook applies the same forward matrix (`BeltGCode.cpp:34–47`); the layer-offset computation takes the Z components of that transform (`PrintObjectSlice.cpp:995–1037`). The emitter uses the inverse rotation and then the configured remap (`GCode/BeltBackTransform.cpp:8–23`, `GCode/BeltKinematics.cpp:10–27`). `GCode/MachineFrameTransform.cpp:11–37` leaves machine-frame tilt inactive for Z regardless of the configured frame angle.

## Rust boundary

`crates/ares-core/src/project_slice/belt.rs::admit` currently rejects Z. If reached, `BeltRotation::from_printer` already recognizes an active Z rotation but `BeltRotation::forward` and the floor match in `BeltSlice::new` assume X/Y. Admit finite Z angles into the existing rotation predicate; keep non-finite angles and singular axis remaps rejected. Do not apply the X/Y small-sine restriction to a Z spin, which uses neither a tilted-floor shear nor a machine-frame divisor.

Use the right-handed XY rotation already represented in `belt/back_transform.rs::build_forward_transform` for the mesh-side forward transform. Keep normal geometry/placement and height handling, but represent the Z path as no `BeltFloor`, with no tilt margin. Do not treat active Z as the flat unrotated branch. `belt/kinematics.rs` already disables machine-frame tilt for Z, and `gcode_emit/header.rs` already serializes `z`; preserve both behaviors and the separate remap. X/Y and `none` transform and admission behavior are unchanged. No additions to support, brim, purge, or placement admission are part of this change.

## Observable behavior

Use the same synthetic cuboid at two off-origin placements in the standard and stock IdeaFormer IR3 V2 projects. Set `belt_slice_rotation=z` and the angle to 45°, leaving the configured nontrivial remap in place. In each Native stream, require `z` and `45.0` in the belt header before the configuration block, and an outer-wall motion with positive extrusion in the executable stream. The diagnosed Native Z jobs produce real extrusions and a different ordered motion stream from the same unrotated projects; whole-file comparison must therefore catch an implementation that substitutes `none`. Do not assert diagnostic motion counts.

Add the two saved-project CLI comparisons against official and seeded Native with pinned installed profiles. Retain the standard and stock X0, Y0, X45 and `none` at configured 45° controls; retain existing tilted-Y coverage in the belt suite. Compare ordered complete G-code with the existing generator/timestamp normalization, and check that the existing public rotation controls are byte-identical before and after.
