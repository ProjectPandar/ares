# No-rotation belt slicing

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/BeltTransform.hpp:56–60` makes `None` inactive independently of the configured angle. `BeltTransform.cpp:20–45` builds an identity forward transform, and `BeltSliceStrategy.cpp:17–31` skips mesh rotation and shift. `GCode/MachineFrameTransform.cpp:11–31` separately disables machine-frame tilt for `None`, even when the configured angle is nonzero. Axis remap still applies in belt mode (`BeltTransform.hpp:50–54`, `BeltTransform.cpp:48–83`).

The absence of rotation does not remove the belt header. `GCode.cpp:4340` calls `BeltGCode::write_belt_header`; `BeltGCode.cpp:21–32` serializes the configured axis and writes the configured angles independently of transform activity. `PrintConfig.cpp:428–434,7729–7733` defines the enum tokens, including `none`.

## Rust boundary

`crates/ares-core/src/project_slice/belt.rs::admit` rejects `None` today. The emitter in `project_slice/gcode_emit/header.rs` then assumes that an admitted axis is X or Y and cannot write `none`. Admit `None` with a finite configured angle and serialize the enum as text in the existing belt header. Do not normalize the configured angle to zero, omit the header, or intercept the job with an error. The admission scaffold remains a boundary on upstream behavior, not a new transform.

The existing `BeltRotation::from_printer`, `belt/back_transform.rs::build_forward_transform`, and `belt/kinematics.rs::MachineFrameTransform::from_printer` already preserve the Native identity behavior for `None`. Leave them and the belt remap unchanged, as well as all X/Y admission checks and singular-remap rejection. Z mesh rotation and its floor handling are out of scope and remain inadmissible.

## Observable behavior

The standard synthetic belt placements and their stock IdeaFormer IR3 V2 counterpart slice with `belt_slice_rotation=none` and a configured 45° angle. The native and Rust outputs contain `none` and `45.0` in the belt header, include extrusion, and match as ordered G-code on official and seeded Native. The saved-project CLI is the public boundary; both lanes use installed profiles and the existing generator/timestamp normalization only.
