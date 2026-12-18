# Zero internal bridge speed falls back to the filament volumetric limit

Date: 2026-12-18
Status: accepted for the Group A4 G11 slice (TODO 246)

## Boundary

Upstream `GCode::_extrude` selects the role speed from
`internal_bridge_speed.get_at(nozzle).get_abs_value(bridge_speed)`
(`GCode.cpp:9542-9543`). That resolution can yield exactly `0` for either a
raw `0` float or a `0%` percent (`motion/options/build/region.rs:125-130` uses
the same `absolute(..., options.bridge_speed)` rule in Ares).

After the optional adaptive-volumetric minimum (`GCode.cpp:9569-9574`), the
extruder path replaces a zero selected speed with the filament volumetric
limit per unit of effective flow (`GCode.cpp:9576-9577`):

```cpp
if (speed == 0)
    speed = filament_max_volumetric_speed / _mm3_per_mm;
```

That fallback runs before the first-layer, slow-down ramp, and skirt overrides
(`GCode.cpp:9599-9646`) and before the later volumetric cap
(`GCode.cpp:9647-9650`), which caps any positive speed with the raw filament
volumetric limit over the same flow.

The Ares boundary is `PathProperties::speed` in
`crates/ares-core/src/project_slice/gcode_emit/motion/features.rs:155-199`.
It computes the role/base speed and then applies the layer/skirt overrides,
but has no zero-speed fallback. `motion/path.rs:172-177` then caps the zero
speed with `max_volumetric_speed / effective_flow_at_emission(...)`, leaving it
at zero, so Internal Bridge moves after the first layer emit `G1 F0` instead
of Native's `filament_max_volumetric_speed / _mm3_per_mm`.

## Included behavior

- Apply the zero-speed fallback to the resolved base speed before the
  first-layer, ramp, and skirt overrides, matching the upstream order.
- Reuse the existing `extrusion::effective_flow_at_emission` denominator
  (`GCode.cpp:9474-9506` equivalent, including print/filament/role flow ratios
  and mixed-sublayer flow) that `motion/path.rs` already uses for the
  volumetric cap.
- Keep the writer's existing `max_volumetric_speed` cap and all positive
  role-speed behavior unchanged.
- Cover both witness forms (`--internal-bridge-speed 0` and `0%`) with
  whole-G-code Native comparisons on `x1c-stock.3mf` in both lanes.

## Deferred

- Adaptive volumetric speed fitting (`filament_adaptive_volumetric_speed` /
  `volumetric_speed_coefficients`): the witness fixtures configure it off and
  Ares has no consumer for it in this slice.
- Non-finite nullable speed handling remains governed by
  `docs/architecture/2026-12-10-nonfinite-feedrate-error.md`.
- The separate `internal_bridge_flow` ratio in the effective-flow product is
  not modified here (the saved `x1c` and `mk4` fixtures use `1`).
