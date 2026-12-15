# Saved project diagnostics during STL export

Both `--export-stl` and `--export-stls` report the original project's preset
lookups and compatible machines. The same rules apply with `--repair`.
OrcaSlicer 2.5.0 processes the configuration before either action reaches
`export_models` (`src/OrcaSlicer.cpp`, lines 6398–6412).

## Original project settings

The 3MF loader recognizes the Bambu or Orca producer and reads the project
configuration (`src/libslic3r/Format/bbs_3mf.cpp`, lines 2042–2044 and
4160–4187). A model can have object metadata without project settings.
It can still export geometry and has no preset lookups or machine list.

`OrcaSlicer.cpp`, lines 1820–1896, reads the saved IDs and upward list.
Nonempty entries in `inherits_group` supply system names. The process is
first, the printer last and the filament slots in between. Lines 2793–2817
resolve unreplaced filaments in slot order, preserving duplicates and
skipping empty names. A named printer replacement skips the filament
lookups. Retained printer and process follow at lines 3167–3200.

`libslic3r/PresetBundle.cpp`, lines 403–481 and 724–758, logs an error
when no vendor lists the exact name for the requested type. The project
keeps its values. Use the CLI's existing log level and destination, including
`--debug 0` and `--logfile`. Each lookup occurs once per load, regardless of
the number of STL files written.

For ordinary exports the original system printer's BBL `machine_full`
file supplies the upward list if present. Otherwise keep the embedded
list. A replacement preset leaves this choice intact. The Linux
`result.json` writer emits `upward_compatible_machine` in order and omits
an empty list (`OrcaSlicer.cpp`, lines 2770–2773, 2820–2842, 3005 and 535–551).

## Rust boundary and verification

For one saved 3MF, use the core `UpwardMachineSource` for both projections.
Keep archive parsing, preset membership and machine selection in core.
The CLI supplies the original machine file and validated replacement
slots, routes records to `DiagnosticLog` and passes the list to `ResultJson`.
The placement, repair and mesh writers stay unchanged. Raw and plain
models, mixed inputs, explicit refresh and unrelated verbose messages
are outside this change.

Compare both actions against live Native resaves. Check optional log
bytes and order, suppression and redirection, the full report apart from
elapsed times, exit status, output inventory and STL bytes. Keep the
geometry-only name cases as controls.
