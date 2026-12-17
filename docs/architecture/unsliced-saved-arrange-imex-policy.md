# Saved arrange IMEX and filament sequence policy on unsliced 3MF export

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the CLI
global arrange is the `need_arrange` branch in `src/OrcaSlicer.cpp:5619-6093`.
That CLI path never constructs an `ImexArranger`, an `ImexArrangeInput`, or
plate IMEX zones: `src/OrcaSlicer.cpp` contains no IMEX name, and the only
IMEX arrange wiring is the GUI job `ArrangeJob::prepare_imex_zones`
(`src/slic3r/GUI/Jobs/ArrangeJob.cpp:605-629`, called at `:660`) and its
`ImexArranger imex(m_imex, params, bedpts)` use (`:744-746,773-776`). The IMEX
architecture record also places the CLI arrange in the GUI-only oracle
(`docs/architecture/web-plater-arrange-imex.md`, section A2c2).

After arranging, the CLI rebuilds plate membership from the arranged
`bed_idx` values through `PartPlateList::rebuild_plates_after_arrangement`
(`src/slic3r/GUI/PartPlate.cpp:8374-8405`), including recycling trailing
empty/non-printable plates on the saved-plate path. Saved 3MF output writes
the resulting plates: `_add_filament_sequence_file_to_archive` iterates
`plate_data_list` and writes one `plate_<idx+1>` object per plate
(`src/libslic3r/Format/bbs_3mf.cpp:8662-8690`, called at `:6859-6860`), while
`Metadata/model_settings.config` carries one `<plate>` record per resulting
plate and the loaded plate's metadata. On a saved project whose plate metadata
sets `imex_parallel_mode` to `mc-mirror` or `mc-copy`, the CLI therefore packs
both printable objects on the ordinary shrink bed of plate 1, keeps
`Metadata/filament_sequence.json` with only its loaded `plate_1` entry, keeps
plate 1's metadata (including `imex_parallel_mode`) and emits the ordinary
packer's object transforms in `3D/3dmodel.model`.

## Ares destination and scope

`PlaterSession::arrange_job` (`crates/ares-core/src/plater/arrange_job.rs`)
serves both the GUI arrange (`PlaterSession::arrange`, passing
`ArrangeOrigin::Gui`) and the CLI global saved-project arrange
(`arrange_cli_saved_project` through `arrange_cli_all_impl`, passing
`ArrangeOrigin::Cli`). Today it builds the `ImexArranger` input with
`imex::prepare_imex_zones` for both origins. For a saved CLI project with a
non-primary plate `imex_parallel_mode`, that feeds GUI IMEX zones into the
"arrange all" CLI job: the arranger fences the bed, adds a second bed with the
process-mode zones, leaves one instance on plate 1, puts the other on the new
plate, and emits `plate_2` in `Metadata/filament_sequence.json` and a second
`<plate>` record in `Metadata/model_settings.config`.

Keep the existing `ArrangeOrigin::Gui` behavior unchanged (including the GUI
`plater_arrange/imex.rs` expectations). For `ArrangeOrigin::Cli`, do not
prepare IMEX zones: pass an empty `ImexArrangeInput` to `ImexArranger::new`, so
the arranger has no beds, no keep-outs, no added plates and the ordinary shrink
bed shape, and `finish` leaves items untouched. The existing `zones` computed
for other CLI consumers (tower/extruder metadata) remain unchanged, and the
saved writers keep their existing plate and `filament_sequence.json` emission
rules.

### Included and deferred

- Included: CLI global saved `--arrange 1 --export-3mf` handling of saved plate
  `imex_parallel_mode` metadata (`mc-mirror` and `mc-copy`) and the resulting
  `Metadata/model_settings.config`, `Metadata/filament_sequence.json`, and
  `3D/3dmodel.model` contents.
- Deferred: GUI IMEX arrange changes, IMEX mode editing, IMEX slicing/viewer
  consumers, IMEX tower validation, the sliced export route, the selected-plate
  CLI arrange route, orient handling, inherited plain
  `Metadata/project_settings.config` differences, and archive members outside
  the existing export comparison rules.

## Verification

Use the two tracked IMEX plate-routing fixtures, each resaved once by live
Native with `--arrange 0 --export-3mf` so the input carries the loaded plate
metadata and `Metadata/filament_sequence.json`:

- `tests/parity/imex-plate-routing/iqex-mirror-primary-and-span.3mf` (plate
  metadata `imex_parallel_mode="mc-mirror"`)
- `tests/parity/imex-plate-routing/primary-and-span.3mf` (plate
  metadata `imex_parallel_mode="mc-copy"`)

Run Native and Ares `--arrange 1 --export-3mf` in the official and seeded
comparison lanes and compare the ordered archive members and payloads through
the existing export harness normalization (free object order inside
`Metadata/model_settings.config` object records and within the object-model
span). Before the change the Ares output adds `plate_2` to
`Metadata/filament_sequence.json` and a second `<plate>` record in
`Metadata/model_settings.config` and moves one object in `3D/3dmodel.model`;
after the change all members match Native. Keep the existing saved-arrange
cohort (including the trailing-plate recycling case
`tests/parity/partial-volume/second-plate.3mf`) and saved preview/auxiliary
cases in the verification run, along with the GUI IMEX session cases.
