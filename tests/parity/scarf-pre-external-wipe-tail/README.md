# Pre-external wipe fixtures with scarf

The unsliced target is a synthetic 2 mm asymmetric ridge prism in a
stock-derived Bambu Lab X1 Carbon 0.4 mm project. It uses fixed 0.2 mm
layers, two Classic walls, no arcs, a rear seam, a 0.8 mm seam gap, and
an unconditional external scarf of 10 mm with four steps. Pre-external
wipe is enabled. On the rear ridge, the seam gap is longer than the
short terminal edge of the ordinary outer wall.

The controls each change one setting in `Metadata/project_settings.config`:

| Project | Changed setting |
| --- | --- |
| `zero-gap.3mf` | `seam_gap=0` |
| `scarf-off.3mf` | `seam_slope_type=none` |
| `wipe-off.3mf` | `wipe_before_external_loop=0` |

The CLI cases compare complete ordered G-code with runtime OrcaSlicer v2.5.0
output, normalizing only the canonical generator banner for these inputs.
