# Refresh a session's unlisted printer and process keys from its selected system presets

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), opening a project applies its embedded
configuration over the selected presets through `PresetBundle::load_config_file_config`
(`src/libslic3r/PresetBundle.cpp:6158`). For an FFF project that is not "published" it reads the saved
`different_settings_to_system` columns and resolves one preset per slot: print from column 0
(`:6314`), printer from column `num_filaments + 1` (`:6325`) and the filaments from their own columns
(`:6344`, `:6407`). Each slot goes through the local `load_preset` lambda (`:6290-6303`) into
`PresetCollection::load_external_preset` (`src/libslic3r/Preset.cpp:3028`), which calls
`Preset::load_external_config` with that slot's key set (`:3053`).

`Preset::load_external_config` (`src/libslic3r/Preset.cpp:1090-1118`) loads the preset over the
collection default so missing fields are filled in (`:1095-1105`) and then, when the slot's key set is
not empty, replaces every key the slot does **not** list as changed with its system parent's value:
`cfg.update_non_diff_values_to_base_config(*base_config, cfg_keys, different_settings_list, ...)`
(`:1113`, implemented at `src/libslic3r/PrintConfig.cpp:12139`). `PresetBundle::project_different_keys`
(`src/libslic3r/PresetBundle.cpp:5525-5531`) always adds `ignore_settings_list` to a column's list, so on
a project open that set is never empty and the refresh branch runs whenever the preset's `inherits`
resolves to a base. Selecting presets in the GUI is therefore not a replacement that skips the refresh:
the selected system preset is the source the unlisted keys are refreshed from.

`thumbnails` is where this shows. It is a scalar `coString` whose registered default is
`48x48/PNG,300x300/PNG` (`src/libslic3r/PrintConfig.cpp:8598-8603`), no BBL machine profile sets it, and
the comma-space spelling exists only because `PrintConfigDef::handle_legacy_composite`
(`src/libslic3r/PrintConfig.cpp:10046-10073`) reformats a non-empty list at JSON load
(`src/libslic3r/Config.cpp:1151-1153`). A key refreshed from the system parent therefore carries the
registered spelling, and `GCode::append_full_config` echoes exactly that
(`src/libslic3r/GCode.cpp:8370-8379`). The comparison upstream makes is between loaded options, not
archive strings (`src/libslic3r/Preset.cpp:1107-1114`).

The command line reaches the same rule by its own route, and that route, not the project-open chain
above, is what this slice is measured against. `src/OrcaSlicer.cpp:2774-2779` computes
`refresh_unlisted = up_config_to_date || std::any_of(...)` over the whole saved column vector, because a
project whose `different_settings_to_system` is missing or empty in every entry does not say which of its
values were changed: the save writes it that way both when its presets match their parents and when it
cannot find those parents, so only `--uptodate` then replaces stored values with system ones. The gate is
computed once for the whole project, not per slot. `load_project_preset` (`:3167`) composes the print and
printer slots through the same `Preset::load_external_config` and applies each composed value under the
keep rule at `:3190`:

```cpp
if (bookkeeping_keys.count(key) != 0 || opt == nullptr || (old != nullptr && (!refresh_unlisted || *old == *opt)))
    continue;
```

Without `refresh_unlisted` every key the project already carries is kept and only the keys it lacks come
from the system preset; with it, a key whose composed value differs from the project's is overwritten.

### The parity target for this witness

Every comparison in this slice is Native's command line on the project the browser saved, so the command
line's load semantics are the parity target and the project-open chain above is the context rather than
the discriminator. Two upstream facts complete it. A saved project's configuration is read by
`_BBS_3MF_Importer::_extract_project_config_from_archive` (`src/libslic3r/Format/bbs_3mf.cpp:2791`)
through `ConfigBase::load_from_json` (`:2806`), whose tail is the `handle_legacy_composite` call at
`src/libslic3r/Config.cpp:1153`, so a project's `thumbnails` already carries the comma-space spelling
when the keep rule sees it. A project whose column lists nothing in every entry therefore keeps that
spelling, while a project that lists any key takes the registered one, and that is the single byte this
slice's witness and control turn on.

This changes only how a project's unlisted values refresh. Explicit preset slicing continues to follow
`full_fff_config`, and that boundary is untouched here.

## Ares boundary

A plater session's slice carries a refresh, but takes the branch written for the command line's explicit
replacement. `profiles/entry.rs:279-320` builds the session's `ProjectSource` with
`refresh: Some(ProjectPresetRefresh { source: RefreshSource::Catalog { .. }, policy, .. })` and
`system_catalog: None` (`:314`), where the policy holds the session's selected presets. In
`profiles/project_refresh/preset.rs:149-157` the refresh returns before the machine and process pass
whenever that selection names a printer (or filaments) and the lookup is a catalog — the case the comment
at `:149` describes as "explicit `--load-filaments` replaces instead of refreshing". A session always
names its selected printer, so the pass that would adopt the system parent's value for an unlisted key
(the keep rule at `:132`, gated by `refresh_unlisted` at `:48`) never runs for a session, and the retained-thumbnails
decision the pass returns (`:138`) stays `false`.

The two other routes behave: the command line's slice refreshes through
`project_slice/source.rs:234-247` (`apply_direct_catalog`, which honours that decision), and
`project/settings_export.rs:41-66` refreshes the filament slots only.

The destination is the session's selection: refresh unlisted machine and process keys from the resolved
system preset, and carry the retained-thumbnails decision out of it, instead of treating a session's
selected presets as the command line's replacement inputs. The session slice entries that must observe it
are `plater/slice.rs:25-57`, where `system_catalog: None` sits at `:39`, and `:62-83`.

### Included and deferred

- Included: a session whose selection names presets that resolve in its catalog, on a project whose saved
  columns record at least one change — the state a save produces. Unlisted printer and process keys adopt
  the resolved system preset's value, with the existing protected-key, bookkeeping and G-code rules
  unchanged, and the retained-thumbnails decision carried to the config application.
- Unchanged: explicit replacement through the command line (`--load-settings`, `--load-filaments`) and its
  early return; the filament slot refresh and its ordering; the plater's own displayed preset composition,
  which `docs/architecture/cli-retained-preset-thumbnails.md` deliberately left on the load's spelling;
  flush volumes; the G-code writer; thumbnail generation and validation.
- Deferred: the project-open case with no recorded change in any column. Upstream's GUI refreshes there
  too, because `project_different_keys` never returns an empty set, while the command line does not, since
  `refresh_unlisted` is false. Every web comparison's reference is the command line, so this slice keeps
  the command line's gate and leaves that difference to its own slice.
- Deferred: the import and preset-switch paths, which compose their own refresh, and the saved project's
  own record of what each slot changed.

## Public verification

Through the browser's public surface, in both Native reference lanes. Open a one-plate, one-filament
BBL-family project whose machine column records one printer setting and whose other columns are empty,
slice its plate, save the project, and compare the saved project's Native slice with the browser's own
G-code byte for byte, with the existing generator-line normalization. The witness is the config block:
Native refreshes the unlisted `thumbnails` to the registered `48x48/PNG,300x300/PNG`, and before the fix
the browser keeps the load's `48x48/PNG, 300x300/PNG`, so the two differ by that one byte and agree after
it.

As a control in the same spec, a project with every column empty keeps the loaded spelling on both sides,
which is the deferred case above and must not change.
