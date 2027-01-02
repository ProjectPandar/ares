# Web imported project preset refresh

## Problem

A 3MF project opened in the web plater slices with the values the archive stores. OrcaSlicer's plater instead
refreshes, from each preset's system parent, every key that preset's own `different_settings_to_system` entry does
not list, and slices the refreshed config.

The web runs that refresh for the project it slices too, and then undoes part of it: the value the refresh has just
taken from the system preset is put through the load-time composite conversion a second time, so a key whose
canonical text is not the text the system preset holds slices with the rewritten form. A project whose machine entry
records one printer setting the user changed shows it:

| | `thumbnails` in the config block |
|---|---|
| the archive's `Metadata/project_settings.config` | `48x48/PNG,300x300/PNG` |
| the browser's slice of the opened project | `48x48/PNG, 300x300/PNG` |
| the project the browser saves | `48x48/PNG,300x300/PNG` |
| OrcaSlicer `--slice 0` on either project | `48x48/PNG,300x300/PNG` |

`thumbnails` is a printer option (`Preset.cpp:1626`) that the machine entry does not list, so the load must take it
from the machine's system preset, whose value is the option default `48x48/PNG,300x300/PNG`
(`PrintConfig.cpp:8598-8603`; no BBL machine profile sets the key). Loading the archive rewrites the stored text into
the canonical `", "`-joined form (`handle_legacy_composite`, `PrintConfig.cpp:10046-10075`, ported at
`crates/ares-core/src/project/raw_settings.rs:144-160`), and that rewritten text is what the slice emits. The option
is `coString`, so the refresh replaces the text (`:12189` compares the options, `:12193` assigns), while the dirty
check compares the two lists parsed (`Preset.cpp:4124-4132`, `:4159-4167`) and therefore does not record a
spacing-only difference as a change.

