# CLI slicedata cache

Port the OrcaSlicer v2.5.0 slicedata cache at upstream `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The source boundary is `src/libslic3r/Print.cpp::Print::export_cached_data` and `load_cached_data`, with the CLI dispatch in `src/OrcaSlicer.cpp`. This is a cache of an already-sliced `PrintObject`; it is not a project archive and it must not become a second slicing pipeline.

## Native contract

`Print.hpp:1088-1089` declares the two operations and `PrintBase.hpp:437-438` provides the virtual defaults. `PrintConfig.cpp:12740-12750` registers `export_slicedata` and `load_slicedata` as directory-valued options. The cache is JSON, not cereal or a binary archive. The `to_json`/`from_json` helpers are local to `Print.cpp:5987-6615`; no cereal helper participates in this format.

### Directory and files

The CLI chooses a one-based plate directory:

```text
<slicedata-root>/1/obj_<identify_id>.json
<slicedata-root>/2/obj_<identify_id>.json
```

`OrcaSlicer.cpp:7093-7113` loads `<root>/<plate>` and `:7245-7261` exports to the same path. `export_cached_data` first removes and recreates the leaf directory (`Print.cpp:6640-6710`), then writes one file for every non-shared print object. The parent root is not recursively created by this function, so the CLI adapter must create or validate the root before invoking it. A shared object is skipped (`:6715-6725`). The file identity is `loaded_id` when positive, otherwise the model instance ID (`:6715-6725`, `:6919-6946`).

Each file is terminated by a newline. `with_space == false` uses `json.dump(0)`; `with_space == true` uses one tab of indentation (`Print.cpp:6882-6893`). The CLI selects `with_space` from its logging level (`OrcaSlicer.cpp:7251-7253`). The writer emits keys in the source object's alphabetical order (`nlohmann::json` sorts object keys). The serializer preserves that order and the exact newline/token layout for the selected mode.

The CLI exports each plate immediately after that plate's G-code is written and exits at the first failing plate (`OrcaSlicer.cpp:7245-7257`). For a multi-plate `--slice 0` run the adapter must therefore export in plate order during the plate-completion callback, not after all plates finish. A leaf creation failure removes that plate's leaf, leaves the G-code in place, and reports `-53` (exit `203`) without processing later plates.

### JSON envelope

The root object has these keys, emitted by `Print.cpp:6715-6855`:

| Key | Shape and meaning |
| --- | --- |
| `name` | Model object name. |
| `identify_id` | File identity selected from the model instance. |
| `layers` | Ordered ordinary `Layer` records. |
| `support_layers` | Ordered `SupportLayer` records. |
| `first_layer_groups` | Ordered grouped-volume records. |

`tree_support_layers` exists as a key constant (`Print.cpp:5910-5913`) but is not emitted by v2.5.0. A compatible reader must not invent it or treat its absence as a serialized empty tree-support collection.

An ordinary layer is created by `convert_layer_to_json` (`Print.cpp:6645-6688`) and contains:

- `print_z`, `height`, `slice_z`, and `layer_id`;
- ordered `sliced_polygons`, each an `ExPolygon`;
- ordered `sliced_bboxes`, each `[min_x, min_y, max_x, max_y]`;
- ordered `overhang_polygons` and `overhang_bbox`;
- ordered `layer_regions`.

The geometry helpers (`Print.cpp:5987-6077`) define the wire representation. Points are flat numeric `x,y` pairs; an `ExPolygon` is `{contour: [...], holes: [[...], ...]}`; a `Surface` contains `expolygon`, `surface_type`, `thickness`, `thickness_layers`, `bridge_angle`, and `extra_perimeters`. The 2D `Polyline` helper used for unsupported bridge edges contains `points` and ordered `arc_fitting` records. An extrusion path's `polyline` is a `Polyline3` array of ordered `[x,y,z]` points. An arc record contains its arc flags, angles, endpoints, direction, radius, center, and fitting indices.

A `LayerRegion` is serialized by `to_json(LayerRegion&)` (`Print.cpp:6142-6240`) with:

- `config_hash` for matching the project print region;
- `slices` and `raw_slices`;
- `thin_fills`;
- `fill_expolygons`, `fill_surfaces`, and `fill_no_overlap_expolygons`;
- `unsupported_bridge_edges`;
- `perimeters` and `fills`.

The extrusion representation is recursive (`Print.cpp:6079-6140`). An entity has `entity_type` of `path`, `multipath`, `loop`, or `collection`. A collection carries `no_sort` and `entities`; the other entity forms carry `paths`. Each path carries `polyline`, `mm3_per_mm`, `width`, `height`, `role`, and `no_extrusion`. A loop additionally carries `loop_role`. Arrays are ordered and must not be sorted.

The writer/reader formats are not mutually compatible in Native. The writer emits `ExPolygon` as `{contour: [...], holes: [[...]]}` (`Print.cpp:6021-6035`) and extrusion polylines as arrays of `[x, y, z]` points (`:6051`, `:6060-6077`), while the reader's `from_json(ExPolygon&)`/`from_json(Polyline&)` expects the object form with `points` and `arc_fitting` keys (`:6285-6310`, `:6345-6353`). Native therefore fails to load its own exported cache (`nlohmann` `type_error.305`, observed falling back to a plain slice). Ares ports `to_json`/`from_json` as-is: the exporter writes Native's exact format; the reader accepts only Native's object-form `Polyline`/`ExPolygon` payload and rejects array-form payloads with a typed wrong-type error, triggering the CLI's fallback. No dual-format reader is added.

A support layer reuses the ordinary layer fields and adds `interface_id`, `support_type`, `support_islands`, and `support_fills` (`Print.cpp:6760-6820`). A first-layer group contains `group_id`, `volume_ids`, and `slices` (`:6241-6258`, `:6840-6870`). During export volume IDs are converted to indexes within the shared model object's volume vector (`Print.cpp:6840-6870`). During load those numbers are indexes into the target object's volume vector, not `ModelVolume::id` values: `load_cached_data` resolves each index through `obj->volumes[index]` (`Print.cpp:7075-7102`, especially `:7086-7099`) before using the resolved volume IDs. Ares keeps the indexes as the target `ProjectObject.volumes()` positions (the same vector order used by `Brim.cpp:529-559`), preserving cache order, `group_id`, and `slices`. An out-of-range index returns `SliceDataError::InvalidVolumeIndex`; Native returns `CLI_IMPORT_CACHE_LOAD_FAILED` (`-57`, `Utils.hpp:78`), which the CLI probe treats as the normal-slice fallback. Probe `bad-group-index` (`volume_ids[0]=99`) has Native and Ares exit 0, identical normalized `plate_1.gcode`, and equal `result.json`; the live parity test is `slicedata_load_out_of_range_group_volume_index_falls_back_like_native`.

### Load semantics

`load_cached_data` clears ordinary and support layers before locating matching object files (`Print.cpp:6919-6950`). It parses files in parallel (`:6950-6985`), creates layers and regions, then extracts layer payloads, support payloads, and first-layer groups (`:6995-7129`). A region's `config_hash` must match a region already present in the target project; otherwise loading fails with the cache-not-usable result (`:7015-7032`). Missing files are skipped, which is how shared objects remain outside the cache.

The load path is followed by `print->process(nullptr, true)` (`OrcaSlicer.cpp:7093-7113`): Native skips slice, perimeter, infill, support, and curl stages for objects with loaded layers, while objects without a cache payload or with zero loaded layers enter normal re-slicing (`Print.cpp:3382-3411, 7001-7048`). A failed load falls back to normal processing in Native. Ares exposes the same choice to the CLI adapter and never silently uses partially loaded state. Loaded layers carry no `curled_lines` and no arc-fitting data, so loaded emission intentionally produces the Native loaded output (for example the curled-slowdown and G2/G3 differences measured against a plain slice).

### Reader and fallback

The reader ports the local `from_json` helpers (`Print.cpp:6260-6615`): flat-pair `Points` (`:6260-6271`), four-integer `BoundingBox` (`:6273-6284`), `{contour, holes}` `ExPolygon` (`:6286-6300`), `Surface` (`:6302-6316`), `ArcSegment` (`:6318-6338`), `{points, arc_fitting}` `Polyline` (`:6345-6353`), `ExtrusionPath` (`:6355-6364`), recursive entity conversion for `path`/`multipath`/`loop`/`collection` (`:6366-6430`), region extraction (`:6432-6540`), layer extraction (`:6542-6587`), support-layer extraction (`:6585-6615`), and first-layer groups (`:6617-6634`). Unknown entity types, malformed JSON, missing required fields, wrong types, and non-finite numbers return typed errors. Non-empty `support_layers` are loaded as Native does (`Print.cpp:7050-7068`, `:6585-6615`): cached `layer_id`, `interface_id`, `print_z`, `height`, `support_type` (`0` normal, `1` tree; other values are typed unsupported citing `Layer.hpp:297-300`), `support_islands`, and recursive `support_fills` are restored, while `slice_z` is forced to Native's hardcoded constant `-1` (`PrintObject.cpp:1443-1446`; cached `slice_z` is ignored). Non-empty `unsupported_bridge_edges` stay typed deferred errors for hand-made caches; normal Native slicing leaves the field empty because `LayerRegion.cpp:883` is inside a comment (`Print.cpp:6209-6220`, `:6493-6500`). The `polyline` field must be a JSON object with `points` and `arc_fitting`; a Native-exported array causes the same wrong-type failure as `type_error.305` and therefore triggers fallback (`Print.cpp:6051`, `:6345-6353`).

Validation happens against the selected plate's resolved target object, not against a second slicer pipeline: every layer region's `config_hash` must occur in the target object's resolved `PrintRegion` hashes (`Print.cpp:7015-7032`), and every `first_layer_groups` `volume_ids` entry must be below the target object's volume count (`Print.cpp:7086-7099`). Loaded `first_layer_groups` are preserved in cache order with their cached `group_id`, volume indexes, and `slices`; empty groups are skipped at the single construction site in `slicedata/load/build.rs` (`Brim.cpp:544`), and multi-volume objects and multiple groups are passed to brim generation as cached instead of being regrouped from first-layer slices (`Print.cpp:7081-7102`, `Brim.cpp:529-559`). Missing `identify_id`, missing root files, missing object files, corrupt JSON, wrong hashes, bad volume indexes, and array-form polylines all leave the target untouched and select normal slicing, matching Native's `ret != 0` branch (`OrcaSlicer.cpp:7093-7113`). A successfully parsed object-form payload is reconstructed into the loaded print state below. Fallback is limited to payloads Native's reader also rejects; when Native accepts a payload but Ares cannot represent a field, the CLI returns a typed loud error naming the field and citing upstream instead of falling back or reinterpreting.

The CLI reads `cache/<plate>/obj_<identify_id>.json` bytes and passes them to the byte-only core seam as a plate-keyed `identify_id -> bytes` map. The core owns parsing and validation; the CLI owns directories, filenames, file reads, and fallback selection. Core receives no filesystem handle.

## Ares boundary and API

The existing byte boundary is the `project_slice` pipeline in `crates/ares-core/src/project_slice.rs` and its CLI plate adapters (`crates/ares-core/src/project_slice/cli_plates*`). `ares-core` has no filesystem or terminal ownership. The cache snapshot is built from the existing prepared-print pipeline, not from a second slicer, and carries every field required by the selected cache slice.

Add the cache as a byte-only core seam, using a Native-compatible object value rather than a path:

```rust
pub struct SliceDataObject { /* name, identify_id, layers, support, groups */ }

