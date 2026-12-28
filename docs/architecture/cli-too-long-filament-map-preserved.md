# Too-long filament map entries stay in the slice config

After applying the plate config and CLI overrides, Native normalizes the
filament map only when it is shorter than the filament count:
`OrcaSlicer.cpp:6973-6976` resizes missing entries with `1` and never
truncates a longer vector. Single-head machines then overwrite every entry for
the active filament count (`:6977-6980`). A plate map with more entries than
configured filaments therefore keeps those entries in the G-code config block
and through the grouping pipeline.

Ares normalized every CLI/plate map to `filament_count` entries and truncated
the tail. Slicing still succeeded for single-head layouts, but the exported
`filament_map` lost the extra entries (for example `1,1,1` became `1,1`),
diverging from Native's config and from the grouping input. The fix pads short
maps to the filament count and preserves too-long maps as Native does.

Native's default low-debug WipeTower path can abort on some too-long maps that
span both heads (exit 156 `WipeTowerIntegration` / empty-first-layer errors);
with `--debug 3` Native produces the same G-code as Ares with the preserved
map. That Native debug-level-dependent failure is not reproduced here.
