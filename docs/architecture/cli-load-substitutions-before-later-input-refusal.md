# Record substitutions of each loaded model before the next input

## Upstream boundary

`OrcaSlicer.cpp:1720-2050` reads positional inputs one at a time.  After a
model's configuration is loaded and its printer technology is checked,
`cli_report_config_substitutions(file, config_substitutions, sliced_info)`
(`:520-534`, called at `:1992`) writes the warning to stderr and records it in
`sliced_info.warnings` immediately, before the next input is opened.  A later
input refused as a misplaced BBL 3MF (`:1759-1766`, `-4`) therefore still
reports the first project's substitutions in stderr and `result.json`.

## Ares boundary

`dispatch::run` opens the first input with `first_3mf::admit_direct`, then
calls `admission.record_warnings` only after `admit_direct` returns.  If
`admit_direct` fails while loading a second input (for example
`FileListInvalidOrder`), it returns `Err` before `record_warnings`; the first
project's substitution warning is lost from both channels.  Record the first
project's substitutions right after its technology check, before loading later
inputs; mark the admission so the subsequent full `record_warnings` does not
duplicate the first entry.  Later inputs remain recorded on successful
admission as before.

## Witness

`project-settings/target-rearseam.3mf` (invalid `seam_position = "rear"`)
followed by `arachne-fuzzy-f1/perlin-extrusion.3mf` with `--min-save`:
Native returns `-4`, prints the `seam_position` substitution warning and puts
one `config_value_substituted` entry in `result.json`.  A first project without
substitutions keeps an empty warning list as the neighbour; `--strict` and
`--no-check` keep the same report/channel behaviour.
