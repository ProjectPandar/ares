# Explicit rotation in unsliced STL 3MF export

## Scope

The top-level `--export-3mf` action accepts `--rotate DEGREES` and `--scale RATIO` for one STL input when the export is unsliced, arrangement is disabled, and both machine/process and filament presets are explicitly loaded. Rotation operates around the Z axis. The no-transform path and every existing export route retain their current behavior.

This slice covers the routes shaped like:

```text
--arrange 0 --rotate DEGREES
--arrange 0 --scale RATIO
--load-settings MACHINE;PROCESS --load-filaments FILAMENT
--export-3mf PROJECT.3MF INPUT.STL
```

The route continues to write one unsliced project archive and its action report. The transform is applied after STL import and unit conversion, before the project is exported. X/Y rotation, unit conversion, grounding, refresh options, arrangement, multiple inputs, and sliced export remain separate routes.

## Native behavior

References use OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`src/libslic3r/PrintConfig.cpp:12984–12988` registers the Z rotation option as a degree-valued float with a zero default. During `CLI::run`, `src/OrcaSlicer.cpp:5069–5073` converts the option with `Geometry::deg2rad` and calls `ModelObject::rotate` for every loaded object. `src/libslic3r/Model.cpp:1958–1965` rotates every volume, recenters the object around the transformed raw bounds, and invalidates the bounds.

`src/libslic3r/PrintConfig.cpp:13030–13034` registers the scale option as a positive float factor. During `CLI::run`, `src/OrcaSlicer.cpp:5142–5152` validates the factor and scales every loaded object.

The rotation changes the serialized model pose and model-settings matrix while preserving the imported mesh bytes. Native writes the transformed model through the ordinary project writer at `src/OrcaSlicer.cpp:8081–8086`.

The GUI exposes the same model rotation operation through `src/slic3r/GUI/Gizmos/GLGizmoRotate.cpp:662–667`, where stopping a gizmo drag calls `m_parent.do_rotate(L("Gizmo-Rotate"))`.

## Ares boundary

The CLI already parses Z rotation into the ordered `CliSavedProjectTransform` sequence in `crates/ares-cli/src/args/saved_transform.rs`. Its direct-STL import path applies that sequence in `crates/ares-cli/src/direct_stl/inputs.rs:78–106`, after optional unit conversion and before slicing.

The unsliced STL export path imports models in `crates/ares-cli/src/export_3mf/stl.rs:9–24` and sends the single model to `export_imported_stl_3mf_with_arrange_options` at `:57–63`. Extend that import seam to apply the existing ordered transform sequence. Extend route admission only for the scoped single-STL unsliced export shape. The existing `ImportedStl::apply_cli_transform` operation in `crates/ares-core/src/project/domain/stl_units.rs:116–130` reuses the volume rotation, raw-bound recentering, scale, and project serialization already used by direct STL slicing.

The implementation must preserve the imported mesh and source provenance. It must carry the transform through the existing component and build-item writer. It must not bake transformed vertices into the mesh or add a second rotation implementation.

## Public parity coverage

Use the existing asymmetric STL export fixture and explicit centered machine, process, and filament presets. Run Native before Ares in the official and seeded lanes with identical argv.

- Omitted rotation is the control.
- `--rotate 30` changes the ordered `3D/3dmodel.model` and `Metadata/model_settings.config` members while retaining the mesh member and the remaining archive members.
- `--rotate 90` changes the same pose members and differs from the 30-degree result.
- `--scale 0.5` and `--scale 2` change the same pose members while retaining the mesh member and match Native in both lanes.
- Each successful archive has the same ordered member inventory and the same report after normalizing only the existing elapsed fields `prepare_time` and `export_time`.
- Exit status, standard output, standard error, archive member order, and every uncompressed member byte are compared.
- The failing-first test commit must show the two explicit rotation cases rejected by Ares while Native succeeds, and the omitted control matching Native in both lanes.
- The implementation commit must turn both rotation cases into full Native matches in both lanes.

The frozen parity root `crates/ares-cli/tests/orca_parity.rs` remains unchanged. Register any new cases from the existing `export_3mf` parity module or its child modules.
