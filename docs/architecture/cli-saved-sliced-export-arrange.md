# Saved sliced 3MF export admission

## Boundary

OrcaSlicer v2.5.0 accepts an already sliced saved 3MF project for
`--slice 1 --arrange 0 --export-3mf FILE`. The CLI reads the saved project
and its existing slice members, selects the first plate, and writes a new
sliced 3MF package through the normal export path
(`src/OrcaSlicer.cpp:1758`, `6441–6457`, `8081–8086`, `8377–8405`). The
existing plate G-code, plate metadata, saved model members, effective
settings, and report remain available to the export operation.

The Ares CLI currently admits the saved project through
`crates/ares-cli/src/export_3mf.rs` and rejects the sliced archive members as
additional saved members in `crates/ares-core/src/project/export/saved.rs`.
This prevents the arrange-disabled selected export from reaching the existing
sliced package writer.

## Included

Support one ordinary one-plate saved sliced archive with one printable model
object, one volume, one instance, one physical nozzle, and one filament on the
explicit selected route

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved-sliced.3mf
```

The route must preserve every Native-produced 3MF member and its order. It
must preserve member compression and stable ZIP header fields, effective
member payloads, the normalized Linux result report, standard output, and
standard error. G-code timestamps and their derived checksum are normalized
only by the existing archive comparator. No second slice or G-code processing
pass is introduced.

The existing unsliced saved export route, direct STL export, replacement
preset overlays, `--slice 0`, forced arrangement, multiple saved plates,
minimum-save output, auxiliary assets, painted meshes, and unsupported saved
archive members remain outside this slice.

## Native package contract

The final export contains the existing sliced package members, including the
plate JSON, model, source mesh, project settings, plate checksum and G-code,
model-settings relationship, model settings, slice information, filament
sequence, and root relationship. The output does not publish a standalone
G-code file beside the archive when no output directory is supplied.

The input archive is produced by Native in the paired test before either
engine runs the final export. The test copies the same Native-produced bytes
to the Ares working directory. This keeps the parity target within the
ordinary saved-project route and avoids hand-edited archives.

## Verification

Run the Native input-generation command first in the official and seeded
lanes. Then run the final arrange-disabled export in each Native lane before
running the matching Ares export. Compare the full ordered normalized ZIP
member sequence, compression and stable header fields, member bytes, the
normalized report, standard output, and standard error.

The test must fail on the current Ares implementation because the saved
sliced archive is rejected before export. After the implementation, both
lanes must complete with success and the strict whole-output comparison must
pass. The frozen parity root remains unchanged.
