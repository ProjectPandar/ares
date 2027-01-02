# ARD-0115: Pure-Rust STEP CAD model import

## Status

Accepted for the STEP CAD import slice.

## Source boundary

The upstream reference is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

### STEP (`Format/STEP`)

| Upstream | Role | Ares destination |
| --- | --- | --- |
| `src/libslic3r/Format/STEP.hpp`, `src/libslic3r/Format/STEP.cpp:489-554` (`Step::load`, `StepPreProcessor::isUtf8File`) | ISO-10303-21 STEP load, `STEPCAFControl_Reader` with `SetNameMode(true)` only, automatic conversion of STEP `LENGTH_UNIT` (`SI_UNIT`, `CONVERSION_BASED_UNIT`) to millimetres | `crates/ares-core/src/step.rs` |
| `src/libslic3r/Format/STEP.cpp:204-275` (`getNamedSolids`) | XCAF assembly walk, composed transforms, UTF-8 name lookup with sequential `"1"`, `"2"`, … fallback, `isSplitCompound` splitting into `<name>-SOLID-<i>`, `<name>-SHELL-<i>`, and loose-face `<name>` | `crates/ares-core/src/cad/` + `crates/ares-core/src/step.rs` |
| `src/libslic3r/Format/STEP.cpp:556-766` (`Step::mesh`, `Step::get_triangle_num`) | B-rep tessellation (`linear_deflection = 0.003` mm absolute, `angle_deflection = 0.5` rad, `isSplitCompound = false`), face orientation reversal, packing non-empty solids into volumes of one `ModelObject`, `MESH_ERROR` on zero volumes | `crates/ares-core/src/cad/` |
| `src/libslic3r/Model.hpp:1766-1773`, `src/libslic3r/Model.cpp:240-291` (`Model::read_from_step`) | Public model entry calling `load_step` and adding default instances | `crates/ares-core/src/lib.rs`, `project/`, `plater/` |
| `src/slic3r/GUI/StepMeshDialog.{hpp,cpp}`, `src/slic3r/GUI/Plater.cpp:9784-9825,11797-11828,12283-12288` | GUI `.step`/`.stp` dispatch and deflection UI limits (`[0.001, 0.1]` mm, `[0.01, 1.0]` rad) | `crates/ares-cli`, `crates/ares-wasm`, `web/` adapters |
| `deps/OCCT/OCCT.cmake` (`V8_0_1`), `deps/OCCT/0001-BRepMesh-seam-pcurve-at-edge-parameter.patch` | OpenCASCADE kernel and conical tilted-seam pcurve fix | Replaced by pure-Rust `cadmpeg` stack below |
| `tests/libslic3r/test_step.cpp` | Upstream STEP fixture contract (`utf8_part_names`, `security_classification`, `cone_tilted_seam_pcurve`, `surface_model_geometric_set`) | `crates/ares-core/tests/` |

The STEP reader, import types and tessellator moved to `crates/ares-cad/`
(ARD-0143); `crates/ares-core/src/step.rs` keeps the format dispatch.

Upstream `Model::read_from_file` (`src/libslic3r/Model.cpp:318-500`) and
`src/OrcaSlicer.cpp` do not handle `.step`/`.stp`; upstream routes STEP solely
through `Plater.cpp` calling `Model::read_from_step`. Upstream
`StepPreProcessor::preprocess` / `isGBK` is dead code (`test_step.cpp:113`) and
is not ported.

## Decision

1. **Pure-Rust STEP stack in `ares-core`.** Adopt the Apache-2.0 pure-Rust
   crates `cadmpeg-ir`, `cadmpeg-core`, `cadmpeg-tessellate`, and
   `cadmpeg-codec-step` (`0.6.12`) in `crates/ares-core`. The dependency graph
   carries zero C/C++ FFI, requires no OpenCASCADE toolchain, performs zero
   direct filesystem I/O in `ares-core`, and compiles across all Tier-1 targets
   (browser `wasm32-unknown-unknown`, Windows, macOS, and Linux).
2. **Byte-in API and module layout.** All decoding operates on caller-supplied
   byte slices (`&[u8]` via `std::io::Cursor`). Modules stay under 400 lines
   per file:
   - `crates/ares-core/src/cad/`: `CadImportOptions`, `CadIr` B-rep
     tessellation, OrcaSlicer-parity tessellation shims, `Occurrence` + `Body`
     transform composition, compound splitting, vertex welding/orientation, and
     `Project` / `Model` assembly.
   - `crates/ares-core/src/step.rs`: STEP BOM stripping, `StepCodec` decode at
     `DecodeDepth::Geometry`, UTF-8 part-name recovery and sequential numeric
     fallback, and public STEP import helpers.
3. **Format detection.** Extend `InputFormat` with `Step`, matching
   `ISO-10303-21;` after optional UTF-8 BOM and leading ASCII whitespace.
   Existing `ThreeMf` (`PK\x03\x04`) and `Stl` detection and slicing output
   remain unchanged and byte-identical.

