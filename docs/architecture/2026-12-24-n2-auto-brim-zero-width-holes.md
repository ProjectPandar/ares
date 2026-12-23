# N2: auto brim keeps zero-width polygon holes free of brim

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Brim.cpp:561-616`:

- For every `ExPolygon` in a volume group's brim slices, the loop computes
  `brim_width_mod` (`:563-576`) and enters the per-polygon brim masks.
- The outer brim ring (`:581-595`) is appended with `brim_width_mod`; when
  that width is zero, `offset_ex(innerExpoly, 0)` equals `innerExpoly`, so the
  ring difference is empty.
- Independently of the outer width, when `!has_inner_brim` (`:609-612`) the
  polygon's reversed holes minus `offset_ex(holes, -no_brim_offset)` are
  appended to `no_brim_area_object`. The holes are also appended to
  `holes_object` at `:615`, and `:618-628` adds the object island mask.
- `auto_brim` is an outer brim (`:501-508,582-594`), so it takes this path
  even when the automatic width rounds down to zero; holes must never receive
  brim.

Included: the per-polygon zero-width case in the automatic brim group loop.
Deferred: other brim types and plate-level masks, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/brim/auto.rs:212-229`
  `auto_group_area` computes `outer_width` with `polygon_width`, then skips
  the whole polygon when `outer_width <= 0.0`. That drops both the empty
  outer ring and the hole/object-island `forbidden` masks.
- `crates/ares-core/src/brims/outer.rs:9-28` `area` already performs the
  upstream per-polygon operations: offset the contour by `gap` and
  `outer_width`, subtract the boundaries (empty for zero width), and add
  `inner::no_inner_hole_strip` plus the object island offset to `forbidden`.
- Remove the zero-width `continue` so every polygon contributes its
  forbidden masks; no other branch changes.

## Verification

New Native-backed parity cases in
`crates/ares-cli/tests/orca_parity/sweep_parity/n2_auto_brim.rs` slice the
bundled `3DBenchy.drc` with stock K1 and Neptune 3 Max 1.0 profiles in both
lanes and compare complete G-code and reports against Native. Before this
change the automatic brim enters the model's holes and differs from Native.
