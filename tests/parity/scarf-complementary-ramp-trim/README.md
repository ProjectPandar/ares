# Complementary scarf ramp trim fixtures

These unsliced projects use the same synthetic 6 mm oblique prism and
stock-derived Bambu Lab X1 Carbon 0.4 mm profile. They use fixed 0.2 mm
layers, one Classic outer wall, no arcs, and an unconditional external
scarf ramp of 10 mm with four steps.

Only the absolute `seam_gap` differs:

| Project | Gap (mm) |
| --- | ---: |
| `tie-positive.3mf` | `0.10953439510696565` |
| `tie-negative.3mf` | `0.10903370306566608` |
| `tie-median.3mf` | `0.1450835300392429` |
| `gap-zero.3mf` | `0` |

The CLI cases compare complete ordered G-code with runtime OrcaSlicer v2.5.0
output, normalizing only the generator banner.
