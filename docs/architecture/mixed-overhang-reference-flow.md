# Overhang reference speed for mixed sublayers

Port the effective-flow input to the overhang reference speed in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on Ares `2c8cb3d364d9ebf551efa4c01c4df8028a8a389b`.

## Source and Rust boundaries

`GCode::_extrude` multiplies `_mm3_per_mm` by `m_sub_layer_flow_ratio` for a mixed sublayer (`src/libslic3r/GCode.cpp:9520–9523`). Its overhang branch then computes the inner- or outer-wall reference speed and caps it with `filament_max_volumetric_speed / _mm3_per_mm` (`GCode.cpp:9696–9708`). The flow is the same effective flow used for ordinary speed limiting and extrusion, not the nominal source-layer flow.

In `crates/ares-core/src/project_slice/gcode_emit/motion/`, `path.rs::emit_piece` already uses `extrusion.rs::effective_flow_at_emission` to cap the path speed. `overhang.rs::reference_speed` instead recomputes the nominal flow from the path properties. Replace that recomputation with the cap from the existing emission flow, including its mixed-sublayer multiplier. Keep nominal path speed, role and scarf selection, overlap sampling, interpolation, and layer scheduling unchanged. Support, tower geometry, and mixed-label ordering are not part of this change.

## Public parity

Use the towerless X1 Carbon stepped overhang with support off, a nominal 0.20 mm layer, and logical slot 3 split evenly between physical filaments 1 and 2. The configured inner wall speed is 300 mm/s and the physical volumetric caps are 21 and 22 mm³/s. At nominal Z 5.60 mm, Native emits two 0.10 mm inner-wall passes. The corresponding segments use `F9000` and `F14340` on each pass; unfixed Ares uses `F8100` and `F12660`, then `F8400` and `F13260`. The four feedrates are the only ordered differences after generator normalization.

Keep three single-option controls: disable overhang speed, lift the two physical volumetric caps to 100 mm³/s while keeping mixed sublayers, and disable mixed sublayers while keeping the authored mixed slot. The first two still print 0.10 mm inner walls on that layer; the last prints 0.20 mm walls. Require full ordered Native/API/CLI parity, normalizing only generator metadata, in official and seeded Native. Only the active capped sublayer case must fail before the fix. After the fix, verify all four, paired broader mixed/overhang/scarf and speed coverage, raw output across one and four cores, and unchanged raw output for the three controls.
