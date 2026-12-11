# Web: Custom-only OrcaSlicer reference for a first-run project open

## Problem

A first-run browser has only the Custom vendor installed. When it opens a Bambu Lab project whose file lacks keys that
the Bambu Lab system presets hold (`tests/parity/bbl-type1-tower/two-categories.3mf`, X1C), its G-code differs from
both OrcaSlicer reference lanes by thousands of lines: printer keys such as `extruder_clearance_dist_to_rod` and
`fan_direction`, per-filament values, the prime tower and the body moves.

The browser is not what differs from the GUI. The reference lanes run with every vendor installed, while the GUI with
only Custom installed has no Bambu Lab presets. This spec adds a reference lane in the GUI's install state and states
which Native source holds each line of the comparison.

## Upstream behavior

### GUI with only Custom installed

- **System presets.** The system presets are the vendors present in `data_dir/system`
  (`PresetBundle::load_system_presets`, `src/libslic3r/PresetBundle.cpp:3327-3340`). A vendor is the stem of each
  `.json` or `.opc` entry (`vendor_names_in`, `src/libslic3r/utils.cpp:2050-2059`). The GUI always installs Custom and
  OrcaFilamentLibrary (`src/slic3r/Utils/PresetUpdater.cpp:1063-1067`).
- **Opening the project.** `load_config_model` (`Plater.cpp:9622`) loads each project preset with
  `PresetCollection::load_external_preset`, over the default preset (`src/libslic3r/Preset.cpp:1095-1105`). Its
  `inherits` lookup returns `nullptr` when the parent system preset is not installed (`Preset.cpp:3053-3061`).
  Nothing is refreshed from a system preset, so a key the file lacks keeps the option default.
- **Filament keys in the slice config.** `PresetBundle::full_fff_config` composes the filament keys from every
  filament preset (`PresetBundle.cpp:5724-5760`):
  - a scalar comes from the first filament;
  - a vector takes one entry per filament (`:5741-5745`).

  Since each filament preset was loaded over the default preset, a key the file lacks holds one default per filament.
- **Variant keys.** `Print::apply` reduces the keys of `filament_options_with_variant`
  (`src/libslic3r/PrintConfig.cpp:10153`) to one entry per filament (`PrintApply.cpp:1452-1455`,
  `update_values_to_printer_extruders_for_multiple_filaments`, `PrintConfig.cpp:11855`). The other filament keys pass
  through to `GCode::append_full_config` as composed.

### Native CLI with full resources

- **Vendor lookup.** The CLI finds the vendor of a system preset by scanning `resources_dir()/profiles`
  (`PresetBundle::find_preset_vendor`, `PresetBundle.cpp:403-430`), then loads it from `data_dir/system` or the
  resources (`resolve_system_preset`, `:724-750`).
- **Opening the project.** It loads the project's printer and process over the default preset with that system preset
  as the base (`load_project_preset`, `src/OrcaSlicer.cpp:3163-3196`).
- **With full resources.** Bambu Lab is always found. The keys the file lacks come from the system preset (on the X1C
  fixture, 33 from `BBL/machine/fdm_machine_common.json` and `fan_direction = left` from the X1C machine), so the
  slice is not the GUI's.
- **Without Bambu Lab in `resources/profiles`.** The lookup fails and the CLI keeps the project's values: it warns at
  `OrcaSlicer.cpp:3184-3186`, and at `:2629-2633` and `:2670-2674` for the printer and process files.
- **Filament keys.** The CLI keeps the vector a project stores, or the option's single-entry default when the project
  lacks it. It does not compose one entry per filament as `PresetBundle.cpp:5741-5745` does. This is a route
  difference of the CLI that no resources choice removes.

### Resources location of each lane

- **Official lane.** The official AppImage resolves resources as `canonical(binary)/../resources`
  (`OrcaSlicer.cpp:8189-8193`).
- **Seeded lane.** The seed-replay oracle is an FHS build whose resources path is compiled in (`SLIC3R_FHS_RESOURCES`,
  `OrcaSlicer.cpp:8181-8184`).

## Trace on the fixtures

Per config line, browser against the Custom-only lane and the GUI's `full_fff_config` (preset-select probe, no vendor
besides Custom):

| fixture | browser = lane = GUI | browser = lane, != GUI | browser = GUI, != lane |
|---|---|---|---|
| X1C `two-categories.3mf` | 622 | 89 | 24 |
| H2C `h2c-0.8-right-tpu.3mf` | 630 | 94 | 15 |

- **browser = lane, != GUI.** These are slice-time values that `full_fff_config` does not hold yet:
  - the variant reductions;
  - `extruder_colour` (`GCode.cpp:8375`);
  - `filament_ids`, `filament_map_2`, `flush_volumes_matrix`, `independent_support_layer_height` and
    `filament_self_index`.

  The lane is their Native source.
- **browser = GUI, != lane.** These are exactly the keys of `Preset::filament_options()` (`Preset.cpp:1524`, `:1737`)
  outside `filament_options_with_variant`. Two cases explain the text forms:
  - `default_filament_colour` and `filament_dev_ams_drying_ams_limitations`: the GUI holds `["",""]`.
    `escape_strings_cstyle` quotes an empty string only when it is the sole entry (`Config.cpp:115-116`), so the GUI
    prints `;` and the CLI prints `""`.
  - `filament_prime_volume`: the GUI holds `45,45` and the CLI holds `45`.
