# Embedded saved-project all-plate force arrangement

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats `--arrange` as an explicit gate. In `OrcaSlicer.cpp:5051–5065`, `--arrange 0` sets `need_arrange=false`, `--arrange 1` sets it true, and omission preserves the embedded-project default. The global arrangement path at `:5343–5347` and `:5619–6048` clears and rebuilds saved plate membership when `need_arrange` is true.

Ares currently constructs embedded `SavedCliBytes` with `force_arrange: false` and `allow_rotations: false` in `project_slice/cli_plates.rs`. Its state loader invokes global saved-project arrangement for all-plate saved input only through the retained-refresh `bed_grew` branch. This means embedded `--slice 0 --arrange 1` preserves the saved plates even though Native globally repacks them.

Port only the embedded admission gate:

- forward `context.cli_force_arrange` and `context.cli_arrange_rotations` in the embedded `SavedCliBytes` constructor;
- add an explicit all-plate embedded-force branch in `project_slice/state.rs` that calls the existing `arrange_cli_saved_project` when no retained refresh is present;
- leave the retained-refresh `None if bed_grew` branch unchanged, so force arrangement on a refresh whose bed does not grow remains a separate follow-up premise;
- reuse the existing arrange settings, packer and plate-membership rebuild; do not add a new parser, exporter, fit-error mapping, or tower relocation.

The E2E regression uses a fitting two-plate embedded project. Native `--slice 0 --arrange 1` emits one arranged plate, while `--arrange 0` and omission preserve both saved plates. Both Native and Ares must continue to match for the disabled and omitted controls.
