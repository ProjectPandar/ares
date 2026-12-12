# Sliced export slice_info filament records

## Boundary

Upstream writes `Metadata/slice_info.config` from the same
per-plate `slice_filaments_info` records that feed
`Metadata/plate_N.json` (see
`cli-saved-sliced-plate-filaments.md`). The records are built by
`PlateData::parse_filament_info` (`bbs_3mf.cpp:729-785`): one
record per key of `total_volumes_per_extruder`, with `used_m` /
`used_g` derived per filament from that filament's volume, its
diameter and its density (`:736-741`), and `used_for_object` /
`used_for_support` from the model/support volumes for that id
exceeding EPSILON (`:780-783`, `libslic3r.h:57`). The volume maps
are the processor statistics copied at `GCodeProcessor.cpp:8215-8220`.
The export setup stamps type, colour and tray id per record
(`OrcaSlicer.cpp:7417-7426`), and the slice_info writer emits one
`<filament>` line per record (`bbs_3mf.cpp:8905-8928`).

Ares builds the same record list once for plate JSON, but each
record carries only id and colour, and the slice_info writer
(`project/export/xml/slice_info.rs`) emits a single hardcoded
line: id 1, element-0 type/colour/tray scalars, plate-total
used_m/used_g (or the slot projection's), `used_for_support` from
the first support volume only, `used_for_object` always true.
On plates whose processor records collapse to id 0 (BBL
single-nozzle slot projection, single filament) that line already
matches Native. On a plate using a second processor filament for
support only, Native writes two records with used amounts split
by filament and Ares writes one summed line.

### Filament type stamp

The type stamp is `DynamicPrintConfig::get_filament_type`
(`PrintConfig.cpp:10696-10768`): `filament_type.get_at(id)`, with
a support-material remap when `filament_is_support.get_at(id)`:
type `PLA` becomes `PLA-S`, type `PA` becomes `PA-S`, anything
else stays raw. Empty `filament_type` yields `""`; empty
`filament_is_support` counts as not support.

The remap's `GFS00`/`GFS01` arm reads an option named
`filament_id` (singular). That option is never registered —
`PrintConfig.cpp:3640` registers `filament_ids` (plural), and no
code sets the singular key; the function's own comment notes it
"is never populated on a CLI from-scratch slice"
(`PrintConfig.cpp:10703`). That arm therefore cannot be reached
from any config the slicer loads, and the type-based remap above
is the reachable behaviour. Ares typed settings carry
`filament_type` and `filament_is_support` but no singular
`filament_id`, matching upstream's reachable input set.

## Included behaviour

- `FilamentInfo` gains the remaining record fields — type (via
  the stamp above), tray id source, `used_m`, `used_g`,
  `used_for_object`, `used_for_support` — stamped at the single
  construction site (`archive.rs`), from the statistics and
  per-id settings vectors the archive already receives
  (`get_at` front fallback; section below EPSILON yields
  `used_m` 0). One record list feeds both plate JSON and
  slice_info; there is no second derivation.
- The slice_info writer emits one `<filament>` line per record
  in record order, with the tray id translated for BBL printers
  per record (existing catalog logic) and group id / nozzle
  diameter / volume type as today. The plate totals fallback for
  the filament line is removed; the slot projection remains the
  record-0 case and still drives the layer filament list.
- Plates with no records emit no `<filament>` lines (upstream
  loop behaviour).

## Witness

Measured Native first, Native-resaved inputs, both lanes
identical, G-code banner-normalized equal:

- Support-only slot (Anycubic Kobra 3 Max, object filament 1,
  `support_filament=2`, prime tower off): Native writes two
  records — id 1 `used_m="0.54" used_g="1.61"` used for object
  and support, id 2 `used_m="0.15" used_g="0.43"` support only
  (`used_for_object="false"`). Ares writes one summed record
  (`0.68`/`2.04`). Plate JSON already lists `[0, 1]` on both.
- BBL X1C slot 2 and single-filament controls: one record,
  byte-identical lines on both sides; these stay identical.

## Deferred

- `layer_filament_lists` ranges (`GCode.cpp:4964-5015` builds
  them into the processor result; `bbs_3mf.cpp:8967-8989` writes
  them). Ares' result carries no per-layer filament sets, so the
  support plate's layer lists still differ after this slice.
- `filament_sequence.json` per-layer sequences.
- Nozzle grouping fields from `nozzle_group_result` (per-record
  group list, diameter and volume type, `<nozzle>` tags per used
  group) and mixed-filament records: single-nozzle hardcoded
  values match every current witness.
- Painted multi-filament witness: added after assembly.
