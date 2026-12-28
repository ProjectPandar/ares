# Mixed-filament prime-tower layer-height refusal

Status: Accepted slice note (no Ares repair needed).

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

The `mixed-filament-runtime/*` projects from TODO 614 store per-object
`layer_height` overrides of 0.16 / 0.12 mm while the opened process preset
refreshes `enable_prime_tower` to 1. `Print::validate` compares every object's
first-layer height and layer height against the first object (`Print.cpp:2500-
2525`) and refuses with `A prime tower requires that all objects have the same
layer height.` when a prime tower is active. The web session route and the
original plater share `Print::validate`; the original probe's full config has
`enable_prime_tower: "1"` and the original plater slice of
`mixed-filament-runtime/grid-3-split.3mf` exits 205 with the same message.

| Upstream | Behavior |
| --- | --- |
| `Print.cpp:2500-2525` | Prime-tower object layer-height validation. |
| `Preset.cpp:1090-1113`, `PresetBundle.cpp:5586-5595` | Unlisted process keys refresh from the selected system preset, setting `enable_prime_tower=1`. |
| Ares `print/validate/tower.rs:136-153` | Same shared validation and message. |

## Destination

No code change. The session route's refusal matches the original window; the
direct command-line slice succeeds only because the CLI keeps the project's
stored `enable_prime_tower=0` instead of refreshing it from the system process
preset. The wide session harness should record this class as an original
refusal with the source lines above, not as an Ares bug.
