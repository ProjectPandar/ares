# Plain 3MF `--export-stl`: geometry and placement from the project loader

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). One load feeds
every STL export route:

- **Load** (`Format/bbs_3mf.cpp`):
  - the object is named at `:2298-2304`;
  - the winding is flipped when the volume is negative at `:5343`;
  - `center_geometry_after_creation` centres the mesh (`Model.cpp:2793-2808`);
  - `_apply_transform` (`:4464-4472`) sets the build item on the instance;
  - the single-volume fold (`:2337-2358`) leaves the volume at identity and
    the instance at `item * translate(center)`.
- **Grounding:** `OrcaSlicer.cpp:1978` runs `ModelObject::ensure_on_bed` right
  after the load, before any unit conversion (`:4961-4972`) and before
  orientation or arrangement.
  - `update_min_max_z` (`Model.cpp:1644-1667`) takes `min_z`, the minimum of
    `row_z(M) · p` over the volume's f32 vertices, plus `M`'s Z translation.
  - `translate_instances(z_offset * UnitZ)` (`:1896-1921`) adds `-min_z` to
    the instance.
- **Unit conversion:** `convert_from_meters`/`convert_from_imperial_units`
  (`Model.cpp:1003-1041`) call `scale_mesh_after_creation` (`:1991-1998`) on
  objects below the threshold. That scales the geometry; the folded volume
  has no offset to scale, and the instance is not grounded again.
- **Orientation** (`orientation::orient`, `Model.cpp:1883-1921`) and
  **arrangement** start from that loaded instance, linear part included.
- **Export:** `ModelObject::mesh()` (`Model.cpp:1675-1703`) applies each matrix
  through `its_transform` (`deps_src/admesh/stl.h:362-366`), one f32 cast per
  matrix.

## Ares today: a second loader

`crates/ares-core/src/project/export_stl/geometry.rs::plain` (L3) does not
use `load_project`, the project loader. It keeps its own copy of the load:

- it parses `ModelDocument` itself;
- `orient_imported_mesh` flips the winding;
- `Mesh::imported` centres the mesh and keeps the centre and the build
  translation in separate `center` and `offset` fields.

Since the raw-route placement slice, raw plain meshes use one matrix. The
other routes still place through the split fields:

- **Arranged and orient routes:** `orientation_model` builds the instance from
  `center + offset`, so it refuses build items with a linear part.
- **Unit-converted meshes:** `place_vertex` casts twice, and its grounding
  comes from unscaled data in another order.

Measured against live Native in both lanes: 60 plain inputs over six routes
(raw, default arranged, orient raw, orient arranged, convert-unit raw,
convert-unit arranged). The inputs are the 52 from the placement premise plus
8 crafted below the unit thresholds.

| Route | Base | Project loader |
|---|---|---|
| raw | 60 equal | 60 equal |
| arranged | 43 equal, 3 differ, 14 refused | 59 equal, 1 refused |
| convert raw | 51 equal, 6 differ, 3 refused | 60 equal |
| convert arranged | 44 equal, 2 differ, 14 refused | 59 equal, 1 refused |
| orient raw | 37 equal, 10 differ, 13 refused | 50 equal, 10 differ |
| orient arranged | 37 equal, 10 differ, 13 refused | 49 equal, 10 differ, 1 refused |

Notes on the table:

- **Differences on the arranged routes.** Base leaves a Z grounding residue of
  `-8.9e-16` where Native writes `0.0` (cylinders, an inch box). On the
  convert raw route, base differs on two corpus inputs and four crafted ones.
- **Orient differences.** The 10 are the same inputs in base and with the
  project loader, with byte-identical Ares output. They are an existing gap
  in the orientation port, unchanged here.
- **Remaining refusals:**
  - the object-name match on the arranged routes (`tower`), which has its own
    slice;
  - a mirrored item on orient plus arrange, for which
    `arranged_instance_placements` returns no plate placement (deferred).

## Ares destination

- **`export_stl/geometry.rs::plain`:**
  - Keeps the byte-level admission checks:
    - archive members;
    - one root model relationship;
    - `check_plain_xml`. It also checks a millimetre `unit`, `type="model"`
      objects, a non-empty build, and as many build items as objects.
  - Takes every object from `crate::load_project`:
    - the name;
    - the centred and wound mesh;
    - the `printable`/`auto_drop` flags;
    - the instance, as `instance.then(volume)`, which covers folded and
      unfolded single volumes alike.
  - Refuses an object without exactly one volume and one instance.
  - The `ModelDocument` parse, `orient_imported_mesh` and the plain use of
    `Mesh::imported` go. `Mesh::imported` stays for STL.
- **`export_stl/geometry/mesh.rs`:**
  - `Mesh::plain` grounds the loaded instance once, as `ensure_on_bed` does,
    on the unscaled vertices. Unit conversion then scales the vertices only.
  - `plain_instance: Option<Transform3d>` (it replaces `plain_item`) holds
    that grounded instance.
  - `placed_vertices` applies it with one cast. Unit-converted plain meshes
    are included.
  - `require_translation_only` goes.
- **`orientation_model`:** hands the grounded instance to
  `ImportedStl::with_plain_instance` (it replaces `with_plain_instance_offset`),
  so orientation and arrangement start from the full loaded instance. The
  arranged and orient routes stop refusing non-translation plain items.

## Included behaviour

- **Arranged and orient routes:** plain items with any full-rank linear part.
- **Convert-unit routes:** unit-converted plain objects, whatever their item
  matrix.
- **Arranged Z grounding:** follows the loaded instance. That closes the
  `-8.9e-16` gap.

## Deferred behaviour

- **The 10 orient differences**, unchanged by this slice. They are an
  orientation port gap.
- **Mirrored item on orient plus arrange:** still refused, now because the
  arranged project yields no placement.
- **The arranged object-name match refusal (`tower`):** its own slice.
- **STL inputs:** they keep `Mesh::imported` and the two-cast placement.

## Witnesses

Each witness is built in the test, compared byte for byte against live Native
in both lanes, and fails on the base.

1. **Arranged, rotated about X:** inexact box rotated 30° about X.
2. **Arranged, mirrored in X:** inexact box mirrored in X.
3. **Arranged, cylinder with a fractional translation:** the Z residue.
4. **Orient raw, rotated about Z:** inexact box rotated 90° about Z.
5. **Orient arranged, scaled:** inexact box scaled by 2.
6. **Convert raw, inch-scale box with a fractional translation.**
7. **Convert raw, meter-scale box rotated about X.**
8. **Convert raw, mixed:** an inch-scale and a millimetre-scale object, of
   which only the first converts.
9. **Convert arranged, inch-scale box rotated about Z.**
