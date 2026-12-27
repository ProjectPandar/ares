# STEP Trimmed Cone/Torus Surfaces and ISO-10303-21 Latin-1 Part Names

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/STEP.cpp:585-655` (`Step::mesh`): runs OCCT `BRepMesh_IncrementalMesh` across all faces of every solid, shell, and `GEOMETRIC_SET` surface patch, including elementary trimmed conical and toroidal surfaces (`RECTANGULAR_TRIMMED_SURFACE` over `CONICAL_SURFACE` / `TOROIDAL_SURFACE`).
- `OrcaSlicer/src/libslic3r/Format/STEP.cpp:216-220,490-493` (`getNamedSolids`, `Step::load`) and `OrcaSlicer/tests/libslic3r/test_step.cpp:42-55`: `Step::load` validates UTF-8 STEP inputs; OCCT decodes standard ISO-10303-21 string escapes (`\X\E9`, `\X2\00E9\X0\`, etc.) into UTF-8 so `StepPreProcessor::isUtf8(name)` preserves them, while raw non-UTF-8 byte names fall back to sequential `"1"`, `"2"`, etc.

## Ares Destination Boundary

- `crates/ares-core/src/cad/subset.rs` (`tessellate_subset_surface`): add `SolvedSurfaceGeometry::Cone` and `SolvedSurfaceGeometry::Torus` arms using `cadmpeg_ir`'s exact $(u, v)$ carrier parameterizations (`local_radius = r0 + v * tan(half_angle)` for cones; `ring = R + r * cos(v)` for tori) so loop-less `RECTANGULAR_TRIMMED_SURFACE` patches on cones and tori tessellate cleanly.
- `crates/ares-core/src/step.rs` (`decode_and_tessellate`, `step_triangle_count`, `normalize_step_name`): pass whether the raw STEP input bytes are valid UTF-8. Keep raw UTF-8 byte recovery when ISO-8859-1 decoded multi-byte UTF-8 sequences, preserve already-decoded ISO-10303-21 Latin-1 escapes (`U+0080..=U+00FF`, such as `\X\E9` / `\X2\00E9\X0\`) when the STEP input itself is valid UTF-8, and continue falling back to sequential `"1"`, `"2"`, ... for raw non-UTF-8 inputs (such as GBK bytes).

## Included & Deferred Behavior

- **Included**: `RECTANGULAR_TRIMMED_SURFACE` over `CONICAL_SURFACE` and `TOROIDAL_SURFACE` in `GEOMETRIC_SET`, ISO-10303-21 `\X\XX` and `\X2\00XX\X0\` Latin-1 part names, raw UTF-8 part names (`utf8_part_names.step`), and sequential numeric fallback for non-UTF-8 byte names.
- **Deferred**: Non-analytic procedural subsets (e.g. loop-less trimmed NURBS) remain deferred; `ares-cli` STEP `--slice` convenience routing remains unchanged.

## Verification

Unit and integration tests in `crates/ares-core/tests/cad_step_import.rs` covering trimmed cone/torus dimensions and triangle counts, `\X\E9` and `\X2\00E9\X0\` Latin-1 part name preservation, raw non-UTF-8 fallback to `"1"`, plus `ares-wasm` STEP entry points and `ares-core` `--no-default-features`.
