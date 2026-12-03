# Type1 zero-row ramming projects

The same-head projects come from `bbl-type1-tower/h2c-0.8-same-head.3mf`.
The stock archive supplies the 4 mm control. The derivatives change
`filament_change_length_nc` to 0.5 mm or 0 mm for both slots, or set
`filament_pre_cooling_temperature_nc` to zero at 4 mm and 0 mm.

The cross-head projects come from the H2C 0.6 and H2D 0.4 controls in
`type1-cross-head-ramming-rate`. Each derivative changes
`filament_change_length` to zero for both slots. All derivatives change
only `Metadata/project_settings.config`. All projects have two slots and
tower skip points disabled. H2D uses explicit toolchange XY.
