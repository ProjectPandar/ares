# Convert saved 3MF plate units from the CLI

Admit `--convert-unit` on the saved-project slice route that retains its
embedded presets (`ares --slice N --outputdir DIR --convert-unit PROJECT.3mf`).
Infer each object's unit from its model-part solid volume, scale small
objects' raw mesh geometry as Native does, and run the conversion in argv
order with the other saved-project transforms. Keep standalone STL
conversion on its existing path.

## Native source and order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in this section are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:12967–12970` declares `convert_unit`.
   `OrcaSlicer.cpp:4961–4972` queues `convert_units` in `m_transforms`
   alongside scale and rotation; `Config.cpp:1865–1872,1910–1917` keeps each
   key's first argv position. The transform loop (`OrcaSlicer.cpp:4909`) runs
   each operation once in that order, so `--scale` before `--convert-unit`
   changes the solid volume that unit inference observes.
2. `Model.cpp:1999–2021` (`convert_units`) calls `convert_from_meters(true)`
   and `convert_from_imperial_units(true)`:
   - `Model.cpp:975–1041` (`looks_like_saved_in_meters`) returns true when any
     object's `get_object_stl_stats().volume` is below `0.008`. It is checked
     first and does not fall through to inch conversion.
   - `looks_like_imperial_units` returns true when an object below `8.0` is
     not cut, or its cut ID has no same-cut sibling at or above `8.0`
     (`Model.cpp:1013–1040`).
   - `get_object_stl_stats` (`Model.cpp:2620–2646`) sums each model-part
     volume's signed mesh volume multiplied by the absolute determinant of
     the volume matrix composed with the first instance matrix.
3. `Model.cpp:1990–1998` (`scale_mesh_after_creation`) scales every selected
   object's raw mesh vertices by binary32 factors: `1000` for meters and
   `25.4` for inches (`Model.cpp:3151–3165` and
   `TriangleMesh.cpp:258–277`). The saved importer has already moved a
   single-volume object's volume offset into its instance offset
   (`bbs_3mf.cpp:2337–2360`), so the scaled volume offset is zero there;
   objects with multiple volumes keep and scale their volume offsets.
   `source_provenance` records `converted_from_meters` or
   `converted_from_inches` on each converted volume.

## Observed Native behavior

Using a saved 3MF exported from the notched prism fixture, with only its mesh
vertices scaled for the unit fixture and its component/item offsets intact:

| Fixture | Options | Native XY extent | Layers |
| --- | --- | --- | --- |
| millimeters | `--convert-unit` | 28 x 12 | 10 |
| meters (`0.001` mesh) | `--convert-unit` | 28 x 12 | 10 |
| inches (`1/25.4` mesh) | `--convert-unit` | 28 x 12 | 10 |
| meters | `--ground-face-normal 1,0,0 --convert-unit` | 28 x 12 | 10 |
| meters | `--convert-unit --ground-face-normal 1,0,0` | 2 x 12 | 140 |
| millimeters | `--scale 0.1 --convert-unit` | 71.12 x 30.48 | 17 |

The meter fixture without conversion fails with exit `156` ("No layers were
detected"); conversion restores the same 10-layer prism at center `(66,66)`.
With ground-face selection first, the tiny meter faces are below the lay-on
face edge threshold and the object remains ungrounded; after conversion the
grounded prism has 140 layers. Scaling before conversion shrinks the solid
volume into the inch range, so Native converts by `25.4` after the `0.1`
scale. The reverse orders fail or differ accordingly.

## Rust destination

Remove the saved-project rejection in `direct_stl.rs`. Add
`CliSavedProjectTransform::ConvertUnit` to the ordered transform sequence for
the retained-preset saved route only, with its first argv position; standalone
STL conversion remains on the existing route and is not added to that
sequence. Accept it alongside the existing saved-project scale, rotation, and
ground entries in any argv order.

In the core project domain, compute per-object solid volume from model-part
volumes using the binary32 mesh volume and the absolute determinant of the
volume transform composed with the first instance transform. Select meters
when any object is below `0.008`; otherwise select inches with the Native
cut-family rule for objects below `8.0`. For each selected object, scale raw
mesh vertices in binary32 by `1000` or `25.4`, scale the volume offset for
multi-volume objects, leave single-volume offsets on their instance/component
placement, record the matching source provenance, and refresh the mesh
preparation metadata used by later processing. Return without change for
millimeter projects.