pub fn export_slicedata(
    object: &SliceDataObject,
    format: SliceDataFormat,
) -> Result<Vec<u8>, SliceDataError>;

pub fn load_slicedata(
    cache: impl AsRef<[u8]>,
    target: &mut Print,
) -> Result<(), SliceDataError>;
```

The exact Rust names may follow the existing crate naming, but the contract is fixed: export returns bytes, load consumes bytes and populates an already prepared project/print target, and neither function accepts a filesystem path. `SliceDataObject` must carry the Native envelope metadata and all state needed by the selected cache slice. `SliceDataFormat` selects compact or one-tab-indented JSON; it does not add a version key to the Native envelope.

The core owns parsing, validation, numeric conversion, region-hash matching, reconstruction of layer links, and the in-memory print state. The CLI adapter owns `--export-slicedata`/`--load-slicedata` argument admission, root and one-based plate directories, object filenames, file reads/writes, cleanup on failure, and mapping the selected plate's project bytes into the core call. The CLI must preserve the Native mutual exclusion checks at `OrcaSlicer.cpp:6306-6325` and `:6433-6440`: load and export cannot be combined, and load cannot be combined with repetitions.

The byte API must return a typed error for malformed JSON, missing required fields, non-finite numbers, an unknown entity type, a region-hash mismatch, an invalid volume index, or an unsupported non-empty deferred section. It must not fall back to normal slicing inside `ares-core`; fallback policy belongs to the CLI orchestration layer. The reader validates against the selected plate's resolved target through the same `apply_plate` seam that prepares the slice: the CLI preflights the payload on a freshly opened copy of the saved project, keeps the payload only when validation succeeds, and drops it to run the ordinary slice when validation returns a typed load error. A representability error (Native accepted, Ares cannot represent) is not a load error and is not dropped by the CLI preflight; it fails the slice loudly before any G-code is written.

## Comparison and acceptance

### Cache comparison

The normative export comparison is parsed JSON plus byte equality against live Native exports:

1. Compare the directory file set and `obj_<identify_id>.json` names exactly.
2. Parse every JSON file and compare recursive object key sets without considering object key order.
3. Preserve every array's order; do not sort layers, regions, entities, paths, points, volume IDs, or groups.
4. Compare the complete bytes of Native's export and Ares's export for the same fixture, profile, lane, and mode (compact `--debug 0` and tab `--debug 4`). Do not accept lexical differences, key-order differences, or numeric spelling differences.
5. Canonicalize path separators and compare the plate number and object ID separately from the host path.
6. Reject non-finite values rather than copying undefined or platform-dependent state.

Acceptance requires byte equality on the default MK4 and X1C fixtures, both lanes, for compact and tab modes, over all four entity kinds, `first_layer_groups`, and the Native `config_hash` derived from the resolved region options (`PrintObject.cpp:4395-4458`; hashing rules in `Config.hpp:60-110,330-450,700-900,1157-1215`). `config_hash` must be computed from the same normalized values and declaration order as Native, not from any invented or cached hash. The two-plate `--slice 0` missing-parent row (exit `203`, `return_code: -53` at plate 1) must match Native's directory/G-code inventory on both lanes.

The first Native receipt used a synthetic single-plate cube project. It produced exactly one cache file, `1/obj_14.json`, of 52,424 bytes (6,382 lines); no other cache file was produced. Parsed structure was: `name = cube10.stl`, `identify_id = 14`, 10 ordinary layers, zero support layers, and one first-layer group. Layer 0 had one region, one sliced polygon, one sliced bounding box, and zero overhang polygons. Its region had one slice and one raw slice; its perimeter entity was a collection containing one loop. The cache output is retained outside the repository and must not be committed.

### G-code proof after load

Use a fixed synthetic project and the same profile for all four runs:

1. Native normal slice → `N0`.
2. Native export, then Native load of the cache → `N1`.
3. Ares normal slice → `A0`.
4. Ares load of the Native cache, then process the loaded state → `A1`.

Also run Ares export followed by Ares self-load only in RR3 when the object-form load is specified; Native's own writer/reader mismatch means RR2's reader must reject Native's array-form export and the CLI must fall back to a plain slice. Compare `A1` with `N1` byte-exact after removing only the generator banner line (the approved normalization): preserve every other line, line order, motion value, and newline. No documented deltas or profile gates are allowed. Also report `N0` versus `N1` for information, but do not gate on it. If byte equality is infeasible, stop and report the first differing offset with evidence rather than shipping a delta.

`N0` versus `N1` proves Native's cache load does not change output. `N1` versus `A1` proves Ares can consume the Native cache and produce the same post-load G-code. `A0` is a separate baseline check; it must not be used to hide a cache-load discrepancy.

## Slices

### RR1: export

Implement the Native export payload from the existing prepared-print pipeline:

- root keys `name`, `identify_id`, `layers`, `support_layers`, and `first_layer_groups` in Native's sorted order;
- ordinary layer metadata, sliced polygons/bboxes, overhang polygons/bbox (the lift-overhang detection at `PrintObject.cpp:818-848`), and ordered regions;
- region `config_hash` from the Native region-option hash derivation (`PrintObject.cpp:4395-4458`), slice/raw-slice/fill-surface/fill-expolygon/fill-no-overlap payloads, perimeters, fills, and thin fills;
- all four recursive extrusion entity kinds (`path`, `multipath`, `loop`, `collection`) with `loop_role` (`ExtrusionEntity.hpp:26-58`), Native role integers, `no_extrusion`, and Native float spellings;
- first-layer groups from the first-layer volume grouping (`PrintObject.cpp:3170-3178`, `Brim.cpp:517-615`), converting volume IDs to the shared model's volume indexes as `Print.cpp:6840-6870` does;
- compact (`json.dump(0)`) and tab (`--debug 4`) output, byte-identical to Native;
- per-plate export during the all-plates `--slice 0` completion path, matching `OrcaSlicer.cpp:7245-7257`, including the two-plate missing-parent row.

RR1 serializes ordinary layers, support layers, and first-layer groups. A support layer reuses the ordinary layer payload (`convert_layer_to_json`, `Print.cpp:6645-6688`) and adds `interface_id`, `support_type` (`0` normal, `1` tree), `support_islands`, and `support_fills` (`Print.cpp:6760-6820`). `capture.rs` maps each object's `PreparedPostIslandPrintOrder::support_layers` entry from `InstalledSupportLayer`; `capture/convert.rs` maps recursive `SupportExtrusionEntity` values to Native extrusion entities (`path`, `loop`, `multipath`, and nested `collection` with `no_sort: true`), and `write.rs` writes the support-layer array and its collection shape. The root `support_fills` collection has `no_sort: false` and contains the mapped entities (`Print.cpp:6784-6791`). Support-layer ordinary fields map `slice_z`, `print_z`, `height`, `layer_id`, `slices` to `sliced_polygons`/`sliced_bboxes`, empty `overhang_polygons`/zero `overhang_bbox`, and empty `layer_regions`. Tree support layers carry Native's `add_tree_support_layer` values (`PrintObject.cpp:1436-1441`, `Support/TreeSupport.cpp:1328-1395`, `:3570-3610`): raft-prefix layers use `slice_z = print_z - height / 2`, later tree layers use `slice_z = print_z`; normal and organic support use `add_support_layer`'s hardcoded `slice_z = -1` (`PrintObject.cpp:1443-1446`, `Support/SupportCommon.cpp:1467-1545`). Loaded caches continue to force `slice_z = -1` for support layers (`Print.cpp:7050-7068`). Non-empty `unsupported_bridge_edges` remain a typed refusal: `SliceDataError::UnsupportedBridgeEdges` displays `slicedata unsupported_bridge_edges are not supported (Print.cpp:6209-6220)`; `write.rs` refuses a non-empty array and serializes `unsupported_bridge_edges: []` for Native-produced fields (upstream `LayerRegion.cpp:883` is inside a comment, so normal Native slicing never fills the field and Native-produced caches carry an empty array; reader validation cites `Print.cpp:6209-6220, 6493-6500`). Crafted malformed support-layer payloads remain representability refusals (D5/D6). Non-empty `first_layer_groups` remain in scope.

### RR2: reader and fallback

Port the Native `from_json` reader for the ordinary layer and region payloads, including `config_hash` matching, required-field validation, and the CLI fallback on any load error. The reader accepts Native's object-form `points`/`arc_fitting` polyline representation only; Native's exported array-form payload must fail load and produce the same plain-slice fallback G-code as Native. Cover missing roots/files, corrupt JSON, wrong config hash, missing `identify_id`, bad volume indexes, and invalid polyline form. Acceptance compares Native and Ares exit status, output inventory, `result.json`, and generator-normalized G-code (equal to a plain slice) for the full fallback table on both default MK4 and X1C fixtures in both lanes. Object-form success is covered by the load parity tests in the following RR.

### RR3: object-form load

Specify and implement a loadable cache payload (subject to Native's actual reader contract) and prove `A1` equals `N1` byte-exact after banner normalization on the default MK4 and X1C fixtures, both lanes. Loaded emission must reproduce Native's loaded output without curled lines or arc fitting. Report `N0` versus `N1` without gating on it.

Native `Print::load_cached_data` creates layers and layer regions from the payload (`Print.cpp:6995-7048`), loads support layers and first-layer groups (`:7050-7103`), then `print->process(nullptr, true)` skips slice, perimeter, infill, ironing, contouring, support, overhang-for-lift, and curl estimation for loaded objects (`:3365-3586`), and marks path simplification done (`:3917-3935`). Skirt/brim, tool ordering, wipe tower, conflict checking, and G-code emission still run.

Ares runs the ordinary prepared-print pipeline for all resolved objects, then calls `slicedata::load::overlay` after `path_simplification::apply` and before `shared::expand_island_order` (`project_slice.rs`). `overlay` resolves every slot that has a matching cache payload (`slicedata/load.rs::resolve`), builds a per-slot `LoadedSlotEntries` chain from the parsed `SliceDataObject` and already-resolved project config (`slicedata/load/build/slot.rs`), and replaces only the kept geometry slots (`shared::SharedLayout`) before shared expansion. Slots without a cache payload (including missing files, empty payloads, and zero-layer caches) keep their ordinary sliced geometry. Loaded conversion multiplies cached geometric `mm3_per_mm` by `prebaked_flow_ratio` (`group_fills/params/projection.rs`) for bottom-surface and internal-bridge roles so loaded extrusion values follow the normal-slice convention. The loaded state preserves Native's per-layer metadata, region surfaces, `perimeters`, `fills`, `thin_fills`, `sliced_polygons`, `first_layer_groups`, and cached support layers (`interface_id`, `support_type`, `support_islands`, `support_fills`, with Native's hardcoded constant `slice_z = -1`); loaded layers carry no `curled_lines` and no arc fitting.

Fallback is chosen only when the reader rejects the payload (parse/validation failure). When Native's reader accepts a field but Ares cannot represent it, the slice returns a typed loud error naming the JSON field and citing the upstream reader line; it never silently falls back or reinterprets. Representability failures include unknown `surface_type` values outside Ares `RegionSurfaceKind` (`Surface.hpp:16`, `Print.cpp:6295-6303`), `no_extrusion: true` (`Print.cpp:6353`), perimeter collection `no_sort: true` (`:6406`), nested perimeter collections (`:6400-6417`), unsupported extrusion roles or loop roles (`ExtrusionEntity.hpp:26-59`), and unsupported fill/thin entity forms. Ares-only tests assert these cases exit non-zero and write no G-code.

Multi-object and shared-object plates use per-slot cache selection (`slicedata/load.rs::resolve`). `overlay` replaces only slots with matching payloads; missing or empty entries leave the corresponding slot on the ordinary slice path, matching Native's per-object missing-file skip and zero-layer re-slice (`Print.cpp:3382-3411, 6930-7032, 7081-7102`). Export writes only kept shared slots (`shared::SharedLayout` identity from `Print.cpp:2200-2238`; shared duplicates skipped per `Print.cpp:6715-6725`). At load, a loaded representative slot is expanded to its shared duplicates by `shared::expand_island_order`, so shared duplicates reuse the loaded geometry even though Native emitted no cache file for them.

Parity test payloads are repaired object-form caches built inside the test from the live Native export of the same lane; no Native cache payloads or expected G-code are committed. Curled-slowdown totals and G2/G3 counts (545 lines on MK4; 46 vs 230 on X1C) are reported as observations, not assertions.

### Loaded predecessor placeholder inventory

The ordinary pipeline builds a prepared print order for every resolved slot, then `overlay` replaces each loaded kept slot's chain with `LoadedSlotEntries` built by `slicedata/load/build/slot.rs::build_slot`; `shared::expand_island_order` expands shared duplicates after overlay. The placeholder rows below describe the loaded chain inserted for a loaded slot (`Print.cpp:3557-3586`, which marks `posSlice`, `posPerimeters`, `posPrepareInfill`, `posInfill`, `posIroning`, `posContouring`, `posSupportMaterial`, and `posDetectOverhangsForLift` done for loaded objects); missing and zero-layer slots keep the normal-sliced chain.

| Field | Placeholder value | Consumers after load seam (file:line) | Classification |
| --- | --- | --- | --- |
| `ClassicPreludeRecord.external_to_internal_spacing` | `external_spacing` | Classic perimeter stages only: `perimeters/classic/onion/config.rs:73-78`, `perimeters/classic/top_split/first_outer.rs:121-122` | (a) classic stages skipped; Native marks `posPerimeters` done (`Print.cpp:3562-3563`); cached perimeters are emitted instead |
| `ClassicPreludeRecord.minimum_spacing` | `min(perimeter_spacing, external_spacing)` | Classic `perimeters/classic/onion/config.rs:72,78` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.external_minimum_spacing` | `external_spacing` | Classic `perimeters/classic/top_split/first_outer.rs:43-51` and onion config | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.smaller_external_minimum_spacing` | `external_spacing` | Classic `perimeters/classic/top_split/first_outer.rs:43-51` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.has_gap_fill` | `false` | Classic `perimeters/classic/top_split/config.rs:115`, `perimeters/classic/onion/config.rs:71`, `perimeters/classic/top_split/split.rs:124` | (a) classic stages skipped (`Print.cpp:3562-3563`); cached perimeters already contain gap fills |
| `ClassicPreludeRecord.detect_thin_wall` | `false` | Classic `perimeters/classic/top_split/first_outer.rs:29` | (a) classic stages skipped (`Print.cpp:3562-3563`); cached perimeters already contain thin walls |
| `ClassicPreludeRecord.smaller_external_flow` | `ext_perimeter_flow` | Classic `perimeters/classic/top_split/first_outer.rs:32`, `perimeters/classic/traversal.rs:90` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.printable_lower_slices` | `None` | Classic `perimeters/classic/traversal.rs:121,189-196`, `perimeters/classic/top_split.rs:81` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.lower_slices_polygons` | `Vec::new()` | Classic `perimeters/classic/extra_perimeters/apply.rs:55` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.lower_polygons_series` | `Vec::new()` | Classic `perimeters/classic/traversal.rs:185` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.external_lower_polygons_series` | `Vec::new()` | Classic `perimeters/classic/traversal.rs:184` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.smaller_external_lower_polygons_series` | `Vec::new()` | Classic `perimeters/classic/traversal.rs:183` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.surface_simplify_resolution` | `0.0` | Classic `perimeters/classic/gap_domain.rs:101` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicPreludeRecord.counterbore_fill` | `Vec::new()` | Classic `perimeters/classic/infill_boundary.rs:75` | (a) classic stages skipped (`Print.cpp:3562-3563`); cached perimeters/fills already contain counterbore results |
| `ClassicPreludeRecord.surfaces` | `Vec::new()` | Classic `perimeters/classic/traversal.rs:94-97`, `perimeters/classic/hierarchy.rs:59,69`, `perimeters/classic/materialize.rs:112-113` | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `ClassicTraversalRecord.surfaces` | `Vec::new()` | Classic `perimeters/classic/materialize.rs:112-113`, `perimeters/classic/perimeter_append.rs:126`, `perimeters/classic/chained_loops.rs:58` | (a) classic stages skipped (`Print.cpp:3562-3563`); loaded emit reads cached extrusions, not this record |
| `ClassicTraversalRecord.fuzzy_skin` | `Regions::empty()` | Classic `perimeters/classic/materialize.rs:74`, `perimeters/classic/materialize/path.rs:140`, `perimeters/classic/perimeter_append/reorient.rs:60-61` | (a) classic stages skipped (`Print.cpp:3562-3563`); fuzzy geometry is already in the cached perimeters |
| `PostClassicTopSplitPrintObject.records` | `vec![None; slots]` | Classic stage only: `perimeters.rs:47-50`; no post-seam consumer | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `PostClassicOnionPrintObject.records` | `vec![None; slots]` | Classic stage only: `perimeters.rs:47-50`; no post-seam consumer | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `PostClassicHierarchyPrintObject.records` | `vec![None; slots]` | Classic stage only: `perimeters.rs:47-50`; no post-seam consumer | (a) classic stages skipped (`Print.cpp:3562-3563`) |
| `PreparedPostClassicTraversal.adaptive_octrees` | `AdaptiveOctreeCache::new()` | `fill_entities/adaptive.rs:167,173` (normal infill generation only; loaded path uses `build_fill_layers`) | (a) `posPrepareInfill`/`posInfill` marked done (`Print.cpp:3564-3567`); cached fills are emitted |
| `PreparedPostClassicTraversal.placeholder_cache` | `PlaceholderCache::default()` | `gcode_emit/placeholders.rs:72,171` | (a) lazy runtime memoization; no cache payload field; populated from loaded layers on demand |
| `PostRegionPrintObject.volume_slices`, `PostCompensationPrintObject.volume_slices` | `Vec::new()` for the normal preprocessing stage; `PostCompensationPrintObject` receives cached groups in `loaded_first_layer_groups` instead of `volume_slices` | `PostCompensationPrintObject::from_loaded` at `slicedata/load/build.rs` and `gcode_emit/brim.rs` (`prepare_area`); normal `region_slices.rs:33,39` is skipped | (b) Native restores `first_layer_obj_groups` in cache order (`Print.cpp:7075-7102`) and Brim consumes each group directly without regrouping (`Brim.cpp:529-559`) |
| `PreparedPostExternalSurfaces.body_bounds` | `Vec::new()` | `prepare_infill/external_surfaces/stage.rs:28-40`, `fill_entities/generate.rs:81`, `prepare_infill/bridge_over_infill/sparse_anchoring/mod.rs:71` (all normal infill-generation only) | (a) `posPrepareInfill`/`posInfill` marked done (`Print.cpp:3564-3567`); loaded path emits cached fills and never calls `body_bounds` |
| `PreparedPostBridgeOverInfill.lightning_generators` | `vec![None]` | `fill_entities.rs:141-145` (normal infill generation only) | (a) `posInfill` marked done (`Print.cpp:3566-3567`); cached fills are emitted |
| `PreparedPostBridgeOverInfill.adaptive_infill_fields` | `vec![Default::default()]` | `fill_entities.rs:146` (normal infill generation only) | (a) `posInfill` marked done (`Print.cpp:3566-3567`); cached fills are emitted |
| `LayerFillEntities.thin_fills` / `thin_fill_ranges` | empty `Vec` / empty ranges | `extrusion_islands.rs:155-169` and `island_print_order.rs:216-233` (would consume entries if present); loaded path intentionally inserts none | (a) no post-load consumer: Native loads `thin_fills` (`Print.cpp:6449-6458`) but GCode emits only `fills` (`GCode.cpp:6438,7168`); both paths emit no thin fills |
| `PreparedPostIslandPrintOrder.support_layers` | reconstructed by `slicedata/load/build/slot.rs` from cached `support_layers` (`vec![Vec::new()]` when the cache has none) | `gcode_emit/orchestration.rs:54,59,82,113,125`, `gcode_emit/layers/schedule.rs:88,121-122,176`, `gcode_emit/layers.rs:81,296-298`, `gcode_emit/layers/support_entry.rs:104-116`, `gcode_emit/brim.rs:37-40` and Brim group masks, `support_material/ironing.rs:41-44`, `belt/brim/bands.rs:133`, `path_simplification.rs:72-107`, `gcode_emit/motion/support.rs:56`, `island_print_order.rs:40`; `gcode_emit/tool_ordering.rs` support ordering | (a) with an empty cache, Native also has no support layers (`Print.cpp:7050-7068`, support stage marked done `:3572-3573`); non-empty cache `support_layers` are loaded and emitted from cached `layer_id`, `interface_id`, `print_z`, `height`, `support_type`, `support_islands`, and recursive `support_fills` (`Print.cpp:7055-7056`, `7050-7068`, `6585-6615`, `PrintObject.cpp:1443-1446`; `slice_z` is the hardcoded `-1` constant); (b) a non-empty loaded layer set with empty support layers under `raft_layers > 0` is refused in `validate.rs` because Native loads no support layers from an ordinary cache and crashes in seam indexing (`Print.cpp:3557-3586`, `7050-7068`, `SeamPlacer.cpp:2328-2329`; observed 5/5 SIGSEGV probes) |
| `PreparedPostIslandPrintOrder.curled_lines` | `vec![Vec::new()]` | `gcode_emit/layers/entry_builder.rs:132-136`, `gcode_emit/motion/overhang.rs` | (a) Native loaded layers have no serialized `curled_lines` (`Print.cpp:6645-6688`, `6542-6587`) and never run `estimate_curled_extrusions` for loaded objects (`Print.cpp:3557-3586`, `PrintObject.cpp:1031-1054`) |
| `PreparedPostIslandPrintOrder.nearest_seam_plans` | `Vec::new()` from `island_print_order.rs:131,174` | `gcode_emit/layers.rs:84,123`, `gcode_emit/layers/entry_builder.rs:128-131` | (b) rebuilt from cached perimeters in `seam_placement.rs:48-143` -> `seam_placement/alignment/preparation.rs:41-129` before emission; Native initializes its seam placer after load from cached perimeters too (`GCode.cpp:4498,8547`) |
| `PreparedPostIslandPrintOrder.top_surfaces` | passed empty only if cache `fill_surfaces` is empty; otherwise computed by `top_surfaces::extract_one` at `build/slot.rs` from cached `fill_surfaces` | `gcode_emit/layers.rs:82`, `gcode_emit/layers/entry_builder.rs:123-126`, `gcode_emit/motion/path/avoid_crossing/boundary.rs:190-197` | (b) rebuilt from cached `fill_surfaces`; Native loaded layers restore `fill_surfaces` (`Print.cpp:6432-6450`) |
| `PostRegionPrintObject.gradient_volume_id` (previously defaulted `None`) | rebuilt, not a placeholder | `build/slot.rs` takes `object_region_graph(...).all_regions` gradient tags; length mismatch is refused loudly | (b) rebuilt from the resolved region graph, matching `Layer.cpp:238-242` region merge identity (`Print.cpp:7015-7032` reconstruction) |

Crafted-payload handling is part of the same seam. The reader's own Native-equivalent failures still trigger fallback; any Native-accepted shape Ares cannot faithfully hold is a typed loud `UnsupportedProjectFeature` naming the field and citing upstream. Current checks in `slicedata/load/validate.rs` accept zero layers by returning an empty converted object; `slicedata/load.rs::resolve` skips that entry so the slot follows Native's zero-layer re-slice (`Print.cpp:3382-3411, 7001-7048`), while validation still checks the remaining fields. Covered non-zero checks: a layer-region count/order that does not match the resolved regions (`Print.cpp:7015-7032`), a layer `layer_id` outside `raft_layers..raft_layers + layers.len()` as an avoid-UB guard, where `raft_layers` is `base_raft_layers + interface_raft_layers` from the same typed `parameters::raft_layer_split` used by `SlicingParameters` (no numeric fallback; `Print.cpp:7006`; Native stores the cached id and indexes seam-placer per-layer state by `id - raft_layers` without bounds checks at `SeamPlacer.cpp:2328-2329`; probe `layer-id-38`, where 38 layers carry last id 38, crashed Native with SIGSEGV 3/3 in official probes, while in-range `layer-id-17` and swapped `layers[0] id=1, layers[1] id=0` match Native), non-positive layer `height` (`Print.cpp:7006`), empty or <3-point `ExPolygon` contours/holes (`Print.cpp:6286-6300`), empty perimeter/fill collections or path polylines (`Print.cpp:6355-6364`, `6400-6417`, `6517-6531`), and the raft-config refusal above, which applies only when loaded layers are non-empty (`Print.cpp:3557-3586`, `7050-7068`, `SeamPlacer.cpp:2328-2329`). Loaded raft caches with cached support layers are ported as a Native-defined case (not UB/uninitialised data): Native reloads support layers through `add_support_layer` (`Print.cpp:7050-7068`), which always constructs them with the hardcoded constant `slice_z = -1` (`PrintObject.cpp:1443-1446`) instead of the cached `slice_z` value; extraction calls `extract_layer` and reads support islands/fills but never restores `slice_z` (`Print.cpp:6537-6615`). Ares restores `layer_id`, `interface_id`, `print_z`, `height`, `support_type`, `support_islands`, and `support_fills`, forces `slice_z = -1`, and rejects unknown `support_type` values loudly (`Layer.hpp:297-300`). The observed self-exported raft cache carries `support_layers[0].slice_z = -1.0`, layer ids `0..1`, and ordinary layer ids `2..39`; repeated Native reloads are deterministic (normalized `2bde9c9c1fbbf6b2`) because the constant is defined behaviour, and `slicedata_load_raft_config_and_support_layers_match_native` proves loaded reload G-code and `result.json` match Native in both lanes. Self-exported normal support caches (`support_type = 0`, no raft) and classic tree support caches (`support_type = 1`, no raft, `support_style = tree_slim`) are covered live by `slicedata_load_normal_support_cache_matches_native` and `slicedata_load_tree_support_cache_matches_native`; both match Native reloaded G-code and `result.json` in both lanes. An ordinary cache with no support layers loaded under `raft_layers > 0` crashes Native with SIGSEGV (`probes/raft-base` 3/3 official, `raft-base-seeded` 1/1 seeded) because loaded layer ids `0..` index `SeamPlacer` by `id - raft_layers` (`SeamPlacer.cpp:2328-2329`). In-range non-sequential and duplicate layer ids are accepted and used as Native's layer id: loaded layers preserve the cached id (`Print.cpp:7003-7006`, `PrintObject.cpp:1325-1329`), and seam placement selects the per-layer candidate plan by `layer_id` (`SeamPlacer.cpp:2328-2329`) while first-layer temperature selection checks `id == 0` (`GCode.cpp:529-532`). Positive layer counts and heights different from the current config are accepted and used from the cache as Native does (`Print.cpp:7003-7015`); the parity test loads a cache with a shortened layer array and changed layer height and compares loaded output with Native. No payload-derived `.expect`, `.unwrap`, indexing, or `assert!` remains on the loaded build/emit path; bounds are returned as typed errors or skipped by construction.

### Deferred slices

- `tree_support_layers` (the v2.5.0 exporter does not write `tree_support_layers`) and non-empty hand-made `unsupported_bridge_edges` (normal Native slicing never fills the field because `LayerRegion.cpp:883` is commented out; typed refusal message `slicedata unsupported_bridge_edges are not supported (Print.cpp:6209-6220)`);
- changing cache schema/version or adding Ares-only envelope keys.

The CLI integration should depend on the plate/output dispatch work after it lands. Do not duplicate plate selection, output naming, or saved-output routing in this slice; migrate the cache flags onto that dispatch seam.

## State that must not be ported

The cache contains data needed to resume processing, not every field on the Native classes. Do not serialize or reconstruct these transient fields:

- `Layer::upper_layer` and `lower_layer` links, the owning `PrintObject*`, and other owner pointers (`Layer.hpp:137-160`); rebuild links in layer order as Native does (`Print.cpp:7005-7015`).
- `Layer::slicing_errors`, `curled_lines`, `sharp_tails`, `cantilevers`, and `sharp_tails_height`, which are diagnostics or runtime avoidance data (`Layer.hpp:146-160`); `slicing_errors` is explicitly commented out in `convert_layer_to_json` (`Print.cpp:6650-6653`).
- `LayerRegion::m_layer` and `m_region` pointers (`Layer.hpp:47-132`); retain only the config hash and serialized region payload.
- `SupportLayer::base_areas` and other tree-support-only runtime state (`Layer.hpp:302-335`); do not infer it from ordinary support fields.
- `ExtrusionPath::overhang_degree`, `curve_degree`, `smooth_speed`, and `z_contoured` (`ExtrusionEntity.hpp:174-190`); `to_json(ExtrusionPath&)` writes only the polyline, volumetric rate, width, height, role, and no-extrusion flag (`Print.cpp:6070-6077`).
- Any uninitialized or platform-dependent padding, pointer value, diagnostic cache, or derived geometry not named by the JSON helpers.

Native's support-layer constructor accepts a `slice_z`, but `PrintObject::add_support_layer` hardcodes the constant `-1` (`PrintObject.cpp:1443-1446`) and the load constructor call does not supply the cached value (`Print.cpp:7055-7056`); the subsequent extraction does not restore it either (`:6537-6615`). This is defined, deterministic Native behaviour, not UB or uninitialised data: `slice_z = -1` is a hardcoded constant. The loaded builder fills `InstalledSupportLayer.slice_z = -1.0`, restores `support_islands`, `support_fills`, `interface_id`, and `support_type`, and rejects unknown `support_type` values citing `Layer.hpp:297-300`. Loaded self-exported normal (`support_type = 0`) and classic tree (`support_type = 1`) support caches without raft are verified byte-equal against live Native reload in both lanes. Export serializes prepared support layers (`capture.rs`, `write.rs`) with the same `support_fills` shape and Native's tree/normal `slice_z` values; `SliceDataError::UnsupportedBridgeEdges` remains the only export refusal (`write.rs`, `Print.cpp:6209-6220`), because normal Native slicing never populates the field. The raft-config refusal in `validate.rs` cites `Print.cpp:3557-3586`, `7050-7068`, and `SeamPlacer.cpp:2328-2329`.

### Layer index versus layer id consumers

| Upstream consumer | Native rule | Ares consumer | Status |
| --- | --- | --- | --- |
| Loaded layer construction/order | Cached `layer_id` stored on each `Layer` (`Print.cpp:7003-7006`, `PrintObject.cpp:1325-1329`) | `slicedata/load/build/slot.rs` stores `PlannedLayer.id = layer.layer_id`; emission order remains cache array order | Matches; `slicedata_load_non_sequential_layer_ids_match_native` |
| Seam candidate plan | `seam_data.layers[layer->id() - raft_layers]` (`SeamPlacer.cpp:2328-2329`, `:2343`) | `seam_placement.rs:260` uses direct `layer_id - raft_layers` with no fallback vector; normal `layers.rs:221` gives `id = index + raft_layers`; loaded `layer_id` values are validated against `raft_layers..raft_layers + layers.len()` | Matches; non-sequential, swapped-id, and loaded raft-support tests |
| First-layer temperature/preheat | `layer->id() == 0` (`GCode.cpp:529-532`) | `tool_transition/temperature.rs:65` gates on `state.on_first_layer` (`drive.inc:238`, id==0 and bottom_z) | Matches; swap test |
| First-layer speed/accel/jerk/travel feedrate | `path_on_first_layer()` / `on_first_layer()` (`GCode.cpp:9326-9328`, `GCode.hpp:991`, `:9427`, `:9598`) | `motion/features.rs:9`, `motion/state.rs:352-369`, `motion/travel/lift.rs:181`, `motion/scan.rs:32,76` use `path_on_first_layer`/`on_first_layer` | Matches; swap test (fixes former index-0 M204/speed/motion differences) |
| First-layer Hilbert retraction gate | `m_writer` first-layer flag from `first_layer` (`GCode.cpp:6648-6649`, `:7667-7672`) | `motion/path/start_travel/retract.rs:39,54` uses `state.on_first_layer` | Matches; swap test |
| First-layer skirt/brim | `layer.id() == 0 && abs(bottom_z) < EPSILON` (`GCode.cpp:5918-5920`, `:6019-6061`, `:6648`; `Brim.cpp:544`) | `layers/brim_emit.rs:26`, `layers/skirt_emit.rs:127,140`, `skirt.rs` use `on_first_layer`/`first_layer` | Matches; swap test |
| Spiral-vase body check | `layer.id()` (`GCode.cpp:6648` context, `:6652-6658`) | `layers/object_entry.rs:64` passes `physical_layer.id` | Matches |
| Cooling buffer layer id | `LayerResult { layer.id(), ... }` (`GCode.cpp:6633,6636`); initial override checks `layer_id == 0` (`CoolingBuffer.cpp:795`) | `layers/cooling_result.rs:31-37` passes active physical layer id (or support/raft id) | Matches; swap test |
| Layer-change comments / M73 / placeholders | `{layer_num}` uses `m_layer_index` (physical chunk counter, `GCode.cpp:6224,6695,8463`), not `layer.id()` | `layers/boundary.rs:84-89,142` passes chunk index; `layers/drive.inc:224` sets `state.layer_chunk_index`; M73 uses emitted progress (`GCode.cpp:8463`) | Matches; swap test (M73 and comments equal) |
| Timelapse layer number | `time_lapse_gcode` config uses `m_layer_index` (`GCode.cpp:6695`, `:6712`) | `gcode_emit/timelapse.rs:153` uses `layer.index`, supplied from the physical chunk index at `layers/boundary.rs:142` | Matches |

## Out of scope

This document does not add committed Native cache files, cereal serialization, filesystem access to `ares-core`, normal-slice fallback inside the core, or a new project/archive format.
