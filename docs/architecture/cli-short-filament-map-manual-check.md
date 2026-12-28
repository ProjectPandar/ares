# Short `filament_map` in manual mode

In the manual-mode printable check (`OrcaSlicer.cpp:6891-6907`) Native walks
the plate's used filaments and indexes the configured `filament_map` vector
for each used slot. A `filament_map` shorter than the used filament set makes
the original read behind the end of the vector: the result is undefined; in
practice this build reads a 0 entry and exits 188
(`CLI_FILAMENTS_NOT_SUPPORTED_BY_EXTRUDER`). A reduced reproducer is
`x2d_pla_other_layers_ascending_custom_order.3mf` with `filament_map = 2` and
`filament_map_mode = Manual`: Native exits 188, while Ares skipped every
missing slot through `.get(slot)` and sliced successfully.

Ares's `state/manual_filament.rs` deterministically treats a missing
`filament_map` entry for a used filament as unsupported by the mapped
extruder (when the corresponding `filament_printable` mask exists), matching
the practical exit behavior instead of reading out of bounds, while still
skipping a slot whose printable mask is absent, matching Native's
`values.size()` guard.

The CLI map must stay short through that check: Native only grows short maps
and resets single-extruder slots after the manual checks
(`OrcaSlicer.cpp:6973-6980`), so `apply_cli_filament_maps` must not normalize
it before the check; resolved-config preparation normalizes it afterwards.
