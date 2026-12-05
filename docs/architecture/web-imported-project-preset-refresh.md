# Web imported project preset refresh

## Problem

A 3MF project opened in the web plater slices with the values the archive stores. OrcaSlicer's plater instead
refreshes, from each preset's system parent, every key that preset's own `different_settings_to_system` entry does
not list, and slices the refreshed config.

The web already runs that refresh for the presets it shows and for the project it saves, and not for the project it
slices. A project whose machine entry records one printer setting the user changed shows it:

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

The difference is one line of the config block here, but the refresh is not thumbnail-specific: it reaches every
printer and process key the slot's entry does not list, so a project saved before an option existed, or against an
older system preset, slices with stale values throughout.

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
follows the plater.

## Destination

- **Core**, `crates/ares-core/src/plater/session/import.rs:8-26`: the session keeps the model as the archive
  loaded it as its slice input (`:18`, `:25`), and applies the project-load selection
  (`crates/ares-core/src/profiles/project_refresh.rs:83-93`, `select_imported_project_presets`) to the model it
  publishes. The slice then reads the unrefreshed copy through `PlaterSession::source`
  (`crates/ares-core/src/plater/session/input.rs:20-29`, `ProjectInput::ImportedThreeMf`) and
  `Project::prepare_import_slice` (`crates/ares-core/src/project_slice/profile_entry.rs:84-90`). The imported-project
  slice must read the config that selection produced.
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
- The all-entries-empty divergence is covered as a case below but not changed: the web follows the plater, so its
  slice of such a project is compared against the plater's own load, never against the command line's.

## Verification

Public-API browser E2E, over the installed-vendor catalog, with each case comparing the browser's own G-code.

1. **A recorded printer change (the witness).** A project whose process entry lists its own key and whose machine
   entry lists a printer setting that renders nothing and only echoes into the config block, the printer note
   (`Preset.cpp:1627`). Oracle: OrcaSlicer `--slice 0` on the same project. Both upstream routes refresh here, so
   the command-line oracle is the plater's answer too. The browser must emit the machine's system value for
   `thumbnails`, which the machine entry does not list, and the same bytes everywhere else.
2. **A clean machine entry (control).** A project whose process entry lists a process key and whose machine entry
   is empty. The machine slot is still refreshed, because the list it is given holds the four bookkeeping keys, and
   the command line refreshes it too, because the process entry is non-empty. Oracle: OrcaSlicer `--slice 0` on that
   project.
3. **A protected key (control).** The same project with `thumbnails` listed in its machine entry at a value that
   differs from the system preset's as a parsed list, not only as text. Both routes must keep the project's value;
   the browser must too. This is the case that proves the fix refreshes what the entry omits rather than everything.
4. **Every entry empty (the divergent shape).** The command line keeps the stored values (`:3190`), the plater
   refreshes the unlisted ones, so `--slice 0` on the project is not an oracle for the web here and is not used.
   The oracle is the plater's own load: the preset-select probe
   (`tools/chain-probe/preset-select.patch`, built at `40ecc66f7`, `ARES_ORCA_PRESET_SELECT_BIN`) replays
   `PresetBundle::load_config_model` on the project and reports `full_fff_config`, the config the plater slices and
   saves (`web/e2e/presetSelectOracle.ts:30-32`, `:44-50`); `web/e2e/platerExport.ts:20-30` repacks that config into
   the opened 3MF, and OrcaSlicer `--slice 0` renders it. The comparison is therefore Native bytes from the plater's
   own load. `web/e2e/projectPresetSelection.spec.ts:41-77` already asserts this shape for one process key through
   the probe; this case adds the printer slot and the G-code bytes. Where CI does not provision the probe the case
   asserts the browser's value against the installed preset's value read through the public API, as the existing
   specs do, and the byte comparison runs where the probe is present.

Each case compares the whole config block and body, so every key the refresh moves is covered rather than
`thumbnails` alone; for this preset chain `thumbnails` is the only one that moves, while case 2 moves a process key
as well.

## Failure modes and how each is ruled out

1. **The refresh reaches the slice but not the save, or the two disagree.** Each case slices the opened project and
   saves it, and compares both against the oracle of that case.
2. **A listed key loses the user's value.** Case 3 lists a printer key whose value differs from the system preset's
   as a parsed list and asserts the project's value survives in the slice.
3. **An explicit sidebar selection stops overriding the project.** The existing preset-selection specs
   (`projectPresetSelection`, `presetSlice`, `projectPresets`, `saveProject`) run unchanged.
4. **The all-empty shape is quietly compared against the command line.** Case 4 names its oracle and takes the
   config from the plater probe; no case uses `--slice 0` on an all-empty project.
5. **Plater edits or overrides are dropped.** The plate and object edits are applied after the refresh, and the
   plater specs that slice after an edit (`plateFilamentGrouping`, `multiPlate`, `plateLock`) run unchanged.

## Commits and acceptance

1. `docs(web)`: this document.
2. `test(web)`: the four cases. Cases 1, 2 and 4 fail first on the `thumbnails` line; case 3 passes before and
   after, as the protection it asserts already holds.
3. `fix(core)`: the imported-project slice reads the selected config.

The gates are lint, web fmt, typecheck, the web unit tests, the fast checks, Rust fmt, the wasm and native clippy
runs and the Windows CLI clippy run, with the browser lanes in both the official and the seeded parity lane.
