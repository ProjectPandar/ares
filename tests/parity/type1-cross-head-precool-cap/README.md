# Type1 cross-head precooling projects

The H2C 0.6 mm and H2D 0.4 mm controls are the matching projects in
`type1-cross-head-ramming-rate`. Both use two filament slots on distinct
heads, enable preheating, disable tower skip points, and leave the volumetric
ramming limit at fallback. The H2D has explicit toolchange XY.

Each derivative changes only `Metadata/project_settings.config`. It sets
slot 0 of `filament_pre_cooling_temperature` from 0 to 200 °C or 180 °C
and retains slot 1 at 0. The first outgoing slot 0 ramming row preserves
its X/Y/E while Orca caps its feed to allow cooling.
