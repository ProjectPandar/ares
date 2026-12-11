# Absent `--uptodate-settings` key semantics

Status is an accepted qualification specification. The candidate concerns the
Native refresh behavior for values absent from a supplied preset file. The
input source must represent a full system preset or a GUI-style user preset
with changed keys and `inherits`.

## Scope

The Native pin is OrcaSlicer v2.5.0-beta
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The Ares implementation is based on the squashed `origin/main` tip.

The public route is saved-project CLI slicing with `--uptodate` and
`--uptodate-settings`. The matrix covers a full system preset and an existing
GUI-semantics user inheritance fixture. It runs Native first in official and
seeded lanes, followed by Ares with the same project and refresh arguments.

The first machine key is `machine_start_gcode`. The project contains a saved
value. The source file cases contain an explicit replacement, an empty value,
and an absent value. The expected Native outcomes distinguish a project value
that is retained from a source value that is reset to the source default.

The second case uses the existing `load-settings-3mf` user inheritance fixture
route. Its user child process is saved with `from = user`, `inherits`, and the
child metadata required by the existing Native-first test. The parent and child
exercise merge resolution before refresh. This case checks a key present in the
project and absent from the child file.

## Existing Native-first evidence

The existing parity tests ran Native before Ares in both lanes.

- `cli_uptodate_refresh::machine_gcodes::empty_and_absent_source_scripts_are_distinct`
  covers an explicit empty source value and an absent source key while the
  project contains `SAVED` machine-start G-code. It verifies Native's empty
  source result and built-in default result separately.
- `load_settings_3mf_inherits::user_datadir::user_preset_process_and_filament_inherit`
  covers the existing GUI-style user process and filament child files with
  `from = user` and `inherits`. It compares Native and Ares whole-G-code output.

The existing tests establish the two mechanisms separately. The new public
matrix must combine the GUI-style inherited preset with the active
`--uptodate-settings` route and report the selected configuration values for
one project-present key and one project-absent key.

## Native merge boundary

Native enters the refresh path at `src/OrcaSlicer.cpp:L2539-L2545`.
It loads and classifies refresh files at `src/OrcaSlicer.cpp:L3164-L3200`,
materializes machine G-code defaults at `src/OrcaSlicer.cpp:L3239-L3244`, and
emits the refreshed configuration through `src/libslic3r/GCode.cpp:L6494-L6506`.

The CLI preset bundle is created at `src/OrcaSlicer.cpp:L2085-L2110`. User and
system files select their resolver at `src/OrcaSlicer.cpp:L2119-L2158`. The JSON
load call is at `src/OrcaSlicer.cpp:L2211-L2218`. Inheritance resolution is
performed by `src/libslic3r/Config.cpp:L866-L875` and the resolved child is
applied over the parent in `src/libslic3r/Preset.cpp:L881-L892`. The source
file's `from` and `inherits` fields therefore determine whether an omitted key
comes from the resolved parent or reaches the refresh default path.

Ares parses refresh files in `crates/ares-cli/src/native_refresh.rs`. Its
refresh loader now obtains user preset records through the same core source
catalog used by `--load-settings`, then applies the resolved child over the
refresh defaults while preserving full system preset behavior.

## Tests

Add public CLI parity tests under `crates/ares-cli/tests/orca_parity/` for both
official and seeded lanes. Native must run first in each case. The tests must
use existing full-system and GUI-style user preset sources, record the source
file shape, and compare selected configuration output for:

1. a key with a saved project value and a source value that is absent from the
   user child, and
2. a key with no saved project value and a source value absent from the user
   child.

The tests must include a refresh control with the same source represented as a
full system preset. They must compare the project-present, project-absent,
explicit-empty, and absent-key outcomes without creating a qualifying input by
hand-deleting a key from a new machine file.

## Deferred behavior

The separate `time_lapse_gcode` observation remains a follow-up candidate. It
can be included only after the GUI-style source path establishes whether its
absence reaches Native's machine default or the inherited parent value.
