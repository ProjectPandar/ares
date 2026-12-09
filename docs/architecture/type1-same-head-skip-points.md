# Type1 return after a same-extruder nozzle change

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) disables perimeter avoidance for the return to a Type1 wipe tower after a same-extruder nozzle change. This applies even when the process enables `prime_tower_skip_points`.

| OrcaSlicer source | Ares behavior |
| --- | --- |
| `WipeTower.cpp:3499–3506,3804–3809` | Capture whether the emitted nozzle change crosses physical extruders using the planner's existing `same_extruder` predicate. Carry the value on `type1::result::NozzleChange` along with its G-code. |
| `GCode.cpp:1115,1226–1227` | Suppress perimeter avoidance when a nonempty nozzle result is present in a multi-nozzle configuration and the result describes a same-extruder change. In all other cases use the configured setting. |
| `GCode.cpp:1449` | Set `wipe_avoid_perimeter` in the Type1 change template from the effective value. |
| `GCode.cpp:1513–1518,1519–1551` | Use the same value to select direct return or the existing routed return. |

The H2C witnesses pair a same-extruder nozzle change and a cross-extruder change with skip points enabled and disabled. Each change template records the effective value and emits an explicit XYZ move so the routed Native case has initialized coordinates. Each case checks the Native change block and compares complete Native, Ares API, and Ares CLI output under the parity harness.
