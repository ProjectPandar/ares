# OBJ colours, materials, and assembly-list import

Upstream truth: OrcaSlicer v2.5.0 (`40ecc66f7`). Ares ports the OBJ loader so
positional slicing accepts OBJ colour/material files and assemble-list OBJ
entries assign colours to extruders/facets exactly where Native does.

## Upstream contract

- `Format/objparser.cpp:21-379` parses `v` with optional `r g b [a]` using the
  C-locale `strtod` prefix rule (`:126-160`), including hexadecimal floats such
  as `0x1p3` and `0x10`: a missing number yields `0`, and the end pointer may be
  end-of-line, so `v x y z 1.0` and trailing blanks are accepted with missing
  `g`/`b` = 0. `has_vertex_color` is set before the colour fields are parsed,
  including when the line is then rejected. Malformed records are skipped line
  by line; an overlong line fails. `vt`, `vn`, `vp`, `o`, `g`, and `s` are
  validated but not stored. The parser keeps positions, vertex colours,
  `has_vertex_color`, `mtllib` names, `usemtl` face ranges, and face vertex
  indices only.
- `Format/objparser.cpp:380-672,716-753` parses MTL records `newmtl`, `Ka`,
  `Kd`, `Ks`, `Ke`, `Ns`, `Ni`, `d`, `illum`, `Tr`, `Tf`, and `map_Kd` (with
  texture-option skipping). Only `newmtl`, `Ka`, `Kd`, and `map_Kd` are stored;
  the other valid records are checked but discarded (material alpha is fixed at
  1.0). `mtlparse` resets `cur_mtl_name` at the start of each `mtllib` file
  (`objparser.cpp:722`), so records before that file's first `newmtl` are
  ignored; the Native-backed two-`mtllib` case verifies this. An unreadable
  MTL fails the load, a missing one is skipped.
- `Format/OBJ.cpp:38-241` (`load_obj`) resolves each `mtllib` as an existing
  path or relative to the OBJ directory, builds one mesh, validates polygon
  arity and indices, flips negative-volume meshes and their UV corners, and
  records clamped vertex colours; per-face material colours use
  `clamp(Ka + Kd)` when every channel sum is `<= 1`, otherwise `Kd`, with
  fixed alpha 1.0; `map_Kd` sets `has_uv_png`; a missing material records the first
  `lost_material_name` and leaves that face without colour. An empty mesh is
  rejected (`Format/OBJ.cpp:225-235`).
- `Model.cpp:318-455` `read_from_file` accepts `.obj` through `load_obj`;
  the positional CLI route treats coloured/MTL OBJ as ordinary geometry with
  its single default extruder (`OrcaSlicer.cpp:1723-1790,2027-2034`).
- `OrcaSlicer.cpp:823-1094` (`construct_assemble_list`, OBJ branch
  `896-956`) loads each `.obj` entry, rejects `lost_material_name` and
  `face_colors.len() < triangle_count` when face colours exist, then:
  - vertex colours (`931-937`): cluster with
    `convert_obj_cluster_colors` (`762-816`) and call
    `Model::obj_import_vertex_color_deal` (`Model.cpp:3306-3424`);
  - face colours without `map_Kd` (`938-945`): cluster and call
    `Model::obj_import_face_color_deal` (`Model.cpp:3426-3456`);
  - coloured OBJ objects ignore the list's filament as object/volume
    extruder; plain OBJ uses `assemble_object.filaments[0]` (`963-973`).
- `OrcaSlicer.cpp:732-760,1019-1032`: merged group volumes use the source
  object's `config.extruder()`, including a `print_params` override; copies of
  plain objects overwrite the inherited extruder with the list filament.
- `Model.cpp:3297-3304,3306-3456` maps one-based filament ids to facet states
  via `CONST_FILAMENTS` and `TriangleSelector` serialization
  (`TriangleSelector.cpp:1717-1800`). Vertex-colour faces write whole-triangle
  states or the mixed-colour split encodings; face colour writes the
  whole-face state. The first output filament id becomes object and volume
  extruder.
- `OrcaSlicer.cpp:762-816` clusters with `ObjColorUtils` (`QuantKMeans`,
  BGR→8-bit Lab, k-means++ with OpenCV RNG, automatic cluster count up to
  `EnforcerBlockerType::ExtruderMax` = `Extruder32` = 32,
  `TriangleSelector.hpp:66`), appends cluster colours to the shared
  `all_colours` until 32, and maps overflow clusters to the nearest existing
  colour with `calc_color_distance` (`slic3r/GUI/GuiColor.cpp:37-45`,
  `slic3r/Utils/ColorSpaceConvert.cpp:111-116,240-243`). The OpenCV RNG is a
  value created once per assemble-list load (`OrcaSlicer.cpp` process state),
  not a process-wide thread-local, so two slices on one thread restart at
  `0xffffffff`. Palette overflow matching uses `std::sort`'s exact
  libstdc++ permutation (`geometry/clipper/ordering/gcc.rs`), including
  duplicate-distance ties.
