# Tool-change Z lift with zero retraction length

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `GCode::retract` (`GCode.cpp:10868-10870`) computes:
  `bool needs_lift = toolchange || (retract_length > 0. || use_firmware_retraction);`
- When `retraction_length == 0` and firmware retraction is off, ordinary travel retractions do not
  lift, while a tool-change retraction (`toolchange == true`) still lifts, changing the Z move and
  subsequent M73 timing order.

## Port

| Upstream | Ares |
| --- | --- |
| `GCode::retract` `needs_lift` | `project_slice::gcode_emit::motion::travel::lift::eager::needs_lift` |
| Type-1, custom-toolchange, timelapse, wrap and eager flush lift gates | `project_slice::gcode_emit::motion::travel` |

## Scope

- Included: gating eager lifts on `lift::needs_lift(state, toolchange)` across type-1, custom
  toolchange, timelapse, wrapping, and eager-retract flush callers.
- Deferred: deferred layer-start lift scheduling already uses its own retraction state.
