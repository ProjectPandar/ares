# CLI STL export orientation with repair

## Upstream

`OrcaSlicer.cpp:5246-5258` repairs every volume in the model pre-process loop:
`volume->repair(true, &stats, &error)`, logging a warning and keeping the
volume when repair fails. `OrcaSlicer.cpp:5268-5288` applies orientation after
that loop through `orientation::orient(o)` (`Orient.cpp:625-636`), which scores
the object mesh from the repaired volumes, rotates the volume frames, and
grounds the object on the bed. `OrcaSlicer.cpp:4961-4972` converts units in the
same pre-process loop before repair, and `OrcaSlicer.cpp:5051-5066,5326-5346`
runs arrangement after orientation unless `--arrange 0` disables it.

## Ares

`ares-core` `project::export_stl` repairs the export mesh before building the
orientation model for STL and plain 3MF inputs, and skips the later repair pass
when orientation has already consumed the repaired geometry. For STL inputs,
repair replaces the imported volume geometry while keeping the loaded volume
offset and instance grounding; plain 3MF inputs repair each plain mesh before
the plain orientation model is built. `--repair` is also forwarded to the
arranged and raw unit-conversion export routes so they repair before
orientation and placement.

## Scope

- STL and plain 3MF inputs with `--orient 1|2` and `--repair`, singular and
  plural export actions.
- Raw route (`--arrange 0`), default arrangement, and raw unit conversion.
- Deferred: saved-project orientation, unit conversion and cut metadata, and
  slice-route `--orient` acceptance.
