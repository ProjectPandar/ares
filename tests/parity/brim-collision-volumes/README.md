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
