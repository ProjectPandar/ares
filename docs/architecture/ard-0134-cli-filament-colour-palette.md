# ARD-0134: CLI `--filament-colour` without a project palette

## Decision

The palette-growth and flush-matrix rebuild at `OrcaSlicer.cpp:3855-3923` is
gated on the project config having a `filament_colour` option. When the only
palette is the CLI override and no project palette exists (zero loaded
filaments), the override still reaches the exported raw settings, but the
flush matrix keeps the full-config default and no support-count rejection is
run. The raw settings carry a load-local flag for this case; it is never
serialized.

## Upstream

- `OrcaSlicer.cpp:3851-3866`: `project_filament_colors_option` may be absent
  while `selected_filament_colors_option` exists; the rebuild block requires
  the project option.
- `OrcaSlicer.cpp:3516-3548`: `--uptodate` regenerates or empties
  `filament_self_index` for the current filament count, including zero
  filaments on a fresh STL.

## Scope

`ConfigOverrides::apply` marks a raw settings document whose palette was
created only by `--filament-colour` without growth. `prepare_palette` treats
that document as having no project palette, so `prepare_stl_settings_export`
keeps the typed default matrix. `export_cli_stl_settings` now forwards
`--uptodate` into the settings-export composition and refreshes
`filament_self_index` there.
