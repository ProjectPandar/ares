# Inherited `--load-settings` process bookkeeping

## Upstream boundary

This slice ports the OrcaSlicer v2.5.0 CLI bookkeeping for a process preset
loaded with `--load-settings` when the loaded process inherits a user or system
parent. It is a slice of `OrcaSlicer/src/OrcaSlicer.cpp`,
`OrcaSlicer/src/libslic3r/Preset.cpp`, and
`OrcaSlicer/src/libslic3r/PresetBundle.cpp`; it does not redesign project
configuration or slicing.

The `--load-settings` file loop resolves a file through the appropriate preset
bundle when it has an inheritance record. `OrcaSlicer.cpp:2118–2157` chooses
the system bundle for `from=system` and the CLI bundle for a user source, then
resolves the declared preset type. The loop invokes that resolver at
`OrcaSlicer.cpp:2238–2241`.

After resolution, Orca computes the process bookkeeping column with
`cli_different_settings` (`OrcaSlicer.cpp:2161–2203`). The rule is:

1. Find the process's resolved parent with
   `PresetCollection::find_preset2(parent_name, true)` (`:2187`).
2. Compare the resolved loaded process with that parent using
   `resolved.diff(parent->config)` (`:2192`). This is the common-option diff;
   the loaded process value is not compared against the embedded 3MF project
   value.
3. Remove preset identity, inheritance, and compatibility metadata
   (`:2193–2200`).
4. Serialize the remaining option names with
   `escape_strings_cstyle` (`:2201–2202`).

The process slot receives this value at `OrcaSlicer.cpp:3368–3380`; the
non-system loaded process uses `cli_different_settings` at `:3374–3376`.
The same parent-diff rule is represented by
`PresetCollection::dirty_options_without_option_list` in
`libslic3r/Preset.cpp:4242–4267`, and the full preset bundle collects the
edited process against its selected parent at
`libslic3r/PresetBundle.cpp:5586–5595`. The bundle removes stale bookkeeping
and stores the collected vector at `PresetBundle.cpp:5790–5840`.

## Current Ares cause

The accepted Native/Ares witness was rerun on Ares tip `e9ac639f4e` in both
official and seeded lanes. All four diagnostic cases were valid in both lanes:

| Case | Native header | Ares header | Normalized G-code |
| --- | --- | --- | --- |
| User process inheriting `root`, project `layer_height=0.2`, loaded process `0.21` | `"layer_height;enable_prime_tower"` | `enable_prime_tower` | one header line differs |
| Same inherited process, project `layer_height=0.21` | `"layer_height;enable_prime_tower"` | `enable_prime_tower` | one header line differs |
| Non-inherited `from=system` process, loaded `0.21` | `enable_prime_tower` | `enable_prime_tower` | identical |
| Plain project slicing without loaded settings | empty | empty | identical |

Both inherited cases report `layer_height=0.20999999344348907` in both
`result.json` files. Changing the embedded project value from `0.2` to `0.21`
does not change either header, so project 3MF precedence is not the cause.
The non-inherited system control produces the same header as Ares's inherited
route, which pins the cause to Ares's inherited-parent bookkeeping path: it is
not comparing the resolved loaded process against the inherited parent in the
Native `cli_different_settings` route. The `layer_height` value is therefore
absent from the chosen-parent common-key diff, while `enable_prime_tower`
remains in that diff. This is header bookkeeping only; no toolpath line or
slicing result differs.

The relevant Ares path is:

- `crates/ares-core/src/profiles/load_settings.rs:178–265` builds the direct
  load-settings catalog and composes the selected process and machine.
- `crates/ares-core/src/profiles/project_selection.rs:173–184` applies the
  full profile groups after selection.
- `crates/ares-core/src/profiles/full_fff_config.rs:43–85` computes each
  selected profile's `different` entry.
- `crates/ares-core/src/profiles/project_selection/groups.rs:187–236`
  chooses an inherited parent and turns the parent diff into the bookkeeping
  entry. `selected_parent` resolves the `inherits` value through the selected
  catalog records (`:190–204`), while `dirty_options` delegates to the typed
  common-key comparison (`:227–236`). The comparison itself is
  `crates/ares-core/src/profiles/project_selection/config.rs:59–102`.
- `groups.rs:162–168` then overwrites the raw
  `different_settings_to_system` group with that computed value. G-code emits
  the resulting raw value through
  `crates/ares-core/src/project_slice/gcode_emit/orchestration.rs:170–184`,
  `crates/ares-core/src/options/config_export/writer.rs:18–52`, and
  `crates/ares-core/src/options/config_export/full_config.rs:129–184`.

## Ported rule

For an explicit `--load-settings` process, Ares must retain the resolved
process configuration and its resolved inherited parent as separate values.
It must compute `different_settings_to_system` from the resolved process
against that parent, not from the project 3MF configuration and not from a
fallback selected system record. The result must:

- compare the same common typed options as Native;
- preserve `layer_height` when it is authored by the loaded process and differs
  from its inherited parent;
- remove `inherits`, preset identity, and compatibility bookkeeping keys;
- use the existing C-style string-vector escaping;
- leave the applied process value, project settings, result JSON, and toolpath
  unchanged; and
- preserve the existing non-inherited `from=system` and plain-project routes.

The inherited parent resolution must use the same source and identity semantics
as the `PresetBundle` resolution performed for the loaded file. It must not
turn a loaded user child into the non-inherited system comparison merely because
its project config already contains the same option.

## Verification boundary

Use the public Native and Ares CLIs, Native first, in both official and seeded
lanes. The focused witness is a user process with `from=user`, `inherits`, and
`layer_height=0.21`, loaded alongside a machine and filament preset. Compare
whole G-code after removing only the existing generator banner and compare
`result.json` status and values.

Retain these controls:

1. The same project with the process changed to `from=system` and no
   `inherits`; Native and Ares must match.
2. The same project sliced without `--load-settings`; Native and Ares must
   match.
3. The inherited process with the embedded project `layer_height` changed to
   the loaded value; the Native inherited header must remain unchanged, proving
   the bookkeeping is against the preset parent rather than the project.

The expected code slice is limited to the Ares load-settings profile-selection
and bookkeeping seam above. Vendor manifests, project preset refresh,
ordinary option parsing, and toolpath generation are deferred.
