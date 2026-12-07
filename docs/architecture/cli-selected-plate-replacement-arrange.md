# Force arrangement on a selected 3MF plate with replacement presets

With OrcaSlicer or Bambu Studio 3MF input, `--slice N` for `N > 0` and
`--arrange 1` arrange the requested plate after applying presets supplied
through `--load-settings` or `--load-filaments`. The CLI emits
`plate_N.gcode` for the requested plate. With the arrange option omitted or
set to `0`, this case uses the saved placement.

## Native behavior

The reference is OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

1. The CLI composes the machine, process, and filament settings into
   `m_print_config` before handling arrangement.
   `src/OrcaSlicer.cpp:3227–3256`, `:3376–3406`, `:3510–3750`.
2. `--arrange 1` sets `need_arrange`. The CLI reads the selected plate's
   print sequence, selects the printable instances contained in or
   intersecting that plate, and treats instances on other plates as locked.
   `src/OrcaSlicer.cpp:5051–5066`, `:5679–5686`, `:5814–5847`.
3. The CLI configures `Slic3r::arrangement::arrange` with the composed
   settings, maps the resulting placements back to the requested plate, and
   applies them before slicing. `src/OrcaSlicer.cpp:5963–5984`,
   `:6009–6013`, `:6020–6034`, `:6058–6064`.
   `src/libslic3r/Arrange.cpp:1300–1337`.

## Rust destination

Forward the explicit force decision from `crates/ares-cli/src/direct_project.rs`
through its replacement-preset call to `CliPresetProject::slice_with_load_settings_processed`.
Use the existing replacement composition in
`crates/ares-core/src/profiles/entry/load_settings.rs` and apply arrangement
in `crates/ares-core/src/project_slice/state.rs` after the composed project
passes configuration validation and before preparing the selected plate for
slicing.

Reuse `arrange_cli_project_plate` in `crates/ares-core/src/plater/arrange_job/cli.rs`.
It prepares the selected plate's import scope and calls the existing
`arrangement::arrange` port with the project's effective settings. Slice the
arranged instances under the requested plate ID. The scope is arrangement
through the positive plate selector with replacement presets.

## Public verification

Derive a fixture from `tests/parity/custom-gcode-overview/two-plates.3mf` by
placing the second 10 mm cube at plate-local `(70,75,5)` in the saved build
transform. Set explicit inactive tower anchors `(15,220)` and `(65,80)` for
plates 1 and 2. Supply flat machine, process, and filament presets derived
from the fixture's preset values, using the same 220 × 220 mm bed. Use the
same 3MF and preset bytes on both engines.

```sh
--slice 2 --outputdir out --load-settings 'machine.json;process.json' \
  --load-filaments filament.json --arrange 1 retained.3mf
```

Exercise omission, `--arrange 0`, and `--arrange 1` in both the official and
seeded Native lanes. Require process and report success, `plate_index: 2`,
and `plate_2.gcode` as the sole G-code output. Compare complete ordered
`plate_2.gcode` using the existing producer and timestamp normalization.
The first outer wall is centered at `(70,75)` in both Native controls and
`(110,110)` with force. The forced case currently retains `(70,75)` in Ares
and first differs at the skirt travel.

Run the existing selected-plate force, retained bed-growth force, and
retained bed-growth global arrangement cases with their existing assertions
in both lanes.
