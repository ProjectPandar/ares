# Plain 3MF printer compatibility reads the embedded identity before CLI overrides

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

For a saved 3MF sliced without `--load-settings`, the CLI applies
`--printer-settings-id` after the embedded printer compatibility decision. The
decision accepts the saved project when its embedded
`print_compatible_printers` list is empty or contains the embedded printer
system name; a CLI override of `printer_settings_id` does not change that name.

## OrcaSlicer boundary

- `src/OrcaSlicer.cpp:1820`: after reading `Metadata/project_settings.config`,
  the embedded `printer_settings_id` becomes `current_printer_name`.
- `src/OrcaSlicer.cpp:1846-1889`: the printer slot of the embedded
  `inherits_group` vector supplies `current_printer_system_name`; an empty or
  absent printer slot falls back to `current_printer_name`.
- `src/OrcaSlicer.cpp:1895`: `print_compatible_printers` is read into
  `current_print_compatible_printers`.
- `src/OrcaSlicer.cpp:2955-2967`: with both machine and process embedded,
  compatibility is membership of `current_printer_system_name` in
  `current_print_compatible_printers`; an empty list is compatible.
- `src/OrcaSlicer.cpp:3000-3004`: an incompatible pair records
  `CLI_PROCESS_NOT_COMPATIBLE` and exits `-17`
  (`CLI_PROCESS_NOT_COMPATIBLE` message at `:211`, `Utils.hpp:42`; POSIX
  status 239).
- `src/OrcaSlicer.cpp:4137-4139,4158-4168`: command-line option overrides
  (`m_config`/`m_extra_config`) are applied to `m_print_config` only at `:4168`,
  after the embedded identity and compatibility values were captured and after
  preset loading (`:2198,2244,2304,2561,2644`). A `--printer-settings-id`
  override therefore cannot alter the compatibility decision or the
  preset-selection identities; it only changes the final configuration used for
  slicing and the emitted configuration block.

## Rust destination

- `crates/ares-core/src/project/domain/documents.rs` `ProjectDocuments`: carry
  the embedded compatibility verdict computed from the loaded project settings
  before CLI overrides merge.
- `crates/ares-core/src/project/load.rs:232-249` and
  `crates/ares-core/src/project/load/archive.rs:180-183`: compute the verdict
  beside the existing `embedded_post_process_nonempty` capture with the existing
  `project_slice::compatibility::reject_incompatible_process` predicate, using
  the raw settings before `resolve`/`request.overrides.apply` merge CLI
  overrides.
- `crates/ares-core/src/project_slice/state.rs:105-113`: plain CLI load rejects
  with `SliceError::ProcessNotCompatible` only when the captured embedded verdict
  is incompatible. `compatibility.rs:15-27` and `:248-255` keep the embedded-list
  predicate and inherit-resolved system-name rule unchanged.

## Included and deferred behaviour

Included: plain saved-3MF slices (BambuStudio-family archives, any printer
vendor) with CLI `printer_settings_id` overrides, including empty values and
names outside the embedded list; matching and list-member overrides stay
accepted and reproduce the embedded verdict.

Preserved: an embedded mismatch (a Native-resaved 3MF whose embedded
`printer_settings_id` is not in `print_compatible_printers`, sliced with no CLI
override) still rejects through both engines with the `-17`/239 channels
(`OrcaSlicer.cpp:3000-3004`), and the retained distinct-name system-name rule
from `inherits_group` remains.

Deferred: `--load-settings`/`--uptodate` preset-selection identities
(`OrcaSlicer.cpp:2198,2244,2304,2561,2644`), export routes, and CLI route
admission for `--uptodate` with option overrides or `--slice` with
`--export-settings`.

## Failure modes

- Removing the embedded compatibility decision would accept embedded
  `printer_settings_id` values that Native rejects.
- Reading the post-override raw settings would keep rejecting CLI names absent
  from the embedded list, diverging from Native.
- Recomputing the system name from a refreshed catalog identity would violate
  the retained distinct-name rule.

## Verification

Behavioural Native comparison in official and seeded lanes with Native-resaved
inputs: saved MK4 and X1C projects with
`--slice 1 --outputdir out --printer-settings-id census` compare exits, stdout,
stderr, complete `result.json`, and whole `plate_1.gcode` after generator
normalization; controls cover an override equal to the embedded name and one
listed member, `--print-settings-id`/`--filament-settings-id` overrides, and an
embedded-mismatch control produced by Native
`--export-3mf control.3mf --printer-settings-id census saved.3mf` then sliced
with no override (both engines exit 239 with identical channels and no G-code).
