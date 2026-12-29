# CLI `--ensure-on-bed` project-input carriers

`OrcaSlicer.cpp:6272-6281` grounds every object after transforms and
arrangement, before slicing actions, when `--ensure-on-bed` is given. That is
independent of whether the 3MF is a plain model or a saved project, whether
presets came from `--load-settings`/`--load-filaments`, and whether the action
is `--slice`, `--export-3mf` with slicing, or an export/info route that loads
through the same placement pipeline.

Ares carries the option in `SlicerContext::cli_ensure_on_bed`. Several
project-entry paths dropped it while constructing the internal project input:

- `profile_entry::cli_loaded_input` (used by `CliPlatesSettings::Files` for
  loaded presets in `--slice` and by sliced-export replacement) hardcoded
  `ensure_on_bed: false`. It now takes the context value.
- `profile_entry::load_profile_slice` checked `ReplacementCliBytes` but not
  `SavedCliBytes` on the final grounding gate; both carriers now honor it.
- `state::load_project_source` checked `SavedCliBytes` but not
  `ReplacementCliBytes` on the final grounding gate; both carriers now honor
  it.

`--export-3mf` without slicing, `--export-stl`/`--export-stls`, and `--info`
already forward the flag through their own option records; the matrix covers
them alongside slicing. Non-BBL load-time grounding and the BBL-family rule
from the previous change remain unchanged: `--ensure-on-bed` is the explicit
action-loop grounding at `:6272-6281`, not unconditional load grounding.
