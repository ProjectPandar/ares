# Repeated instance `identify_id` in an opened project

Upstream: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
The fixture `tests/parity/per-object-skirt-brim-types/brim-ears.3mf` (and
`tests/parity/window-export/brim-ears.3mf`) has two object instances that both
carry `identify_id="14"`; `tests/parity/type1-compacted-exit/x1c-two-slots.3mf`
has two instances with distinct ids 88 and 69, and the same file with both ids
set to 88 is used for the BBL label comparison below.

## Source

- `libslic3r/Format/bbs_3mf.cpp:2466-2500`: `_BBS_3MF_Importer` stores each
  valid plate entry's `identify_id` in `ModelInstance::loaded_id`; repeated
  values across objects/instances are accepted, not de-duplicated.
- `libslic3r/Model.hpp:1433-1448`: `ModelInstance::get_labeled_id()` returns
  `loaded_id` only when `use_loaded_id_for_label && loaded_id > 0`; otherwise it
  returns the instance's runtime `ObjectBase` id `id().id`. Every
  `ModelInstance` constructor (`Model.hpp:1568-1581`) allocates a fresh
  `ObjectBase` id through the process-global counter (`ObjectID.hpp:79,100`),
  so the runtime ids are unique even when `loaded_id` repeats.
- `OrcaSlicer.cpp:6583-6585`: the command-line slicer sets
  `use_loaded_id_for_label = true` on every instance; the GUI never sets it.
  Therefore GUI G-code labels come from runtime ids, while CLI G-code labels
  come from `loaded_id` (and can repeat when the file repeats it).
- `libslic3r/GCode.cpp:4286, 4711, 5699, 5727, 7372`: the model-label header,
  M624/M625 layer inventories, object start/stop markers, and timelapse label
  lists all consume `get_labeled_id()`.
- `libslic3r/Format/bbs_3mf.cpp:8610-8613, 8859-8862`: the 3MF writer writes
  `loaded_id` as `identify_id` only when `m_use_loaded_id` (`SaveStrategy::UseLoadedId`)
  is set; otherwise it writes `inst->id().id`. The CLI sets `UseLoadedId`
  (`OrcaSlicer.cpp:8466`), while the GUI's save/export strategies do not
  (`Plater.cpp:16375, 19810, 19959`).

## What the window writes

- `w45-771-save` (fresh 2.5.5 window, `brim-ears.3mf`, both saved ids 14):
  the saved project has `identify_id` **118** and **137**, one per object. The
  window renumbers both instances from its runtime `ObjectBase` counter; the
  values depend on the window session's earlier allocations.
- `w45-771-x1c` (fresh 2.5.5 window, X1C two-object project with both saved ids
  set to 88): G-code header `; model label id: 118,137`, layer inventories
  `; object ids of layer N start: 118,137`, `M624` masks encoding those two
  positions, and `; start printing object, unique label id: 118` / `137`.
  The labels are distinct even though both saved ids were 88.
- A fresh window session always gets distinct runtime ids; the exact numbers
  are session-dependent (`raw-extruder-above-filament-count.md`).

## What Ares writes

Ares deliberately keeps a file's saved numbers for labels when they are
usable (`web-file-generic-3mf-export.md`; `fileGeneric3mfExport.spec.ts:97`).
The load path `crates/ares-core/src/project/load/assemble.rs:125-139` stores
the first plate label as `InstanceLabel::Loaded(identify_id)`; `labeled_id()`
and `identify_id()` (`project/domain/instance.rs:143-162`) return that value.
With repeated ids this keeps the collision:

- `ares --slice 1` on the X1C duplicate fixture writes `; model label id: 88,88`
  and `; start printing object, unique label id: 88` for both objects.
- `ares --slice 0 --export-3mf out.3mf` writes `identify_id="88"` twice for
  that fixture and `identify_id="14"` twice for `brim-ears.3mf`.

So the window writes unique runtime labels and saved ids, while Ares writes
the repeated file number twice in G-code labels and in the saved project.

## Decision

Keep the release-line rule of keeping a file's numbers when they are unique;
when a loaded label repeats an earlier instance's label, keep the first
occurrence and give the repeated instance the fresh label from the source
constructor allocation already computed for that build instance
(`ObjectIdCounter::add_instance`, `assemble.rs:108`), with no saved id
override, and write that fresh label into G-code and the saved `identify_id`.
For `brim-ears.3mf` the saved ids become 14 and 12; for the X1C duplicate they
become 88 and 12. Unique file numbers stay unchanged.
