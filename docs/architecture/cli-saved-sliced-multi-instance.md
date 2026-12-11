# Saved sliced export with multiple instances per object

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose object has more than one
instance and writes the sliced package with one build item, one
`model_instance` record, and one `slice_info` object entry per instance
(`src/OrcaSlicer.cpp:1757–1768,4348,4701,5329–5347` loads the selected
plate; `src/libslic3r/Format/bbs_3mf.cpp:4361,4392,4424` adds one
`ModelInstance` per build item at import; `:8828–8845` reconstructs
per-(object, instance) plate entries with per-instance `identify_id`,
preserving the loaded ID where present).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate saved project whose objects each carry one `ModelPart`
volume and one or more printable instances with translation-only
transforms. Ares currently refuses this at
`crates/ares-core/src/project/export/sliced/ids.rs`
(`saved_print_object_id`) and again in
`crates/ares-core/src/project/export/saved.rs`
(`from_saved_project_with_extras`), both with one-instance guards.

## GUI duplicate shape vs generated fixture

In the GUI, `Plater::increase_instances`
(`src/slic3r/GUI/Plater.cpp:19290–19340`, bound to `+` at
`src/slic3r/GUI/Shortcuts.cpp:89`) appends instances copying the last
instance's scale/rotation/mirror with an incremented offset, and calls
`PartPlateList::notify_instance_update` for each new instance. On save
the writer emits, per instance: a `<item>` build entry referencing the
shared object (`bbs_3mf.cpp:4392` import side), a `model_instance`
record with `object_id`, `instance_id` ordinal, and `identify_id`
(`:8582–8605`), and plate membership through the part-plate registry.

The test generator is tracked with the fixture in
`crates/ares-cli/tests/orca_parity/export_3mf_sliced/saved_multi_instance.rs`:
it seeds a Native unsliced export, duplicates the `<item>` and
`model_instance` records exactly as the rejection-test rewrite did, then
re-exports through Native unsliced (`--export-3mf` without `--slice`).
Measured differences from a GUI save, all canonicalized by that re-export
before either engine slices: the seed's duplicated `identify_id` (both
`22`) is rewritten to a fresh ID for instance 1 (`9`), and duplicate item
UUIDs are unified. Offsets, ordinals, and plate membership match the GUI
shape; no other member differs (9-member unsliced archive both sides).

Native sliced output shape for the witness (measured both lanes):
13 members; `plate_1.json` has one `bbox_objects` entry whose bbox is the
union over copies and whose `id` is the first PrintObject ID, area from
one copy; `slice_info.config` has two `<object>` entries
(`identify_id` 22 then 9, instance order); `model_settings.config` has
two `model_instance` records with ordinals 0 and 1.

## Included

- Carry every instance through ID allocation
  (`sliced/ids.rs`: one `ModelInstance` ID allocation per instance,
  `Model.hpp:1420,1585`), the saved-model build (`saved.rs`: one
  `Instance` per saved instance, translation-only arm), archive facts
  (`project_slice/gcode_emit/archive.rs`: per-instance
  `identify_id`s, transforms, and gcode names in schedule order), the
  first-layer footprint (`footprint/first_layer.rs`: bounds union over
  copies, area from the first copy), and the writers
  (`export/xml.rs` slice_info entries and `export/xml/plates.rs`
  model_instance ordinals; build items already iterate all instances).
- Replace `cli_sliced_3mf_rejects_multiple_instances_of_one_object`
  with a Native-first whole-archive match case on the re-exported input,
  plus the one-instance control already covered by the saved-project
  match tests.

## Audit of single-instance patterns (port or refuse)

| Site | Resolution |
|---|---|
| `sliced/ids.rs` `saved_print_object_id` | Port: count all instances; keep plate/printable/`ModelPart` gates |
| `saved.rs:124` instances loop | Port translation-only; affine multi-instance refuses (below) |
| `saved.rs` non-full slice (`load_saved`, min-save) | Refuse multi-instance with the existing deferred message |
| `sliced.rs` arranged copy-back `[instance]` | Refuse `--arrange 1` multi-instance before copy-back (test below) |
| `gcode_emit/archive.rs` `instance_transform` | Port: per-instance transforms vector |
| `gcode_emit/archive.rs` `identify_id` `[0]` | Port: per-instance `identify_ids` |
| `gcode_emit/archive.rs` `gcode_name` copy 0 | Port: per-instance names with copy ordinal |
| `footprint/first_layer.rs` `[copy]` | Port: union bounds over copies |
| `export/source_offsets.rs:13` | Port: seeding is volume-based; drop instance singleton |
| `export/mesh_resources.rs:25` | Port: sharing is volume-based; require all instances printable |
| `export/geometry.rs` STL loader | Refuse (direct-STL route, unchanged) |
| `saved_presets.rs:122` unsliced route | Refuse (unchanged gate) |

## Deferred (each still refuses with multi-instance input)

`--arrange 1` on a multi-instance object; affine/rotated multi-instance
transforms; more than one plate; non-`ModelPart` volumes; `--slice 0`;
min-save; the unsliced saved export. Deferred refusals keep their
existing messages except `--arrange 1`, which gains
`arranged sliced export requires one saved instance per object` at
`sliced.rs` and a dedicated refusal test in the tests commit.

## Verification

Native input generation first in each lane (official, seeded), then
Native sliced export, then Ares on the same bytes; whole-archive
comparison through the existing sliced comparator, plate JSON byte
equality, and the generated-by line assertion used by the saved match
tests. Failing-first: both new tests fail on the base (match case exits
243 at `ids.rs`; arrange case carries the pre-port refusal message).
Regression cohort: the saved sliced match/arrange/min-save/two-object
tests in `export_3mf_sliced` and the rejection-module neighbours. The
frozen parity root stays unchanged.
