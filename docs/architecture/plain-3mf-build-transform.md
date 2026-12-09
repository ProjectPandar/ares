# Preserve plain 3MF build transforms in unsliced export

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Load and place the mesh

`src/libslic3r/Model.cpp:467–472` dispatches generic 3MF to `load_bbs_3mf`.
In `src/libslic3r/Format/bbs_3mf.cpp`, `_handle_start_item` reads the
build matrix and records it for the new instance (`:4117–4134,
4361–4398`). The end-of-model handler applies each recorded matrix
(`:3765–3772`). `_apply_transform` (`:4464–4472`) sets the whole matrix
only when it is finite and the linear part is invertible under Eigen's
`FullPivLU`. Otherwise it leaves the default identity instance in place,
ignoring both the input linear part and translation. The function returns
without aborting the load. Keep this fallback, not an export rejection.

The active `_generate_volumes_new` path does not bake the instance
matrix into the `TriangleMesh`; it corrects negative indexed winding
before creating a volume (`:5329–5346`). `Model.cpp:1402–1412,2793–2810`
centers the local mesh and puts its bounding-box center in the volume
translation. With one volume, the importer transfers the composed
world-space volume offset to the instance and zeroes the volume offset
(`bbs_3mf.cpp:2337–2358`). Preserve the linear matrix and apply it to the
local center before adding the input translation. This leaves the
component transform at identity for a plain mesh. Do not decompose the
matrix or use its determinant sign to modify local face order.

The CLI calls `ModelObject::ensure_on_bed` for generic imports
(`src/OrcaSlicer.cpp:1968–1979`). With default `allow_negative_z=false`
(`Model.hpp:519`), the instance drops by the transformed mesh's minimum
Z (`Model.cpp:1896–1919`). `update_min_max_z` (`:1644–1672`) takes the
minimum of the matrix's linear Z row dotted with each centered vertex,
then adds instance Z. Do not use the local height or transformed
bounding-box corners. `bbs_3mf.cpp:
7417–7448,7844–7876` writes the final instance matrix to the assembly
build item as 12 values in column order. The assembly component matrix
comes separately from the volume (`:7527–7565`).

## Scope and verification

Replace the translation-only restriction for the existing plain,
metadata-free, one-mesh, one-printable-item input to unsliced 3MF export.
Keep the centered indexed mesh and winding behavior. Do not change
saved project admission, source provenance, the standalone STL exporter,
or admit additional metadata, components, objects or build items.

Use an asymmetric millimetre tetrahedron with an off-origin center.
Exercise X reflection with outward and inward winding, Z reflection,
quarter-turn rotation, and nonuniform scale. Include a zero X scale with
nonzero authored translation: Native exports it with identity linear
part and the same centered object. Use translation-only outward and
inward cases as controls, and compare the singular case to a separately
exported identity-input control in Native. Run the actual unsliced CLI
with `--arrange 0 --orient 0` and the same flattened presets in both
reference lanes and Ares. Compare the complete unmodified
`3D/Objects/model_1.model` and `3D/3dmodel.model` members against live
Native. Counts and decoded matrices are diagnostic; neither replaces
the member comparisons.
