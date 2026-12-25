# Spiral vase last base layer surface classification

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `PrintObject::detect_surfaces_type` (`PrintObject.cpp:1967-1977,2222-2228`) classifies surfaces
  only for the base layers strictly below the last base layer (`layer_id + 1 < base_layer_count`)
  when `spiral_mode` is enabled.
- Both the last base layer (`layer_id + 1 == base_layer_count`, when `base_layer_count > 1`) and
  every layer above it (`layer_id >= base_layer_count`) skip surface splitting and keep their
  slices whole, retagged as `Top` and `Internal` respectively. Splitting before retagging changes
  infill polygon boundaries and produces last-digit `E` drift on high-precision spiral vase output.

## Port

| Upstream | Ares |
| --- | --- |
| `PrintObject::detect_surfaces_type` spiral bypass | `project_slice::prepare_infill::surface_type_detection::stage::spiral_surface_kind` |

## Scope

- Included: skipping `classify_with_fill` and retagging whole `source` slices for the last base
  layer (`Top`) and upper spiral layers (`Internal`).
- Deferred: non-spiral surface classification is unchanged.
