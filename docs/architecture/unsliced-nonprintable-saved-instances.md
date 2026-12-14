# Unsliced saved export of non-printable instances

## Upstream contract

This slice removes the saved unsliced writer's refusal of build items whose
`printable` flag is zero, porting the corresponding round-trip from
OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). On load, the
BBS 3MF importer reads the build-item `printable` attribute
(`src/libslic3r/Format/bbs_3mf.cpp:4130`) and stores it on the created
`ModelInstance` (`:4361-4448`; field at `src/libslic3r/Model.hpp:1432`). No
later load step clears it: plate membership is rebuilt from the loaded plate
records and geometric assignment (`PartPlate.cpp` load path), independent of
the flag. On store, build items are collected with the flag
(`bbs_3mf.cpp:7425`) and `_add_build_to_model_stream` writes
`printable="0|1"` verbatim (`:7874-7875`); the per-plate instance records
are likewise written for every listed instance (`:8575-8605`). The exporter
never filters instances by printability.

## Rust destination

`ares-core` already writes the flag (`project/export/xml.rs:99-100` emits
`printable` from `Instance.printable`) and the affine branch of the saved
projection already copies it (`project/export/saved/instances.rs:34`). Two
saved-route spots lose it today: the refusal on non-printable instances at
the top of `saved_instance` (`project/export/saved/instances.rs:20`), and
`Instance::at`, used for translation-only instances, which hardcodes
`printable: true` (`project/export/geometry.rs:43-56`).

Included, on the unsliced route only: drop the non-printable refusal and
stamp the loaded flag onto every saved instance (both projection branches).
The sliced route keeps refusing non-printable instances exactly as today;
its own validation (`project/export/sliced/object_ids.rs:26-38`) already
rejects them for slicing, and this slice does not change sliced behaviour
or its messages. Deferred: affine multi-volume instances (a separate
slice), and the sliced route's refusal.

## Public regression

Parity tests beside the affine saved cases
(`crates/ares-cli/tests/orca_parity/export_3mf/`) cover both corpus shapes
with a `printable="0"` build item: one object whose first of two instances
is non-printable and scaled, and one object whose only instance is
non-printable beside a printable object. Each test resaves the tracked seed
with live Native at test time, then compares the Ares and Native unsliced
exports member by member in archive order with the shared ordered
comparator.
