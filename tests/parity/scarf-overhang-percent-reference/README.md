# Scarf overhang reference-speed fixtures

These unsliced K1 projects derive from `../scarf-role-speed/k1-external.3mf`.
They share a 200 mm/s outer wall speed, an external scarf, an 8 mm³/s filament
volumetric limit, and 65% for the first two overhang speed tiers. Only
`scarf_joint_speed` differs among the three projects.

| Project | Scarf speed | Purpose |
| --- | --- | --- |
| `percent-50.3mf` | 50% | Apply the percentage after the flow cap |
| `absolute-100.3mf` | 100 mm/s | Same initial scarf cap, but no percentage scaling in the estimator |
| `percent-100.3mf` | 100% | Leave the flow-capped overhang reference unchanged |

The CLI cases compare complete ordered output against live OrcaSlicer v2.5.0,
normalizing only the canonical slicer banner. See
[`scarf-overhang-percent-reference.md`](../../../docs/architecture/scarf-overhang-percent-reference.md).
