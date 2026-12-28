# Measure core plane storage: flat facets and borders

## Upstream boundary

OrcaSlicer v2.5.5 `src/libslic3r/Measure.cpp:104-313` (`MeasuringImpl::update_planes`) and `SurfaceMesh.hpp:36-155` keep each plane's sorted facet list and its border point loops in per-plane/per-border vectors. Ares keeps the same partition, facet sorting, border walk order, failed-border plane clearing (`PLANE_FAILURE`) and `get_plane_triangle_indices` results; only the backing layout changes.

## Storage

`crates/ares-core/src/measure/planes.rs` stores all planes in flat arrays with offsets:

- facets: `facet_data: Vec<u32>` plus `facet_offsets: Vec<u32>` (`planes + 1` entries); each plane slice is sorted in place, same order as upstream's `std::sort`.
- borders: `border_points: Vec<Vec3>` plus `border_offsets: Vec<u32>` (`borders + 1`) and `plane_border_offsets: Vec<u32>` (`planes + 1`); each plane slice yields the same border sequence as upstream and failed planes are cleared.
- normals: `plane_normals: Vec<[f32; 3]>` (seed float normal cast to `Vec3` when features are extracted).
- lazy feature cache: `surface_features: Vec<Option<Box<[SurfaceFeature]>>>`; feature extraction still happens per plane on first `get_plane_features`/`get_feature`.

`topology::plane_borders` now appends border points directly into the flat arrays (with rollback on `PLANE_FAILURE`) and reuses one `visited` scratch buffer per `Measuring::new`; no `Vec` per plane or per border is stored. Border capacity is reserved from the number of boundary half-edges plus a small slack for transient walk truncation, so the final build never doubles the border point buffer. No lazy borders and no other algorithm are used.

## Measured result (`big.3mf`, 1,398,000 triangles, 699,002 vertices, 644,568 planes)

- Native release: `Measuring::new` ~0.60-0.83 s; RSS delta 143-145 MB (peak ~202-204 MB), down from 960-1176 ms and 317.8 MB delta (peak 377 MB).
- wasm32 `+simd128` under Bun: `Measuring::new` ~0.73-1.0 s; linear memory after `bench` 199,950,336 bytes from 59,834,368 bytes after loading (`delta 140,115,968` bytes), down from 363,069,440 bytes (`delta 303,235,072`). Wasm memory never shrinks, so the after-build high-water number is the browser cost.
- Native retained flat capacities measured ~104 MB (7.7 MB normals, 5.6 MB facets, 2.6 MB facet offsets, 64.5 MB border points, 2.6 MB border offsets, 2.6 MB plane border offsets, 10.3 MB lazy feature cache, 5.6 MB face-to-plane).
