# Type1 flat ironing with zero area

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
accepts zero for `filament_tower_ironing_area` in
`src/libslic3r/PrintConfig.cpp:3436–3442`. In
`src/libslic3r/GCode/WipeTower.cpp:4356–4388`, `toolchange_wipe_new`
uses the flat-ironing flag, not the area, to choose the first purge
row's entry path. After retracting and backing up, it moves half the
ironing length toward the spiral center at F240, calls
`spiral_flat_ironing`, then moves the remaining ironing length at the
wipe feed before unretracting. This applies in either travel direction.
Only the spiral itself is skipped at zero area: the helper computes zero
turns and returns (`:1428–1435`). When flat ironing is off, the entry
instead covers the same distance in one travel at F240.

In `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/wipe.rs`,
make `entry` select those two travel shapes using the resolved flat-ironing
flag alone. The existing writer's `spiral_ironing` already emits no moves
for zero turns. Leave flag resolution, contact-layer ironing, purge pitch,
and all other tower paths unchanged.

## Public behavior

Compare full ordered Native, Ares API, and Ares CLI G-code with only the
generator banner normalized. Use the same synthetic two-slot X1 Carbon
0.4 mm project with stock PLA Basic and PLA Matte throughout:

| Gap wall | Flat ironing | Slot areas (mm²) | Entry behavior |
| --- | --- | --- | --- |
| On | On | 0, 0 | Two travels, no spiral for either slot |
| On | On | 4, 0 | Two travels for either slot; spiral only for the positive area |
| On | On | 4, 4 | Two travels and a spiral for either slot |
| On | Off | 4, 4 or 0, 0 | Single return travel after the backtrack; no spiral |
| Off | On | 4, 4 or 0, 0 | No gap-wall entry scrub |
