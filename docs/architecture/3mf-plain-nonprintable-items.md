# Plain `--export-3mf` with non-printable items and disabled arrangement

## Upstream boundary

OrcaSlicer v2.5.0 reads the build item's `printable` flag and stores it
on the instance (`bbs_3mf.cpp:4130-4133,4361-4397`). The exporter uses
that instance's transform and flag (`:7422-7428`).

The CLI splits printable and non-printable items into separate lists
(`OrcaSlicer.cpp:5691-5711`), arranges both (`:6011-6012`), and moves
the latter to a virtual bed (`:6078-6089`). The plate rebuild reloads
membership after those moves. Only instances belonging to each plate
are stored (`PartPlate.cpp:8374-8385,8450-8455`). A virtual-bed item
remains in the model build and has no entry on the physical plate.

With `--arrange 0`, the CLI clears `need_arrange` and skips the entire
arrange block (`OrcaSlicer.cpp:5052-5064,5619`). A single printable
item therefore retains its loaded XY position.

## Rust destination

Under `crates/ares-core/src/project/export/`, `geometry/load.rs` currently
rejects non-printable items and would lose the flag on conversion.
Admit them, carry the loaded flag, and use the existing CLI arrange
result. Preserve the plate membership from that result when constructing
plain plate records in `saved_presets.rs`.

`project_settings/embedded.rs` still simulates arrangement by centering a
single object while serializing settings. This overwrites both virtual-bed
placement and the loaded position when arrangement is disabled. Remove
that simulation and its mutable geometry parameter. The loader already
applies the CLI arrangement decision for every plain object count.

## Scope and verification

Compare the complete output archive against live Native in both lanes
for two independent inputs built from a 10 mm cube at the origin. The
non-printable item uses default arrangement. The printable item uses
`--arrange 0`. Mixed groups, multi-plate export, and explicit plain
`--arrange 1` are outside these cases.
