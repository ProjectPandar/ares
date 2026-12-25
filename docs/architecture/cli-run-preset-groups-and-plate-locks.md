# CLI run: preset group length and plate locks

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `OrcaSlicer.cpp:1893,2528-2529`: only a BambuStudio or OrcaSlicer project sets `filament_count`.
  For a project from another program it is the number of loaded filaments, also when the project
  stores more or fewer of them.
- `OrcaSlicer.cpp:3202-3205` creates `inherits_group` and `different_settings_to_system` when they
  are absent and gives both `filament_count + 2` entries. The G-code settings block writes this
  length, which can be shorter than the per-filament lists of the project.
- `OrcaSlicer.cpp:3850-3866` pads `filament_colour` to `filament_count` and rebuilds the flush
  matrix. The tool order uses the padded list.
- `OrcaSlicer.cpp:5688-5727`: the global arrange of the CLI skips only plates that the project
  locks. `ArrangeJob.cpp:346-354`, which also locks plates with their own print sequence, runs in
  the GUI only.

## Port

| Upstream | Ares |
| --- | --- |
| group creation | `project::domain::profile_input::overlay::identity_slots::inherits_group` |
| GUI plate locks | `plater::arrange_job::PlaterSession::arrange_job` |
