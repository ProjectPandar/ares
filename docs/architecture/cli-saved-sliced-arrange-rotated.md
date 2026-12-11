# Saved sliced export arranged with a rotated instance

## Boundary

OrcaSlicer v2.5.0 arranges every instance on the model in the
`need_arrange` branch (`src/OrcaSlicer.cpp:5619`) regardless of count or
rotation, and writes the arranged model back per (object, instance)
(`src/libslic3r/Format/bbs_3mf.cpp:8830`). The slicer groups instances by
whole transformation, so a rotated instance is its own PrintObject
(`src/libslic3r/PrintObject.cpp:881-884`).

Included route:

```text
--slice 1 --arrange 1 --export-3mf export.3mf saved.3mf
```

on a one-plate saved project whose objects carry printable instances in
several transformation groups (the accepted rotated-instance shape from
`docs/architecture/cli-saved-sliced-affine-multi-instance.md`). Ares
refuses this combination today at
`crates/ares-core/src/project/export/sliced.rs:130-132` (exit 243,
`captured plate does not match model objects`): the arranged copy-back
keeps a `seen[object.model_index]` guard and refuses the second archive
entry of one model object. The same input with `--arrange 0` slices
(accepted affine route), and `--arrange 1` with translation-only
instances slices (accepted arrange multi-instance route, one
transformation group).

## Archive capture shape (what the copy-back actually consumes)

The sliced archive is built one entry per PrintObject, i.e. one per
transformation group (`project_slice/gcode_emit/archive.rs:20-68` over
`traversal.objects`). For each entry, `instance_transforms` is captured
from the projected (post-arrangement) project object as **all** of that
model object's instance transforms in instance order
(`archive.rs:44-51`): entries sharing a `model_index` therefore carry
the same full transform list, by construction of the capture. This is
internal, trusted data; the copy-back does not re-validate that the
lists agree.

`identify_ids` and `instance_indices` on each entry are per-group copies
(`archive.rs:58-59`). `records::check_identify_ids`
(`export/sliced/records.rs:12-40`) already merges them in archive order
and, with the expected counts passed from `sliced.rs:100-107`, requires
the merged count to equal the saved instance count; that existing count
check stays as the count gate. `records::sorted_object_ids` already
emits ordinals by source instance index.

## Included

- Remove the `seen` guard (`sliced.rs:123,128-133`) from the arranged
  copy-back. Each archive entry then copies its full
  `instance_transforms` list onto the model object's instances under the
  existing per-entry length check (`:134-137`); entries of one object
  repeat the same assignment, which is idempotent for the capture shape
  above.
- Keep every other condition unchanged: the `check_identify_ids` count
  gate, the per-entry length mismatch refusal, printable-instance and
  volume gates (`sliced/ids.rs`), and the affine saved-model conditions
  of the accepted rotated-instance slice.
- Add a Native-first whole-archive case on the generated rotated
  two-instance input with `--arrange 1` (existing sliced comparator:
  G-code banner-normalized, `3D/Objects` and `model_settings` records
  unordered, the rest strict, `plate_1.json` byte-equal), alongside the
  existing `--arrange 0` cases on the same input.

## Audit of copy-back sites

| Site | Resolution |
|---|---|
| `export/sliced.rs:130-132` `seen[]` refusal | Port: remove; several entries per object are the capture shape |
| `export/sliced.rs:134-137` per-entry length check | Keep unchanged |
| `records::check_identify_ids` merged count vs saved instances | Keep unchanged (existing count gate) |
| `gcode_emit/archive.rs:44-51` full-list capture per entry | Keep unchanged; state, do not re-validate |

## Deferred (each still refuses or is out of scope)

More than one plate on this route (`sliced/ids.rs:19-21` plus the
hardcoded `selected_plate` at `sliced.rs:314`); support enforcer/blocker
admission; `--min-save` combined with several transformation groups;
affine instances whose saved volume transform is not the identity; the
unsliced saved export route.

## Verification

Native-first generation and sliced export in each lane (official,
seeded), then Ares on identical bytes; whole-archive comparison through
the existing sliced comparator plus byte-equal `Metadata/plate_1.json`.
Failing-first: the arranged rotated two-instance case fails on the base
in both lanes (exit 243) while the `--arrange 0` case on the same input
passes. Regression cohort: the whole `export_3mf_sliced` cohort in both
lanes with zero pass-to-fail against the base; the frozen parity root
stays unchanged.