## STEP contract (`libslic3r/Format/STEP`)

- **Deflection and limits:** `CadImportOptions` (aliased as
  `StepImportOptions`) defaults to `linear_deflection = 0.003` mm (mapped to
  `cadmpeg_tessellate::Options::chord`), `angle_deflection = 0.5` rad (mapped
  to `Options::angle`), and `split_compound = false`, with a bounded
  `max_vertices` cap per face for browser memory safety. Public entry points
  reject non-finite or `<= 0.0` deflections.
- **Units:** `cadmpeg-codec-step` converts STEP `LENGTH_UNIT` (`SI_UNIT` and
  `CONVERSION_BASED_UNIT` such as inches) to millimetres automatically.
- **Names and UTF-8:** Strip optional UTF-8 BOM before decoding. Because
  Part 21 defaults raw bytes `>= 0x80` to Latin-1, recover valid UTF-8 sequences
  from Latin-1-decoded names (preserving names such as `pièce` and `Gehäuse`);
  fall back to sequential `"1"`, `"2"`, … for empty or non-UTF-8 names per
  `STEP.cpp:204-275`.
- **Assembly and compound splitting:** Walk `Occurrence` and
  `ProductDefinition` nodes composing affine transforms with `Body.transform`.
  When `split_compound` is `false`, group each product/solid/shell/compound
  into one volume; when `true`, split compounds into `<name>-SOLID-<i>`,
  `<name>-SHELL-<i>`, and loose-face `<name>` volumes. Pack all non-empty
  volumes into a single `ProjectObject`; fail with `SliceError` when zero
  non-empty volumes are produced.
- **Tessellation parity shims:**
  - `cadmpeg-tessellate` shares an `EdgeCache` across adjacent faces so curved,
    filleted, and conical solids (including tilted-seam cones) remain
    watertight.
  - Planar faces whose loops use `EdgeCarrier::Free` take a planar `POLY_LOOP`
    triangulation fast-path so `FACETED_BREP` solids
    (`security_classification.step`) produce exact manifold triangles with zero
    open edges.
  - Loopless faces referencing `ProceduralSurface::Subset`
    (`RECTANGULAR_TRIMMED_SURFACE`) sample their `[u0..u1] x [v0..v1]` domain
    on the support surface so `GEOMETRIC_SET` surface models
    (`surface_model_geometric_set.step`) tessellate for both
    `split_compound = false` and `true`.

## Included and deferred behavior

Included for STEP:

- ISO-10303-21 AP203/AP214/AP242 B-rep solids, shells, compounds,
  `FACETED_BREP`, and `GEOMETRIC_SET` (`RECTANGULAR_TRIMMED_SURFACE`);
- automatic unit conversion to millimetres, assembly occurrence transforms,
  UTF-8 name recovery with sequential numeric fallback, and `split_compound`;
- configurable absolute `linear_deflection` and `angle_deflection` plus
  triangle-count preview;
- byte-in `ares-core` API wired through `PlaterSession`, CLI, WASM, and Web
  file import.

Deferred for STEP:

- STEP colors, materials, layers, PMI annotations, and presentation styles
  (`Format/STEP.cpp:489-554` creates `STEPCAFControl_Reader` and enables
  only `SetNameMode(true)` at `:504`);
- dead-code `StepPreProcessor::preprocess` / GBK temp-file rewriting;
- OpenCASCADE-specific C++ progress callbacks beyond cooperative cancellation.

## Failure model

- Non-finite or non-positive deflection options return `SliceError::InvalidInput`.
- Empty, malformed, wireframe-only, bodyless, or zero-volume STEP files return
  an explicit `SliceError` rather than an empty project.
- No fallback to external binaries, native C++ libraries, or temporary files on
  disk is introduced.

## Verification and exit criteria

Implementation follows test-first development with end-to-end verification:

1. **Upstream STEP fixture parity (`test_step.cpp`):** Verify
   `utf8_part_names.step`, `security_classification.step`,
   `cone_tilted_seam_pcurve.step`, `surface_model_geometric_set.step`, and
   `bear.step`, plus inch-unit scaling, multi-occurrence transforms, and
   malformed/wireframe rejection. Assert exact part names, volume counts,
   manifold/watertight edges (`open_edges == 0` for closed solids), bounding
   boxes, and end-to-end slicing to valid G-code.
2. **Downstream OrcaSlicer parity and non-regression:** Verify that slicing the
   extracted/exported mesh matches OrcaSlicer v2.5.0 on the same mesh, and that
   existing STL and 3MF parity suites remain unchanged.
3. **Adapter and Tier-1 build checks:** Verify CLI, WASM (`loadScene`,
   `PlaterSession`, `cadTriangleCount`), and Web import end-to-end, alongside
   `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo check --target wasm32-unknown-unknown -p ares-core -p ares-wasm`,
   `cargo build --target wasm32-unknown-unknown -p ares-wasm --release` (within
   Cloudflare Pages' 25 MiB asset budget), `cargo nextest run --workspace`, and
   the 400-LOC per-file rule.