The refresh itself does reach every printer and process key the slot's entry does not list, and the browser's slice
carries those values already. What the second conversion can undo is confined to the keys that conversion touches,
and in the typed builder that is `thumbnails` alone (`crates/ares-core/src/options/project_settings.rs:115-127`,
`apply_thumbnail_composite`). So the witness is one line of the config block, and the fix is to stop rewriting a
refreshed value rather than to refresh more.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/slic3r/GUI/Plater.cpp:9622` loads an opened project's config through `PresetBundle::load_config_model`
  (`PresetBundle.hpp:590-591`, `is_external = true`), which splits it per preset slot in
  `PresetBundle::load_config_file_config` (`PresetBundle.cpp:6158`).
- `PresetBundle.cpp:6314` and `:6325-6328` take that slot's recorded changes,
  `project_different_keys(different_values[0])` for the process and `different_values[num_filaments + 1]` for the
  machine, and pass them to `PresetCollection::load_external_preset` (`:6299-6300`, `Preset.cpp:3028`).
- `Preset::load_external_config` (`Preset.cpp:1090-1118`) loads the slot over the collection default
  (`:1105`) and then calls `update_non_diff_values_to_base_config` (`:1113`,
  `PrintConfig.cpp:12139-12265`), which replaces every key the slot's list does not hold with the base system
  preset's value (`:12186-12194`).
- The list is **never empty**: `PresetBundle::project_different_keys` adds `ignore_settings_list`
  (`PresetBundle.cpp:5520-5532`), the four keys `inherits`, `print_settings_id`, `filament_settings_id` and
  `printer_settings_id`. So the guard at `Preset.cpp:1108` always holds, and a slot whose recorded entry is empty is
  refreshed too: what the entry buys is protection for the keys it names, not the refresh itself.
- `OrcaSlicer.cpp:3167-3194`, the command line's `load_project_preset`, calls the same
  `Preset::load_external_config` through the same `project_different_keys` (`:3179`), and then gates its write-back
  on `refresh_unlisted` (`:3190`), which `:2775-2779` sets only for `--uptodate` or a project with a non-empty entry
  in some slot. The filament arm at `:2781-2784` is its own refresh and does not speak for these two slots.

So the two upstream routes agree on every project that records a change anywhere, and differ only on a project whose
every entry is empty: the command line keeps the stored values, the plater refreshes the unlisted ones. The web
follows the command line, which is the reference every web comparison holds to.

## Destination

- **Core**, `crates/ares-core/src/project/domain/preset_refresh.rs:13-24`,
  `Project::apply_project_preset_selection`: the plater path, taken both by the project-load selection
  (`crates/ares-core/src/profiles/project_refresh.rs:83-93`, `select_imported_project_presets`) and by the slice's
  `Always` arm (`project_refresh.rs:300-308`), calls `apply_project_preset_refresh` with `retained_thumbnails`
  hard-coded `false` (`:19`). `apply_project_config` (`:42-67`) then picks `deserialize_refreshed_config` at
  `:55-59`, the loader whose visitor carries `apply_thumbnail: true`
  (`crates/ares-core/src/options/json_deserialize.rs:35-42`,
  `crates/ares-core/src/options/project_deserialize.rs:22-31`, `:82-84`), so
  `PrinterOptionsBuilder::normalize_present_thumbnails` rewrites the machine value the refresh has just written
  (`crates/ares-core/src/options/project_settings.rs:115-127`). Upstream converts once, at load, and refreshes
  afterwards, so the system preset's own text survives. That one argument is the defect.
- The command line's arm already carries the signal this path lacks: `preset::refresh` records that the machine's
  `thumbnails` was replaced (`crates/ares-core/src/profiles/project_refresh/preset.rs:132-140`, `:157`, `:184`),
  `apply_to_project` passes it on (`project_refresh.rs:313-322`), and `apply_project_config` then uses
  `deserialize_config_values`, which does not load another JSON file or rerun its composite conversion
  (`crates/ares-core/src/options/json_deserialize.rs:44-51`), because `OrcaSlicer.cpp:3193` copies the preset scalar
  after the JSON-load composite conversion. The plater path must report the same signal from
  `crates/ares-core/src/profiles/project_selection.rs:64-69`, `refresh`, and thread it through
  `apply_project_preset_selection`.
- The session, its slice input and the project's slice entry do **not** change:
  `crates/ares-core/src/plater/session/import.rs`, `crates/ares-core/src/plater/session/input.rs` and
  `crates/ares-core/src/project_slice/profile_entry.rs` are already correct. The imported-project slice does read
  the config the selection produced: its config block carries the system process's `enable_prime_tower` over the
  project's stored value in every shape, the shape where no entry records anything included.
- The refresh itself is already ported and already faithful per slot: the plater route protects the slot's own
  entry plus the same four bookkeeping keys (`crates/ares-core/src/profiles/project_selection.rs:128-137`), reaches
  `update_non_diff_values_to_base_config` through `collection.rs:139-164` and `variants.rs:9-65`, and compares each
  option as stored (`variants.rs:59`, `project_selection/config.rs:106-147`). Nothing in this slice changes it.
- The command line's own global gate (`crates/ares-core/src/profiles/project_refresh/preset.rs:48`, and the
  `Cli { uptodate }` arm of `apply_to_project`, `project_refresh.rs:309-323`) stays as it is: it is the CLI rule,
  not the plater's.
- No new wasm or worker API: the browser opens a project through the existing session entry and slices through the
  existing plater slice.

## Included

- The imported-project slice emits the per-slot refresh for the process and the machine, over the whole config
  block and the G-code body.
- The project the browser saves keeps the bytes it has today.
- The explicit-selection route is untouched: a project sliced after the sidebar selects a preset keeps taking that
  preset's values over the project's (`crates/ares-core/src/project/domain/profile_input/three_mf.rs:129-150`).

## Deferred

- The filament arm of the same refresh (`OrcaSlicer.cpp:2781-2784` and the filament loop after it, ported in
  `crates/ares-core/src/profiles/project_refresh/filament.rs`). The web's filament slots are a separate slice.
- `--uptodate` in the web.
- The all-entries-empty divergence is covered as a case below. The web follows the command line there, as every web
  comparison does, so the plater's own `full_fff_config` answer for that shape is recorded but not asserted of the
  slice.

## Verification

Public-API browser E2E over the installed-vendor catalog, one spec of four cases on one fixture, each case
comparing the browser's whole G-code against a Native reference.

The fixture is `tests/parity/bbl-eager-enforce/all-surfaces.3mf`: an X1C project with **one** filament, whose
process `0.20mm Standard @BBL X1C - Mine` inherits the installed system process
(`inherits_group`), whose machine is the system `Bambu Lab X1 Carbon 0.4 nozzle`, whose
`different_settings_to_system` entries are all empty, and which stores `thumbnails` as
`48x48/PNG,300x300/PNG`, the unspaced text the defect rewrites.
`web/e2e/projectPresetSelection.spec.ts:41-77` already drives the same fixture through the wizard, the import and a
slice, and records the Native premises: the `- Mine` process is not installed, so the parent is selected, and the
plater refreshes the unprotected `wall_loops` from it although every entry is empty.

One filament is part of the fixture's job: the body then carries no prime tower at all (`Print.cpp:5205`), so a
whole-G-code comparison is not spent on tower paths. An X2D project of the same four shapes was tried first and
could not serve: its refresh turns the prime tower on, and the browser's tower travel moves match neither Native
build, which is a divergence of its own and is recorded as a separate candidate.

Each case writes its own project by editing that fixture's `Metadata/project_settings.config`: the edited values,
and a `different_settings_to_system` of one column per slot, process first, then the filament, then the machine.

1. **A recorded printer change (the witness).** The process entry lists `wall_loops` at a value the system process
   does not hold, and the machine entry lists the printer note (`Preset.cpp:1627`), a setting that renders nothing
   and only echoes into the config block. The browser must emit the machine system preset's `thumbnails`, which the
   machine entry does not list, keep the note and the wall count it does list, and match the reference everywhere
   else.
2. **A clean machine entry (control).** Only the process entry lists a key; the machine entry is empty. The machine
   slot is refreshed all the same, because the list it is given always holds the four bookkeeping keys.
3. **A protected key (control).** The machine entry lists `thumbnails` at a value that differs from the system
   preset's as a parsed list, not only as text. The project's value must survive. This is the case that proves the
   fix stops rewriting a refreshed value rather than refreshing everything.
4. **Every entry empty (the divergent shape).** The fixture's own shape. The command line keeps the stored values
   (`OrcaSlicer.cpp:3190`, with `refresh_unlisted` false at `:2775-2779`) while the plater refreshes the unlisted
   ones, so the two answers differ here and the slice must carry the command line's. The rendered reference carries
   it, so the `thumbnails` line is compared like every other line.

**The reference.** All four cases take the plater's own load, not `--slice 0` on the project: the preset-select
probe (`tools/chain-probe/preset-select.patch`, built at `40ecc66f7`, `ARES_ORCA_PRESET_SELECT_BIN`) replays
`PresetBundle::load_config_model` on the case's project and reports `full_fff_config`, the config the plater slices
and saves (`web/e2e/presetSelectOracle.ts:30-32`, `:44-50`); `web/e2e/platerExport.ts:20-30` repacks that config
into the opened 3MF, and OrcaSlicer renders it. Case 4 needs that route, because the command line's global gate
would keep the stored values, and cases 1 to 3 use it too so that one route answers for the whole spec rather than
two routes whose agreement would itself need proving. The `thumbnails` a case expects is the value that reference's
own G-code carries, which is the command line's answer for the project the plater saved; `full_fff_config` is
recorded beside it as the session's own answer, which for an all-empty project is not the same text and is not the
oracle (`OrcaSlicer.cpp:2775-2779`, applied at `:3190-3193`).

A probe project entry may carry `path` instead of `options`/`version`: the probe then reads the file with the original's `Model::read_from_archive` and calls `PresetBundle::load_project_embedded_presets` with the loader's `project_presets` before `load_config_model`, in the window's `Plater::priv::load_files` order, so the project's own presets are present when the session steps run.

The declared adjustments:

- `web/e2e/platerExport.ts:94-109` `withoutCliGroups` drops the group lines the Native CLI prints for a config that
  does not store them, asserting every entry of a dropped line is empty (`PresetBundle.cpp:5776-5838`,
  `OrcaSlicer.cpp:3202-3205`).
- `thumbnails` is declared out of **case 4's** byte comparison, and of no other case's. The reference is the
  plater's config repacked into a 3MF and rendered, and that load runs the composite conversion over the repacked
  text again, while the write-back that would restore the preset's own scalar is gated off for a project that
  records nothing (`OrcaSlicer.cpp:2775-2779`, applied at `:3190`). On that shape the reference therefore carries
  the rewrite under test: its repacked config holds `48x48/PNG,300x300/PNG` and its G-code prints
  `48x48/PNG, 300x300/PNG`. `full_fff_config` answers for the line instead, and the rest of the config block and the
  whole body stay compared. Cases 1 to 3 compare the line: their entries are not empty, so the gate opens and the
  Native route prints the system preset's scalar, and case 3's protected value is kept by both routes.
- The one-colour prime-tower helper `withPlaterTower` (`web/e2e/platerExport.ts:158-189`) is **not** among them. It
  reconciles a `--load-filaments` reference, and this route passes `--slice` alone
  (`web/e2e/platerOracle.ts:164-173`), so `load_filament_count` is zero and the rule that turns the tower off and
  appends `enable_prime_tower` to the process column never fires (`OrcaSlicer.cpp:2531-2535`, `:4316-4343`).
  `normalize_fdm_2` clears the setting on both routes in any case (`PrintConfig.cpp:10478-10505`): a Native slice of
  the fixture prints `enable_prime_tower = 0` with an untouched `different_settings_to_system`, so the two sides
  agree on both lines with no adjustment at all.

Each lane is its own oracle: the official lane compares the browser against the official AppImage
(`scripts/orca-parity.sh`, `ORCA_APPDIR`), the seeded lane against seed-replay (`scripts/orca-seeded-parity.sh`,
`ORCA_REPLAY_BIN`), selected by `ARES_PARITY_LANE`, and no case compares one lane's browser bytes with the other
lane's reference. Each case keeps its own artifact directory, named for the case and the lane, so a failure that
restarts the Playwright worker destroys no earlier case's evidence, and records its outcome, the two `thumbnails`
values and the first differing lines.

## Failure modes and how each is ruled out

1. **The refresh reaches the slice but not the save, or the two disagree.** The reference of every case is the
   config the plater both slices and saves (`full_fff_config`, `Plater.cpp:20493`), so a slice that drifted from
   the save would differ from it; the save's own bytes stay covered by the existing `saveProject` specs.
2. **A listed key loses the user's value.** Case 3 lists a printer key whose value differs from the system preset's
   as a parsed list and asserts the project's value survives in the slice.
3. **An explicit sidebar selection stops overriding the project.** The existing preset-selection specs
   (`projectPresetSelection`, `presetSlice`, `projectPresets`, `saveProject`) run unchanged.
4. **The all-empty shape is quietly compared against the command line.** Every case names the plater probe as its
   reference; no case slices the project itself with the command line.
6. **A body divergence is read as a preset defect.** The fixture has one filament, so no prime tower enters the
   body; the X2D tower travel divergence is a separate candidate and is kept out of this slice.
5. **Plater edits or overrides are dropped.** The plate and object edits are applied after the refresh, and the
   plater specs that slice after an edit (`plateFilamentGrouping`, `multiPlate`, `plateLock`) run unchanged.

## Commits and acceptance

1. `docs(web)`: this document.
2. `docs(web)`: this document amended, after the first failing-first runs showed the slice already applies the
   refresh and located the defect in the rewrite that follows it.
3. `test(web)`: the four cases. Cases 1, 2 and 4 fail first on the `thumbnails` line, in both lanes; case 3 passes
   before and after, whole bytes included, as the protection it asserts already holds.
4. `fix(core)`: the plater's preset refresh keeps the system preset's text.

The gates are lint, web fmt, typecheck, the web unit tests, the fast checks, Rust fmt, the wasm and native clippy
runs and the Windows CLI clippy run, with the browser lanes in both the official and the seeded parity lane.
