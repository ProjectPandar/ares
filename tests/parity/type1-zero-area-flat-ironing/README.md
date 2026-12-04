# Type1 flat-ironing entry travel

These inputs derive from [`../bbl-type1-tower/enabled.3mf`](../bbl-type1-tower/enabled.3mf),
which is also the unchanged flat-ironing-off control. It contains two
synthetic cubes with stock X1 Carbon 0.4 mm, PLA Basic, and PLA Matte presets.
Every archive member except `Metadata/project_settings.config` is unchanged;
the table lists the decoded values of the varied settings.

| Input | `prime_tower_skip_points` | `prime_tower_flat_ironing` | `filament_tower_ironing_area` |
| --- | --- | --- | --- |
| `enabled.3mf` | 1 | 0 | 4, 4 |
| `zero-flat-off.3mf` | 1 | 0 | 0, 0 |
| `stock-flat-on.3mf` | 1 | 1 | 4, 4 |
| `one-slot-zero-flat-on.3mf` | 1 | 1 | 4, 0 |
| `zero-flat-on.3mf` | 1 | 1 | 0, 0 |
| `stock-flat-on-gap-off.3mf` | 0 | 1 | 4, 4 |
| `zero-flat-on-gap-off.3mf` | 0 | 1 | 0, 0 |

The public parity cases compare the entire ordered G-code from live Native,
Ares API, and Ares CLI, normalizing only the generator banner.