- `ObjColorUtils.hpp`: `normalized()` returns a zero vector unchanged;
  Eigen's 3-vector association (`x + (y + z)`) applies to `dot` and
  `squaredNorm`; `PI` is double, so the largest-angle `PI - a - b` is
  subtracted in double before rounding to float.
- `MultiMaterialSegmentation.cpp:2275` projects painted facets with the
  centred transform cast as a float matrix; `:2375-2432` segments each island
  (an `ExPolygon` with its holes) on its own: contour ranges are taken in
  EdgeGrid order, a single-colour island emits its own `ExPolygon`, otherwise
  the island builds a graph and unions per-colour faces when the island has at
  most 64 contours, then appends in island order; `:727-770` sorts painted
  lines with a total order over contour, segment, distance, length, colour, and
  endpoints.
- `TriangleSelector.hpp:32-70,293-307` and
  `TriangleSelector.cpp:1855-1870,1954-1992`: serialized painting uses two
  extension nibbles for states 18..32, and `FacetsAnnotation` accepts states
  up to 32 for both `paint_color` and `paint_supports`; a Native 3MF with 32
  painted states loads unchanged.
- Voronoi parity depends on the vendored `boostvoronoi` matching the Boost
  headers and GCC libstdc++ `std::sort` (`stl_algo.h` introsort loop, median
  swap, heapsort `make_heap`): equal site-event keys must keep the same
  sorted order, and `robust_fpt` division has no finite/NaN assertions in
  upstream.

## Ares destination and scope

- `crates/ares-core/src/project/obj.rs`, `project/obj/{parser,mtl,number,colour,opencv,tables}.rs`:
  extend the OBJ parser with vertex colours, validation-only `vt`/`vn`/`vp`,
  `mtllib`/`usemtl`, MTL validation and the `ObjInfo` colour contract while
  preserving geometry errors and volume centring. `number.rs` ports the
  C-locale prefix parser (including hex floats) once for OBJ and MTL. MTL
  current material state lives in `MtlData` and is reset at the start of each
  `mtllib` file. Filesystem MTL resolution stays an adapter callback so core
  remains wasm32-neutral.
- `crates/ares-core/src/project/obj/colour.rs`: exact OpenCV 8-bit Lab,
  k-means++ clustering with an owned RNG, `all_colours` mapping and
  facet-state writer; largest-angle arithmetic matches `ObjColorUtils.hpp`.
- `crates/ares-core/src/project/domain/assembly.rs`,
  `assembly/list/{mod,append}.rs`: accept OBJ entries in assemble lists and
  positional `--assemble`, attach parsed facets/extruders, apply group/copy
  extruder rules, and carry cluster colours to filament-slot expansion.
- `crates/ares-core/src/project/facets_annotation.rs`,
  `region_graph/painted.rs`, `domain/filament_remap.rs`: use the upstream
  32-state `EnforcerBlockerType::ExtruderMax` limit for triangle codes and
  filament remapping.
- `crates/ares-core/src/project_slice/region_slices/painted/{mod,projection,painted_lines}.rs`:
  project with the cast float centred matrix, segment each island separately
  (single-colour island or per-island graph with <=64-contour union), and keep
  the upstream total-order painted-line comparator.
- `crates/ares-core/src/profiles/entry/load_settings.rs`: expand loaded
  filament presets and apply the OBJ palette before composition.
- `crates/ares-cli/src/direct_stl/inputs.rs` and `src/assembly.rs`: pass the
  OBJ path directory to the MTL resolver and plumb CLI print overrides.
- `vendor/boostvoronoi/src/libstdcxx_sort.rs` and
  `extended_scalar/robust_fpt.rs`: match GCC libstdc++ sorting and Boost's
  `robust_fpt` division semantics for deterministic Voronoi output.

Deferred: GUI texture painting, `TexturedMesh`/PNG texture displacement
(`map_Kd` is detected only to set `has_uv_png` and skip face-colour
conversion, matching Native assemble-list loading), UV storage beyond face
parsing, and mipmap/path resolution for textures.

Not part of this slice: STEP colours, materials, layers, or PMI.
`Format/STEP.cpp:489-554` creates `STEPCAFControl_Reader` and enables only
`SetNameMode(true)` at `:504`; ARD-0115 defers those features.
