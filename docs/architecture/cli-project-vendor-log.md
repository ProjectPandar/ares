# Saved project vendor diagnostics

## Native behavior

OrcaSlicer 2.5.0 resolves retained presets before it slices or exports a saved
project. In `src/OrcaSlicer.cpp:1820–1893` the filament IDs define the slots.
A nonempty interior cell of `inherits_group` supplies the system name for its
slot. The first and last cells belong to the process and printer. Groups with
fewer than two cells are ignored.

At lines 2379–2471, 2693–2817 a named machine replacement suppresses filament
refresh. Otherwise each nonempty name in an unreplaced slot is considered in
slot order, including repeated names and unused filaments. Apply the machine
specific conversion in `libslic3r/PresetBundle.cpp:5998–6004,6143–6155` first.
After compatibility checks, the retained printer and process follow in that
order (`OrcaSlicer.cpp:3000–3004,3167–3200`).

`PresetBundle::resolve_system_preset` first calls `find_preset_vendor`
(`PresetBundle.cpp:403–481,724–758`). This searches the exact name in the
resource vendor list for that preset type. User presets and `renamed_from`
entries do not establish membership. An exhausted search reports one error
per lookup, even when the project keeps all its values. Missing profile
directories and failures after a vendor hit take different paths.

## Rust boundary

Expose ordered, typed vendor misses through a core callback at CLI project
refresh. Use the original project names, supplied files and resource manifest
bytes. Keep file access and rendering in the CLI. The existing diagnostic log
writes `find_preset_vendor Could not find vendor for preset <name>` with a line
ending at the default error level. At warning level, follow each error with the
corresponding retention warning before the next lookup. Respect the existing
log destination and fatal-only filtering (`PrintConfig.cpp:13160–13171`,
`utils.cpp:158–200`, `OrcaSlicer.cpp:1524–1538,2805–2807,3182–3185`).

Report once per project load for selected and all-plate CLI slices and saved
3MF exports. Leave preset values, report data, G-code and web selection
unchanged. Other verbose messages, cache decoding and diagnostics for
malformed vendor resources are outside this change.

## Verification

Compare the CLI against live OrcaSlicer on saved projects with one, two and
three slots, inherited names, replacements and a vendor hit. Check exact log
bytes at error level, absence when suppressed, the warning pairs in order,
and the exit and outputs of each requested action. Generate any derived
inputs at test time.
