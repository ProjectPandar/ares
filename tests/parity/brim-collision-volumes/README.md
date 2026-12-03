# Per-extruder brim collision volumes

`j1-per-extruder.3mf` derives from the synthetic stock-derived Snapmaker
J1 input `../type2-tower-entry-z/j1-two-tools.3mf`. The two boxes keep
their respective logical filaments and are translated to X140–160,
Y55–75 and X144–160, Y115–131. The project uses 5 mm outer-only brims,
no prime tower, and a manual `[1, 2]` filament map. It retains the stock
dual-nozzle machine and PLA presets.

The project sets `bed_exclude_volume_mode` to `per_extruder` and has two
empty volume slots. The tests supply the same volume to either slot
without changing geometry or any other setting. Its footprint starts at
X161.5 so it intersects both brims but neither model.

Input SHA-256: `d6052281b7fd864ec2ffa37190b8a161e1bca221bd735f8cb75d4c322443be41`.

`j1-per-extruder-inner-only-empty.3mf` uses two copies of the mesh from
`../outer-inner-brim/rectangle.3mf`. It retains the J1 project presets
and tool assignments from `j1-per-extruder.3mf`. The rings sit at X140,
Y55 and Y115 with their bottoms on the bed. The tests put a rectangle
inside each hole and supply both rectangles to either tool's volume slot.
X143–145.5 and Y51–59 or Y111–119 cross the inner brims within the holes.

Input SHA-256: `108824164e6a9c86a5d742b7db3c7511641636871ed3e39993463788d92d6901`.
