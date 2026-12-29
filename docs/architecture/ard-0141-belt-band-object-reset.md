# ARD-0141: Reset the belt fan band at each by-object copy

## Upstream source boundary

OrcaSlicer v2.5.5 `src/libslic3r/GCode.cpp:4740-4744` (v2.5.0
`GCode.cpp:4705-4709`): at the start of every by-object copy, after
`m_cooling_buffer->reset(...)`, `m_belt_in_band = false`. `m_belt_in_band`
(`GCode.hpp:974`) is the `GCode::_extrude` latch that emits
`;_BELT_BAND_START` / `;_BELT_BAND_END` when a point enters or leaves the
first-layer belt band (`GCode.cpp:9634-9645`, v2.5.0 `9585-9596`).
`CoolingBuffer.cpp:974-980,1066-1080` turns those markers into the fan-off
band (`M106 S0` / restore).

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/belt_bands.rs:76-107`
  (`EmitState::mark_belt_segment`) owns the corresponding
  `belt_in_fan_band` latch and writes the internal role-fan markers.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc:14-41`
  advances by-object phases and sends the per-object cooling reset.
- `crates/ares-core/src/project_slice/gcode_emit/cooling.rs:83-90` already
  clears `CoolingState::belt_fan_off` on `ResetForObject`.

## Decision

Reset `EmitState::belt_in_fan_band` to false when entering each new
by-object phase, after the transition and cooling reset, matching
`GCode.cpp:4744`. The cooling buffer reset alone is insufficient because the
GCode latch lives in the stage-1 emitter; leaving it true suppresses the
second copy's opening `_BELT_BAND_START` and the fan-off commands on its
belt-brim-only first layers.

## Included upstream behavior

By-object belt prints with a following copy emit the belt fan-off band on
the second copy's first layers even when the first copy ended inside the
band; belt-brim-only layers and ordinary object layers follow the same
markers as the first copy.

## Deferred upstream behavior

No change to the band-height calculation, cooling buffer fan logic or
single-object by-layer ordering.
