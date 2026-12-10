# Saved sliced 3MF export admission

## Boundary

OrcaSlicer v2.5.0 accepts an already sliced saved 3MF project for the
selected one-plate routes

```text
--slice 1 --arrange 0 --export-3mf FILE
--slice 1 --arrange 1 --export-3mf FILE
```

The CLI reads the saved project and its existing slice members, selects the
first plate, and writes a new sliced 3MF package through the normal export
path (`src/OrcaSlicer.cpp:1758`, `6441–6457`, `8081–8086`, `8377–8405`).
Explicit `--arrange 1` sets `need_arrange` at `src/OrcaSlicer.cpp:5051–5066`,
enters the arrangement branch at `5343–5347` and `5619–5623`, then exports the
arranged package. The existing plate G-code, plate metadata, saved model
members, effective settings, and report remain available to the export
operation.

Ares admits the arrange-disabled route through
`crates/ares-cli/src/export_3mf.rs` and preserves the Native sliced members in
`crates/ares-core/src/project/export/saved.rs`. The forced route must use the
same saved-project arrangement path before slicing. The current Ares CLI
rejects forced `--arrange` for all non-STL sliced inputs at
`crates/ares-cli/src/export_3mf.rs:76–84`.

## Included

Support one ordinary one-plate saved sliced archive with one printable model
object, one volume, one instance, one physical nozzle, and one filament on the
explicit selected routes

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved-sliced.3mf
--slice 1 --arrange 1 --export-3mf export.3mf saved-sliced.3mf
```

The arrange-off command is the control. The arrange-on command must pass the
explicit force flag into the existing saved-project plate arrangement path,
then slice and export the selected plate.

The route must preserve every Native-produced 3MF member and its order. It
must preserve member compression and stable ZIP header fields, effective
member payloads, the normalized Linux result report, standard output, and
standard error. G-code timestamps and their derived checksum are normalized
only by the existing archive comparator. No second slice or G-code processing
pass is introduced.

The existing unsliced saved export route, direct STL export, replacement
preset overlays, `--slice 0`, multiple saved plates, minimum-save output,
auxiliary assets, painted meshes, and unsupported saved archive members remain
outside this slice. Multi-plate saved sliced arrangement remains deferred.

## Native package contract

The final export contains the existing sliced package members, including the
plate JSON, model, source mesh, project settings, plate checksum and G-code,
model-settings relationship, model settings, slice information, filament
sequence, and root relationship. Native derives the plate member names and
writes the selected plate G-code from `src/libslic3r/Format/bbs_3mf.cpp:8512–8523`
and `9030–9048`. The output does not publish a standalone G-code file beside
the archive when no output directory is supplied.

The input archive is produced by Native in the paired test before either
engine runs the final export. The test copies the same Native-produced bytes
to the Ares working directory. This keeps the parity target within the
ordinary saved-project route and avoids hand-edited archives.

## Arrangement modifiers on the saved sliced route

Native reads `allow_rotations` at `src/OrcaSlicer.cpp:1597-1599`; only an
explicitly given `--align-to-y-axis` overrides the printer-structure default
at `:1600-1603`. In the saved arrangement branch, Native copies
`allow_rotations` into `arrange_cfg.allow_rotations` at `:5964`, sets
`arrange_cfg.align_to_y_axis` from the explicit value or the
`printer_structure == psI3` default at `:5978-5982`, updates the arrangement
parameters and selected-item axis alignment at `:5984-5987`, then arranges
at `:6011-6013`.

Ares threads the explicit align value through the saved sliced route only:
`crates/ares-cli/src/export_3mf/saved.rs` sets
`SlicerContext::with_cli_align_to_y_axis` alongside the forced-arrange and
rotation flags; `SavedCliBytes` in
`crates/ares-core/src/project_slice/source.rs` carries
`align_to_y_axis: Option<bool>`; and
`arrange_cli_project_plate` in `crates/ares-core/src/plater/arrange_job/cli.rs`
feeds it into `ArrangeSettings.align_to_y_axis`, where an explicit value
wins and the existing printer-structure default applies otherwise. The
`--allow-rotations` value already reaches the same arrangement path and
stays a regression control.

Included: the one-plate saved sliced route with `--arrange 1` and explicit
`--align-to-y-axis`, plus the both-flags arrangement and arrange-off
controls, each compared as a whole archive against Native. Deferred:
multi-plate saved sliced export, `--slice 0`, fit-error mapping in
arrangement, and align threading on other saved routes.

Objects with more than one instance stay outside this slice: the saved
sliced export refuses them before arrangement, at
`crates/ares-core/src/project/export/sliced/ids.rs` (`saved_print_object_id`,
"sliced export requires one saved instance per object") and again in
`crates/ares-core/src/project/export/saved.rs`
(`from_saved_project_with_extras`, "expected one saved instance per
object"). Native arranges every instance of such an object (measured
2026-12-10 on a Native-produced two-instance saved project, both lanes:
both items rotated to Y at neighbouring translations); carrying every
instance's arranged transform is deferred with multi-instance saved sliced
export.

## Verification

Run the Native input-generation command first in the official and seeded
lanes. Run both the arrange-off control and the arrange-on case in each Native
lane before running the matching Ares exports. Compare the full ordered
normalized ZIP member sequence, compression and stable header fields, member
bytes, the normalized report, standard output, and standard error. The
arrange-on archive must contain the same 13-member package shape while
reflecting Native's arranged transform and G-code output.

The failing-first arrange-on test must fail on the current Ares implementation
at `crates/ares-cli/src/export_3mf.rs:76–84` because the saved sliced archive
is rejected before the saved-project arrangement path. After implementation,
both lanes must complete with success and the strict whole-output comparison
must pass for the arrange-on case and the arrange-off control. The align-only
case must likewise differ before this slice because the explicit align value
never reaches `arrange_cli_project_plate`, while its both-flags and
arrange-off controls already match. The frozen
parity root remains unchanged.
