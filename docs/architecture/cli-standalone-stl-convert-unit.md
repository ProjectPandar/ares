# Standalone STL export with optional unit conversion

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream boundary

- `src/libslic3r/PrintConfig.cpp:12757–12760` registers `export_stl` in `CLIActionsConfigDef`; `:12967–12970` registers `convert_unit` in `CLITransformConfigDef`. Both are booleans defaulting to false. `src/libslic3r/Config.cpp:265–279,1784–1791` maps option keys to dashed argv names; `src/OrcaSlicer.cpp:8203–8227` parses argv and puts the supplied keys into `m_actions` or `m_transforms`.
- `src/OrcaSlicer.cpp:4909,4961–4972` applies `convert_unit` to `m_models` before the output action loop (`:6297`). On the single ordinary STL object, `Model::looks_like_saved_in_meters` uses solid volume strictly below `0.008` (`src/libslic3r/Model.cpp:1016–1028`). Only if that test fails does `Model::looks_like_imperial_units` test for solid volume strictly below `8.0` (`:975–1001`). `Model::convert_from_meters(true)` and `Model::convert_from_imperial_units(true)` scale eligible meshes by `1000` and `25.4f`, respectively (`:1003–1014,1030–1042`). Objects at or above both thresholds remain unchanged. `ModelObject::scale_mesh_after_creation` scales volume geometry and volume offsets, not the instance translation (`:1990–1998`). The normal import drop already happened (`OrcaSlicer.cpp:1970–1979`).
- `src/OrcaSlicer.cpp:6398–6404` calls `add_default_instances` and dispatches `export_models(IO::STL)`. Its STL branch calls binary `store_stl` on each object (`:8348–8368`). `src/libslic3r/Format/STL.cpp:43–57` obtains the placed `ModelObject::mesh` and calls `TriangleMesh::write_binary` (`src/libslic3r/TriangleMesh.cpp:241–244`). The singular action writes `obj_1_<name>.stl` under `stl/` or `<outputdir>/stl/` (`OrcaSlicer.cpp:8440–8479`). Units are expressed in vertex coordinates; the binary STL has no unit field.

## Rust destination and scope

Accept top-level `--export-stl [--convert-unit] <input.stl>` with one positional STL and optional `--outputdir`, without a `slice` subcommand or `--slice` action. Register the flag on `DirectSliceArgs` in `crates/ares-cli/src/args.rs` and dispatch it in `crates/ares-cli/src/main.rs` to the standalone exporter in `crates/ares-cli/src/export_stl.rs`. The Ares-only `slice --export-stl` route retains its current behavior.

Reuse the single-STL solid-volume inference and scaling in `crates/ares-core/src/project/domain/stl_units.rs` (`ImportedStl::infer_unit` and `convert_to_millimeters`) before placement is composed in `crates/ares-core/src/project/export_stl/geometry.rs`. Retain the import instance placement, scale the centered mesh and its volume offset, and preserve face order. Do not multiply the already placed STL vertices or change the unconverted path. Both routes use the existing artifact naming and binary writer in `crates/ares-core/src/project/export_stl.rs`, without an intermediate STL round trip or slicing operation. Core stays byte-in/byte-out; the CLI owns paths and file I/O. See [direct STL unit conversion](cli-convert-unit.md) and [standalone binary STL export](cli-export-stl-repair.md).

Defer plural `--export-stls`, 3MF and other input formats, multiple inputs, cut groups, repair and other transform combinations, and slicing or 3MF export action combinations. Keep the existing closed-mesh import boundary. Explicit boolean forms and broader CLI diagnostic parity are outside this slice. `--arrange 0` and `--orient 0` are no-op controls for the standalone action.

## Public CLI verification

Use two synthetic closed 12-triangle cubes with minimum Z at zero: side `1.0` (inch inference) and side `0.125` (meter inference). Both cubes meet the inch threshold, so the smaller cube distinguishes meter-first selection from an inch-first implementation. Export each without `--convert-unit` and with the bare flag; expected output spans are `1.0` and `25.4f` for the first cube and `0.125` and `125.0` for the second.

Run Ares and both pinned Native lanes (official and seeded) with identical top-level argv for each case: `--load-settings 'machine.json;process.json' --load-filaments filament.json --arrange 0 --orient 0 --outputdir out --export-stl [--convert-unit] cube.stl`. Use the same flattened presets for Native startup and the same input bytes in isolated writable directories. Require exit 0, exactly the expected STL filename under `out/stl/`, and equality of every STL byte to the live Native output for every case. Do not normalize headers, triangle records or floating-point coordinates, and do not commit generated Native outputs.
