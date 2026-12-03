# Type1 cross-head ramming fixtures

The H2C 0.6 mm project uses two filament slots on separate heads and rack
nozzles. The H2D 0.4 mm project uses two filament slots on separate heads
and the defined-XY toolchange template from the cross-head timing study.
Both derive from stock presets with `prime_tower_skip_points=0`. The saved
projects give the Type1 tower return defined toolchange XY coordinates.

Within each pair only the outgoing slot's
`filament_ramming_volumetric_speed` differs. The control uses −1 and the
changed project uses 2 mm³/s. The parity tests check the first outgoing
ramming feed and compare the full ordered Native, API, and CLI output.
