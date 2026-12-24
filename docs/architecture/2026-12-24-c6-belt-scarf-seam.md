# C6: belt printers disable the scarf joint

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode.cpp:8552-8560`:

- `enable_seam_slope` requires `!m_config.belt_printer.value` in addition to
  the scarf type/wall role/layer checks. On a tilted belt the scarf ramp starts
  a layer height below the layer, which steps backwards along the belt axis
  into the previous layer's wall; belt printers therefore never emit it.

Included: the belt-printer gate on scarf seam construction. Deferred: scarf
geometry and other seam options, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/scarf.rs:43-57`
  `build` checks layer/index/role/steps/conditional eligibility but not the
  printer's `belt_printer` setting, so belt printers emit a scarf ramp.
- `MotionOptions` carries no belt flag; add the effective `belt_printer` value
  from `printer.remaining.belt_printer` in `motion/options/build` and require
  `!belt_printer` in `scarf::build` like the upstream condition.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c6_belt_scarf.rs` slices the
tracked `tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf` project
with `--seam-slope-type=all` in both lanes and compares complete G-code and
reports against Native. Before this change the belt printer emits a scarf ramp
and differs from Native.
