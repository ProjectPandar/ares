# Slice refusal order: process compatibility before plate selection

Upstream `OrcaSlicer.cpp` resolves presets and rejects an incompatible embedded
process at `:2999-3004` (`CLI_PROCESS_NOT_COMPATIBLE`, `-17`, Unix exit 239),
then validates the merged loaded config at `:4277-4284`
(`CLI_INVALID_VALUES_IN_3MF`, `-18`, Unix exit 238), and only later validates
the requested plate number at `:5291-5297` (`CLI_INVALID_PARAMS`, `-2`).

Ares already validates the saved config in `admit_invalid_plate` when the
requested `--slice N` is beyond the plate count, so the 20 invalid-value rows
now report 238 before the plate error. The process-compatibility verdict was
still skipped on that refusal path: `admit_invalid_plate` checked mixed slots,
then config values, then returned the invalid-plate 254, without consulting the
embedded compatibility verdict captured at load (`embedded_process_compatible`,
the same gate `state::load_project_source` uses). Two rows ending in 239
therefore returned 254 in Ares.

Fix: expose the captured compatibility verdict on `CliPresetProject` and check
it in `admit_invalid_plate` before the mixed-slot and loaded-config checks,
mirroring the upstream order `:2999-3004` before `:4228-4284`.
