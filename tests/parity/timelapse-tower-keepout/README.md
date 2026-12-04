# Traditional timelapse position and Type1 tower

These projects use the stock A1 mini two-slot objects and settings from
[`traditional-timelapse-tower-layer/a1-mini-two-slots.3mf`](../traditional-timelapse-tower-layer/a1-mini-two-slots.3mf).
Each appends a comment to the stock `time_lapse_gcode` template to read the
selected position. The archive members other than project settings are unchanged.

| Project | Setting change from stock | Orca snapshot position |
| --- | --- | --- |
| `on-back-left.3mf` | None | `(129,152)` |
| `off-back-left.3mf` | `enable_prime_tower=0` | `(125,152)` |
| `on-left-near.3mf` | `wipe_tower_y=54` instead of `120` | `(125,152)` |

All three ask for a traditional by-layer snapshot with farthest-point mode off.
