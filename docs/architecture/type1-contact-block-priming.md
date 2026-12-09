# Type1 contact block entry and priming

Port OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) `src/libslic3r/GCode/WipeTower.cpp::finish_block_solid` at lines 4187–4205 and 4217–4218 into `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/finish_block.rs`. The Type1 finish-block emitter already chooses the raster corner and direction from the layer index. Extend that emitter with the contact entry and priming sequence.

When tower interface features are enabled and a `Contact` block still starts at its original depth, move the raster start in X away from the tower center by the current filament's configured pre-extrusion distance. Clamp X against the shared printable bed bounding box translated by the negative tower position and rib offset. Use this position as the emitted block's start and as the starting point for calculating extrusion on the first raster row. Keep the existing raster corners as row destinations.

Use the current filament's resolved interface temperature (`WipeTower.cpp:2211–2219`) and the current layer's physical extruder. Emit `M109` before the raster only when the interface temperature differs from the normal nozzle temperature. Emit the configured pre-extrusion length plus 2 mm at feedrate 100 on every such full-block entry, including equal-temperature entries. For any interface-enabled `Contact` raster with different temperatures, emit the normal-temperature `M104` at the end of the raster, including contact blocks that already contain purge extrusion. Reuse Type1's writer and result-merging path.

Defer tool-change contact behavior, ramming and skip points (`WipeTower.cpp:3459–3488,5036–5042`). Type2 and top-surface-only tower returns are outside the slice.

## Public parity cases

Use the stock X1 Carbon 0.4 nozzle and 0.20 mm Standard two-cube Type1 project. Assign the second cube's caps to Support For PLA/PETG and its remaining surfaces to PLA Basic. Disable prime tower skip points to select the direct return path at `GCode.cpp:1226,1513–1518`. The contact raster at Z0.6 executes on a layer without a tool change.

- The enabled stock-filament case enters 10 mm farther out and prints the wait, 2 mm prime and temperature restore in that order.
- With the PLA interface and normal temperatures both set to 220 °C and configured pre-extrusion length 1.25 mm, the same offset entry prints a 3.25 mm prime without a temperature command in that raster.
- With the PLA pre-extrusion distance set to 250 mm, the entry reaches the right bed boundary at X256 and the first raster row extrudes from that entry position.
- Cover the support caps with interface features disabled, same-category PLA Basic/Matte caps with interface features enabled and disabled, and both materials assigned to whole cubes with interface features enabled and disabled.

Compare each complete ordered stream from the public API and installed CLI against official and seeded Native, ignoring only the generator metadata line. Keep motion, temperature commands, extrusion and estimator output in the comparison.
