# Type1 incoming-category purge gap projects

The projects come from the H2C 0.6 mm and H2D 0.4 mm cross-head controls
in `type1-cross-head-ramming-rate`. Each derivative changes only
`prime_tower_infill_gap` in `Metadata/project_settings.config`, from 150%
to 250% or 300%. H2C at 250% uses the unaligned gap. At 300% both
printers align the purge gap with the nozzle-change gap.

Both projects retain their two filament slots and disabled tower skip
points. H2D also retains explicit toolchange XY.
