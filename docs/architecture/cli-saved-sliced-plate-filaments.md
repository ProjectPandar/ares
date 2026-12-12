# Saved sliced export plate filament records

## Boundary

Upstream writes `Metadata/plate_N.json` from `PlateBBoxData`
(`ThumbnailData.hpp:60-80`, serialized by `ThumbnailData.cpp:28-44`).
Its `filament_ids`/`filament_colors` come from the plate's
`slice_filaments_info` records (`OrcaSlicer.cpp:8045-8049`). Those
records are built per plate by
`PlateData::parse_filament_info` (`bbs_3mf.cpp:729-785`): one record
per key of the processor's `total_volumes_per_extruder` map, which
only gains a key when a nonzero volume cache is flushed for that
processor filament id (`GCodeProcessor.cpp:2584-2594,2642-2646`,
copied at `:8220`). The CLI export then stamps each record's type
and colour from the resolved config (`OrcaSlicer.cpp:7417-7426`):
`filament_colour.get_at(id)`, i.e. the element at the record id,
falling back to the front element for an out-of-range id
(`Config.hpp:676-680`).

Ares carries no per-plate record list. `SlicedArchive`
(`gcode_processor.rs`) holds only scalar element-0
`filament_color`/`filament_type`/`filament_id`, and the plate
writer (`project/export/xml/plate.rs`) hardcodes
`filament_ids: [0]` and `filament_colors: [element 0]` on every
sliced route. On plates whose processor records collapse to id 0
(the BBL single-nozzle slot projection), that single entry already
matches Native. On plates that use a second processor filament —
painted facets spanning two filaments, or a support-only filament —
Native writes both records and Ares writes only record 0, while
the G-code matches.

The empty-`filament_colour` arm upstream guards with `"#FFFFFF"`
(`OrcaSlicer.cpp:7420`) is not ported: an empty filament palette
is already an error at load (`Config.hpp:698-700`, ported with the
empty-palette refusal), so `get_at`'s non-empty precondition
(`Config.hpp:677`) holds by construction, exactly as the existing
Ares `get_at` ports assume.

## Included behaviour

- One shared record list per plate, built once where the sliced
  archive is built (`project_slice/gcode_emit/archive.rs`), from
  the print statistics the archive already receives: one record
  per nonzero `total_volumes_per_extruder` index, ascending, each
  carrying the processor filament id and its colour from
  `filament_colour.get_at(id)` (front fallback). The list mirrors
  upstream's `slice_filaments_info` records (id + colour only);
  later slices extend the same list.
- `plate.rs` serializes `filament_ids`/`filament_colors` from the
  records on both sliced routes (saved members and arranged
  archives). A plate with no records serializes empty vectors.
- BBL single-nozzle plates keep their current bytes: the
  statistics collapse to record 0, so the list is the single
  record the writer emits today.

## Witness

Measured at the premise base in both lanes, Native first,
Native-resaved inputs, G-code banner-normalized equal:

- Support-only slot (Anycubic Kobra 3 Max, object filament 1,
  `support_filament=2`, prime tower off): Native `plate_1.json`
  ids `[0, 1]`, colours `["#F2754E", "#0000FF"]`; Ares `[0]`,
  `["#F2754E"]`. Filament 2 is issued for support only.
- BBL X1C slot 2 and slot 3 controls: Native and Ares both write
  ids `[0]`, colours `["#F2754E"]`, with `first_extruder` 1 and 2
  respectively; these stay byte-identical.
- Painted multi-colour plates write two records upstream; the
  sliced-route painted witness is added after assembly as a
  follow-up test (the painted sliced export admission lands
  separately).

## Deferred

- `slice_info.config` per-filament records and layer filament
  lists (`bbs_3mf.cpp:8905-8928`): extend the same record list.
- `filament_sequence.json` per-layer nozzle/tool sequences.
- Non-BBL object `extruder=2` admission on single-nozzle
  printers: Native exits 0, Ares exits 243 at load decode.
- Wipe-tower `bbox_objects` entry (upstream unassigned fields).