- **Header and body.** On the Custom-only lane they are byte-identical to the browser, on both fixtures and in both
  lanes. `wipe_tower_y` (217.415 on X1C) is the GUI's reload clamp of the stored 220 (`GLCanvas3D.cpp:3654-3661`,
  `PartPlate.cpp:4057-4085`). The clamp depends on the tower depth, which follows the `45,45` prime volumes.
- **`thumbnails` on H2C.**
  - The file stores `48x48/PNG,300x300/PNG`.
  - The GUI reads the project config with `load_from_json` (`Format/bbs_3mf.cpp:2806`), which ends in
    `handle_legacy_composite` (`Config.cpp:1151-1153`). That call rewrites the value to the `", "`-joined form
    (`PrintConfig.cpp:10046-10075`), which the browser and both lanes print.
  - Only the preset-select probe's `full_fff_config` keeps the stored text, because the probe sets each option with
    `set_deserialize_strict` (`tools/chain-probe/preset-select.patch`).
  - `handle_legacy_composite` rewrites no filament option, so the comparison below does not depend on it.

## Ares boundary

The opened-project selection (`PresetBundle::load_config_model`) and slice config (`full_fff_config`,
`Print::apply`) are already ported in `ares-core` and reached by `ares-wasm`. This spec changes no core or browser code.
It changes the E2E reference only:

- `web/e2e/customOnlyOracle.ts` builds the Custom-only lane at runtime.
- `web/e2e/platerOracle.ts` can run a plate slice on that lane.
- `web/e2e/firstRunProjectOpen.spec.ts` holds the comparison.

## Custom-only lane

The lane is built at runtime, under the test run's temporary directory, from the pinned extraction of each lane. It
holds the GUI's install state: in `profiles/`, only the entries of the Custom and OrcaFilamentLibrary vendors, named
`<vendor>` or `<vendor>.<ext>`. The entries are copies; no profile file is edited, and nothing of it is committed.

- **Official.** A new AppDir:
  - `bin/orca-slicer` is a copy, because `scripts/orca-parity.sh` patches the interpreter of its per-job copy and a
    symlink would reach the pinned binary;
  - `resources/profiles` is the subset;
  - every other entry is a symlink into the pinned extraction.

  It runs through `scripts/orca-parity.sh` with its own `ORCA_JOB_APPDIR`.
- **Seeded.** The compiled resources path cannot move, so a wrapper stands in for `ORCA_REPLAY_BIN`. It:
  - enters a user and mount namespace (`unshare --user --map-root-user --mount --propagation private`);
  - bind-mounts the subset over `<seed-replay>/share/OrcaSlicer/profiles`;
  - checks that no Bambu Lab entry is visible;
  - execs the pinned binary.

  `scripts/orca-seeded-parity.sh` still applies the CPU pin and `setarch -R` around it.
- **Failure.** There is no fallback. If the namespace or the bind mount cannot be made, the wrapper exits non-zero and
  the slice fails with its stderr. The test neither skips nor falls back to the full-resources lane.
- **CI.** Ubuntu 24.04 restricts unprivileged user namespaces through AppArmor. The web shard setup alone sets
  `kernel.apparmor_restrict_unprivileged_userns=0` on its ephemeral runner, with the reason in a comment.

The full-resources lanes stay the reference for every route where Bambu Lab is installed.

## Comparison

Each line is held to one Native source, chosen by an upstream rule. No line of the comparison is substituted.

- **Keys held to the GUI.** The keys of `Preset::filament_options()` that are not in `filament_options_with_variant`.
  - Both lists are read at test time from the pinned source under `ORCA_SLICER_DIR`: `s_Preset_filament_options` at
    `src/libslic3r/Preset.cpp:1524` and `filament_options_with_variant` at `src/libslic3r/PrintConfig.cpp:10153`.
  - The test fails if either anchor is not on its cited line or a list parses empty.
- **Assertion 1, per lane.** The browser's normalized G-code equals the Custom-only lane's, with the config lines of
  the held keys taken out of both. The two must hold the same held keys.
- **Assertion 2.** Each held config line the browser prints equals the GUI's `full_fff_config` value, serialized as
  `ConfigOption::serialize` does (`Config.cpp:76-147`; the strings escaping at `:115-116`). The GUI must hold each key.

The lane runs keep the first-run route as it is: the plater's flush options are given to the CLI, and the
selected-preset lines are projected (`withGuiProjectOptions`, `withSelectedPresets`, `withoutCliGroups`, for the
project-local preset names the CLI rejects, `OrcaSlicer.cpp:2575-2620`). This spec adds no projected line.

## Included

- Two fixtures, X1C `two-categories.3mf` (the deferred route) and H2C `h2c-0.8-right-tpu.3mf` (the control), opened
  on a first-run browser and sliced on plate 1, compared in both lanes.
- The Custom-only lane for both lanes, and the CI setting it needs.

## Deferred

- **Other first-run comparisons** of projects that lack system-preset keys: moving each to this lane is a separate
  change.
- **The preset-select probe's `thumbnails` text.** The probe skips `handle_legacy_composite`. Rebuilding the probe is
  separate.
- **A whole-G-code witness of the GUI's filament vectors.** The plater export of a project-local selection is rejected
  by the CLI with -17, so no Native slice of the GUI config exists.

## Proof

`web/e2e/firstRunProjectOpen.spec.ts`, desktop project. For each fixture it opens the file on a first-run browser,
slices plate 1, and checks both assertions against the official and the seeded Custom-only lanes. It writes per
fixture:

- the browser's and each lane's normalized G-code;
- the held keys with the GUI's lines.
