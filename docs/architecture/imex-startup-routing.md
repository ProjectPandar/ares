# Route IMEX startup commands to physical heads

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) owns this behavior in
`GCode.cpp:4515–4562,11036–11052,11384–11469`. Its initial `set_extruder` installs
the logical filament in the writer and suppresses the generated selection command
in a resolved parallel mode. Mode and machine templates can supply their own
commands. Subsequent Span changes use the regular selection path.

Use the first print object’s resolved exporter mode (`GCode.cpp:4141–4221`) at
the Ares startup boundary in `gcode_emit/layer_gcode/startup.rs`. Keep state
installation in `gcode_emit/motion/tool_selection.rs` and suppress its generated
selection output at startup. Empty, Primary and unresolved modes use the
ordinary selection path.

In `gcode_emit/pressure_advance.rs`, address the printing filament’s PA to its
physical head using a bounded lookup in the effective `physical_extruder_map`.
At startup, iterate the other active physical heads in roster order
(`GCode.cpp:3386`). Resolve each filament via the plate head map, then the first
matching physical route (`IMEXHelpers.cpp:556–575`). Bound that result by the
loaded filament count and read PA from the slot’s filament variant. Keep the
adaptive PA state tied to the printing filament. Use the writer’s flavor-specific
physical addressing (`GCodeWriter.cpp:599–637`).

Public CLI comparisons cover template-free IDEX Copy and Mirror with two loaded
slots and IQEX MC Copy and MC Mirror with two printing slots. Compare ordered PA
and selection commands against both OrcaSlicer references. The IDEX Primary
two-colour case covers ordinary selection. The layer-two heater transition and
firmware-managed origin have separate source boundaries.
