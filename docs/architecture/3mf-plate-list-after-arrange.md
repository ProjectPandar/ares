# 3MF plate list after CLI arrange recycles trailing unprintable plates

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) grounds non-BBL
models at load (`OrcaSlicer.cpp:1969-1978`, `ModelObject::ensure_on_bed`) before
any arrange or plate outside check. After the CLI arrange applies transforms it
calls `PartPlateList::rebuild_plates_after_arrangement` with the default
`recycle_plates = true` (`OrcaSlicer.cpp:6089-6093`,
`PartPlate.cpp:8374-8405`). The rebuild clears plate membership, reloads every
instance into the first intersecting plate (`:7489-7537`), and then walks
trailing plates from the end while index > 0. A trailing plate that is empty or
has no printable instances is deleted (`:8387-8405`); its instances are moved to
the new last plate or the unprintable plate (`PartPlate.cpp:5010-5023,6833`).
A plate whose instances are outside the 100 mm build height is therefore
removed, while plate 0 is always retained. The writer emits only surviving
`plate_data_list` entries (`bbs_3mf.cpp:8434-8457`), so one `<plate>` remains
and `Metadata/filament_sequence.json` has only that plate.

Ares currently defers the plain-model `ensure_on_bed` shift from load to
`build_plain_load` (`project/export/geometry/load/build.rs:271-275`,
`PlainBuildTransform::ground`). The arrange and `outside_cli` check therefore
see the ungrounded centered Z range. For a repeated build item of a tall cube
(`0754_combo4_162.3mf`, 102.47 mm > 100 mm) the sinking branch classifies the
second plate as printable, so the trailing plate is not recycled and the export
contains a second `<plate>` and plate entry in `filament_sequence.json`. The
cause is not a repeated-item special case: Native's extra plate is removed only
because the grounded instance is outside the printable height and the general
trailing-plate rule deletes it.

The Rust destination is `project/export/geometry/load/build.rs`: ground the
loaded project's instances before arrangement whenever the plain model is
non-BBL (`ensure_import_objects_on_bed`, the same load-time operation Native
runs), so arrange and the outside test see the grounded box and the existing
`recycle_trailing_plates` path removes trailing unprintable plates. Build
output uses the already grounded transform rather than applying a second
offset. No repeated-build-item branch is added.

Included: plain-model load grounding before arrange, trailing plate recycling
after arrange, plate list and filament sequence output for spaced/oversized
build items.

Deferred: the other 638 slices; this slice does not alter saved BBL projects
with explicit plate records.

Tests construct a valid plain 3MF with a centered tall cube and two build items
of the same object, run `--export-3mf` with default arrange against live
OrcaSlicer in both lanes, and compare all archive members.
