# Type1 incoming parked retraction

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exposes `new_extruder_retracted_length` to the Type1 `change_filament_gcode` template. It is the incoming extruder's current retraction in millimeters, not a configured retraction distance or the outgoing filament's private counter.

| OrcaSlicer source | Ares behavior |
| --- | --- |
| `GCode.cpp:1382–1384,1470,1494–1508` | Publish the incoming filament's effective retraction in the Type1 dynamic config after the outgoing retract and before rendering the template or selecting the incoming tool. |
| `GCodeWriter.cpp:833–849`, `Extruder.hpp:66–68` | Return zero for an unknown filament. When sharing is enabled, resolve the incoming filament's physical extruder. Read the live axis if it is already active, or its parked shared axis otherwise. Without sharing, use the incoming filament's live or parked private retraction. |

Read the existing `motion::extruder_registry::ExtruderRegistry` and live writer state without activating the incoming tool or adding another tracker. The non-tower template path (`GCode.cpp:11245`) is outside this slice.

The H2C cross-head witness starts with an unused incoming head at zero and later observes the parked 2 mm retraction. The same-head witness observes the live shared 2 mm retraction even at the first change. Each witness has a saved-template control and a literal-zero comment control. All six inputs keep skip points disabled. The tests compare full Native, Ares API, and Ares CLI G-code.
