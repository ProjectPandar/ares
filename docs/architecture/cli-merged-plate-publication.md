# Merged plate publication for saved-first positional inputs

A positional CLI load may place a saved Bambu/Orca-family 3MF first and fresh
STL, OBJ, or plain 3MF models after it. The saved archive keeps its project
config, documents, objects, and plate structure; fresh models are merged into
that model and published through the saved plate grid.

## Upstream behavior

- The first saved archive is read with the requested `--slice` value as
  `plate_to_slice` (`OrcaSlicer.cpp:1742-1758`). When that selector names a
  plate in the archive, the 3MF importer keeps only objects referenced by that
  plate (`bbs_3mf.cpp:2202-2221`) and drops objects left without volumes
  (`bbs_3mf.cpp:2503-2516`). A selector past the archive's plate count does not
  filter the archive.
- All input models are merged into one model by copying their objects and
  adding default instances (`OrcaSlicer.cpp:4039-4056`). The first archive's
  plate structure is then loaded from its plate data
  (`OrcaSlicer.cpp:4699-4713`; `PartPlate.cpp:8537-8690`). Loading that
  structure clears membership and assigns each instance to the first plate
  whose build volume intersects the instance bounding box, or to the
  unprintable plate (`PartPlate.cpp:7490-7534`). Plate origins use the final
  printer dimensions after CLI preset overlays.
- A later fresh input sets `need_arrange` (`OrcaSlicer.cpp:1926`). `--arrange 0`
  clears it and `--arrange 1` sets it (`OrcaSlicer.cpp:5051-5066`). When the
  final input is not a BBL-family archive, a non-zero selector is reset to zero
  before arrangement (`OrcaSlicer.cpp:2042-2046`); the slice action reads the
  requested selector again from `--slice` (`OrcaSlicer.cpp:6441-6446`).
- Global arrangement places every instance, then
  `rebuild_plates_after_arrangement(true, ...)` sorts objects by arrange order,
  reloads membership by first intersection, and deletes trailing empty or
  non-printable plates (`PartPlate.cpp:8374-8420`; `OrcaSlicer.cpp:6089-6093`).
- Slicing selects plates by one-based index (`OrcaSlicer.cpp:6522-6527`). A
  selector past the rebuilt plate count produces a successful report-only
  result carrying the requested plate index (`OrcaSlicer.cpp:8129-8137`).

## Ares boundary

- `crates/ares-core/src/project_slice/cli_stl.rs`: the positional slice route
  passes the requested selector to the first saved archive's import scope before
  merging fresh models.
- `crates/ares-core/src/project/domain/import_scope.rs`: selected import scope
  filters saved-archive objects by the selected plate while retaining the full
  plate grid metadata.
- `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: merging saved and
  fresh models keeps the archive's plate records and object identities, and
  marks the merged project for plate-membership reload.
- `crates/ares-core/src/project/domain/profile_input/three_mf.rs`: after CLI
  preset composition resolves the printer bed, the merged project reloads plate
  membership through the shared plate-list geometry before bed translation.
- `crates/ares-core/src/plater/initial_plate.rs`: reloads instances by first
  intersecting plate using the same convex-hull bounding box test as
  `PartPlateList::reload_all_objects`.
- `crates/ares-core/src/plater/arrange_job`: global CLI arrangement rebuilds
  membership, recycles trailing plates, and preserves project tower positions
  needed by validation.
- `crates/ares-core/src/project_slice/cli_stl.rs`: plate selection after arrange
  yields either the requested plate, all plates, or an empty successful result
  reported with the original selector.

## Included in this change

1. Saved-first position archives keep their full plate structure through merging
   fresh models, with instance membership rebuilt by first intersecting plate
   using the final printer dimensions.
2. First-archive object filtering follows the requested selector when it names
   an archive plate, while still allowing arrangement and the slice action to
   publish all, one, or a report-only selector.
3. Arranged saved-first inputs recycle trailing empty plates and preserve the
   project's prime-tower placement through validation.
4. Arrangement flags (`0`/`1`), merged geometry counts, selector values `0`/`1`/
   `2`, and profile failures for Ender-3, X1 Carbon, and Kobra 3 are compared
   against Native output.
