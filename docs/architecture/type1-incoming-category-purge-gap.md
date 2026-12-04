# Type1 incoming-category purge gap

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
plans a purge gap and a nozzle-change gap per filament category in
`src/libslic3r/GCode/WipeTower.cpp:4693–4768`. When the aligned gap branch
applies, the two gaps are equal and the purge gap can differ from the
global perimeter plus the configured infill-gap increment.
`get_block_gap_width(tool, false)` selects the purge gap, falling back to
the normal perimeter width when the category is absent (`:5535–5545`).

`tool_change_new` selects the incoming filament before calling
`get_next_pos` (`:3526,3555`). `get_next_pos` uses the incoming category's
purge gap times the layer spacing to offset the start on odd tower
layers (`:2238–2255`). `toolchange_wipe_new` uses the same pitch for
non-solid layers after the first. Solid wipes and first-layer wipes
continue to step by the normal perimeter width (`:4264–4268,4410–4426`).

Ares already reserves depth using `CategoryGap::wipe` in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/plan.rs`.
Use this planned incoming category gap in `tool_change.rs` for the
purge entry and in `wipe.rs` for the eligible row connectors. Remove the
global gap from these two consumers without changing category planning,
outgoing nozzle-change pitch, or the solid and first-layer stepping
rules. The wall-skip consumer (`WipeTower.cpp:3444–3451`, Ares
`type1/wall_gaps.rs`) is deferred.

## Public behavior

Compare full ordered Native, Ares API, and Ares CLI G-code with only the
generator banner normalized. Use stock-derived, two-slot cross-head rib
tower projects with tower skip points disabled and explicit H2D toolchange
XY. Vary only `prime_tower_infill_gap`:

| Project | Infill gap | First later non-solid purge approach Y | Purge row pitch |
|---|---:|---:|---:|
| H2C 0.6 mm | 250% | 238.955 mm | 1.875 mm |
| H2C 0.6 mm | 300% | 241.907 mm | 2.700 mm |
| H2D 0.4 mm | 300% | 243.557 mm | 2.000 mm |

The 250% H2C control has not reached the aligned category-gap branch.
The two 300% cases require the category gap in both the approach and the
ensuing zigzag; the connector extrusion must follow the longer step.
