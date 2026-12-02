# First-layer part-cooling fan override

## Source and destination

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), under
`src/libslic3r/`:

- `PrintConfig.cpp:4138–4153` defines `initial_layer_fan_speed` as a filament
  integer percentage (`-1` disables, `0` explicitly turns the fan off).
- `GCode/CoolingBuffer.cpp:760–875`, `CoolingBuffer::apply_layer_cooldown`:
  `change_extruder_set_fan` reads the setting by current extruder, not by the
  filament variant index used for min/max speeds. The override applies at
  `layer_id == 0` only when the value is nonnegative and
  `close_fan_the_first_x_layers <= 0`. It supplies the baseline and disables
  overhang, internal-bridge, support-interface and ironing fan requests on
  that layer, without changing the auxiliary fan. A positive closed-layer
  count takes precedence over the override.
- `CoolingBuffer.cpp:807–861` computes the normal time-based targets. With an
  active override, zero closed layers and `full_fan_speed_layer > 1`, the
  intermediate layers interpolate only the baseline and overhang targets
  from the first-layer anchor. For zero-based layer `i`, use the upstream
  float expression `anchor + (i / (full_fan_speed_layer - 1)) * (target - anchor) + 0.5`,
  then convert to integer and clamp as upstream does. The computed target is
  used without ramping from `full_fan_speed_layer - 1` onward. Fixed role
  speeds are not ramped; an unset internal-bridge speed still inherits the
  overhang request. Without an override, the existing ramp is unchanged.
- `CoolingBuffer.cpp:879–895,913–962,1069–1098` applies the same selection on
  layer entry and tool changes, and owns role dispatch and fan restoration.
  `GCodeWriter.cpp:1552–1585` preserves zero and applies the printer's minimum
  nonzero part-fan PWM when writing a command.

In `crates/ares-core/src`, the typed field already exists in
`options/filament_options/print_source.rs`. Use it in the existing
`project_slice/gcode_emit/cooling/initialize.rs::CoolingState::from_traversal`.
`options/part_cooling_fan.rs::PartCoolingFanRamp` owns baseline and overhang
ramp evaluation for the existing CoolingBuffer port. Apply the same layer
and active-tool selection in `project_slice/gcode_emit/cooling.rs` and
`cooling/role_fans.rs`. Keep part-role eligibility separate from the
closed-layer test for the auxiliary fan, and preserve existing writer,
resume and marker handling. The deferred markers remain an internal
transport for the upstream requests, not a new cooling policy.

## Scope

Include the hard override, its anchored ramp, and suppression of the four
part-fan role requests. Leave startup fan selection, auxiliary fan policy,
fan timing postprocessing and belt-band emission unchanged. Upstream's
`GCode.cpp:6155–6172` uses a layer-zero belt apron result as input to
CoolingBuffer; it does not read the option independently. The existing belt
band fan-off precedence (`CoolingBuffer.cpp:1073–1079`) still applies.

Defer `first_x_layer_fan_speed`: `PrintConfig.cpp:5714–5721` defines it as
an **auxiliary** fan percentage, and `GCode.cpp:3790–3793` exports it as a
custom G-code placeholder alongside the auxiliary ramp options. It is not
read by the CoolingBuffer branch; its template behavior is out of scope.

## Public parity

Add a behavior-named `orca_parity` case under `option_coverage/`. Export
`tests/parity/cube10.stl` on the stock Creality Ender-3 0.4 mm profile using
`OrcaRunner::export_case`. Verify the exported project has the requested
filament values, then slice it through the existing public API parity path
and compare complete G-code to Native with the unchanged comparator. Use
controlled fixture values for the target (min and max 80%, with the minimum
maintained on long layers) and exercise:

- A 40% override and `full_fan_speed_layer=4`, with no closed layers:
  layer-zero extrusion uses 40%, the next two layers use 53% and 67%, and
  the fourth uses the normal 80% target.
- A `-1` control with the same ramp: 20%, 40%, 60%, then 80%.
- A `0` override with the ramp disabled: first-layer extrusion is off and
  the next layer uses the normal target.
- A positive closed-layer count with the override set: the first layer
  remains off. Keep the selected profile's existing fan emission conventions.

Use modal part-fan witnesses over Native extrusion on the relevant layers
so startup and auxiliary commands cannot satisfy the assertions. Keep whole
G-code comparison for every case. The cube checks the layer baseline, not
role suppression. If an existing support fixture puts an interface on layer
zero, also witness the baseline through that role with the override enabled.
Confirm the enabled override exposes the missing behavior before the port,
then run the focused case and adjacent support/ironing fan parity cases
with both official and seeded v2.5.0 references and their canonical
reference flags. A skipped Native comparison does not count as a pass.
