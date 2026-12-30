# `--export-settings`: keep absent `filament_ids` empty

## Upstream boundary

`PrintConfig.cpp:3669-3671` declares `filament_ids` with an empty
`ConfigOptionStrings()` default. `OrcaSlicer.cpp:3593-3622,3670-3680`
populates `filament_ids` only while iterating loaded/refreshed filament
profiles; a saved project that embeds neither `filament_ids` nor a loaded
filament profile keeps the key absent, and the full-config export serializes
the empty default list (`[]`).

## Ares destination

`crates/ares-core/src/project/domain/profile_input/overlay.rs`
(`merged_profile_raw`) rebuilt both `filament_settings_id` and `filament_ids`
for `len = max(embedded_len, embedded_count, loaded_span)`. When a saved
project has `filament_settings_id = ["PLA"]` but no `filament_ids` and no
selected/loaded filament profile (`loaded_span == 0`), the loop still
fabricated one `""` slot for `filament_ids`. The loop now skips a key absent
from the embedded raw when no loaded filament occupies a slot; the embedded
`filament_settings_id` is retained and the absent `filament_ids` reaches the
full-config default completion as the empty list.

Included: the 3MF profile overlay's absent-key skip for
`filament_settings_id`/`filament_ids`.

Deferred: loaded/refreshed filament id propagation and variant mapping are
unchanged.

## Witness

`tests/parity/validation/print-volume-circle-sparse-input-read-failure.3mf`
and `...-no-brim-input-read-failure.3mf` with `--export-settings s.json`:
Ares emitted `"filament_ids": [""]`, reference `"filament_ids": []`.
