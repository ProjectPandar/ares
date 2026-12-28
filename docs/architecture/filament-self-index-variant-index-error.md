# Filament self-index variant table refusal

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

When a project has `extruder_variant_list`, the original builds
`filament_variant_index` with one entry per filament, initialised to 0, and
fills it only for self-index numbers it finds (`PresetBundle.cpp:6258-6269`).
A table that never names a filament leaves that filament's entry at 0. The
scatter loop then computes
`next_index = i < num_filaments - 1 ? filament_variant_index[i + 1] :
extruder_variant_count` and calls `ConfigOptionVector::set(other_opt,
filament_variant_index[i], next_index - filament_variant_index[i])`
(`PresetBundle.cpp:6379-6386`). The unsigned subtraction underflows when a
later filament has index 0 and an earlier one has a non-zero index (for
`nozzle-reader-clearance/{mixed,mixed-short-matrix}`: `8 - 0` is a huge
length), and `ConfigOptionVector::set` calls `values.resize(len, v)`
(`Config.hpp:493-499`), throwing `std::length_error` (`vector::_M_fill_append`).
The original window therefore refuses the project during `load_config_model`;
it does not clamp the table.

| Upstream | Behavior |
| --- | --- |
| `PresetBundle.cpp:6258-6269` | `filament_variant_index` defaults to 0 and only found self-indices are filled. |
| `PresetBundle.cpp:6379-6386` | Per-filament variant scatter uses `next_index - start` as an unsigned length. |
| `Config.hpp:493-499` | `ConfigOptionVector::set` resizes by that length; underflow throws a length error. |

## Ares destination

`crates/ares-core/src/profiles/project_selection/external.rs::load_external_filaments`
already builds the same `variant_indices` table (initialised to 0, filled by
the same self-index walk). It previously clamped `start` and `end` separately
with `.min(values.len())` and then sliced `values[start..end]`, which panics
with `slice index starts at 8 but ends at 0` on the same table. The fix checks
`start > end` and returns `SliceError::InvalidInput` with an explicit invalid
configuration message, matching the original refusal without clamping and
without a Rust panic. Valid tables (including `start == end`, which the
original produces as an empty vector) keep their existing slicing behavior.

## Included and deferred

Included: the two malformed tables from TODO 614 and every table with a
non-monotonic `variant_indices` range, on both native and wasm builds; the
existing count-mismatch refusal at `PresetBundle.cpp:6251-6255` is unchanged.

Deferred: any attempt to repair or reorder a malformed self-index table; the
original refuses it, so Ares refuses it too.
