# Check the retained process before exporting BBL settings

For a saved two-slot BBL-family FFF project, file `--export-settings`
with two explicit `--load-filaments` paths and no `--load-settings` keeps the
embedded printer and process. If the retained process names compatible
printers and the retained printer's system name is not in that list, report
process incompatibility without creating or overwriting the settings file.
An empty or absent list imposes no constraint in this branch.

## OrcaSlicer boundary

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/PrintConfig.cpp:6049` defines `printer_settings_id` as a
  scalar string. `src/libslic3r/Config.cpp:886–928,1008–1058` joins homogeneous
  string arrays before handing the result to the typed option. A one-element
  array therefore supplies its string as the printer ID; an array is not
  itself a compatibility error.
- `src/OrcaSlicer.cpp:1820–1823,1852–1889` reads the embedded printer ID and
  uses it as the system name when there is no inherited printer name. It
  reads `print_compatible_printers` at `:1895` and checks the supplied
  filament files at `:2420–2455`.
- With both machine and process retained, `:2958–2971` checks the embedded
  list when the full system configurations are unavailable. It accepts an
  empty list. An incompatible pair reaches `:3000–3004`, records
  `CLI_PROCESS_NOT_COMPATIBLE` with the message at `:211`, and returns `-17`
  (`src/libslic3r/Utils.hpp:60`, Linux exit status `239`). This happens before
  the settings save at `:6326–6334`.

## Ares seam and scope

Reuse the embedded-list predicate in
`crates/ares-core/src/project_slice/compatibility.rs` through `CliPresetProject`.
Read the original embedded ID, inheritance and allowlist, not a name chosen
by catalog refresh. Run it after the explicit filament-file checks and before
composing or writing settings. Propagate `SliceError::ProcessNotCompatible`
through the structured failure mapping already used by the CLI slice path
(`crates/ares-cli/src/failure/mapping.rs`).

Do not add a second predicate or catalog lookup. Preserve explicit-machine
or explicit-process export, the no-load catalog route, stdout export, and
non-BBL projects. The full-system-configuration branch and tolerance of
malformed JSON option arrays or strings are separate concerns; this check
does not change JSON decoding or saved-project import.

## Parity

Build a synthetic two-slot BBL-family archive with a single allowed printer
name and no inherited printer name. Replace only the printer ID. Using the
same explicit filament files, compare Native and Ares status and settings-file
presence for matching and mismatching names, as scalars and one-element
string arrays. A rejected pair must report process incompatibility and leave no
settings artifact. Under the same Native invocation, matching scalar and array
IDs produce identical settings, while both mismatching IDs exit `239`. Keep the existing whole-settings byte comparisons for
successful filament-only and other export routes. Run paired settings-export,
load-settings and CLI compatibility suites in both lanes.
