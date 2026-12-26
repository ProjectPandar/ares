# Organic tree bottom-contact projection seeds and interface gating

## OrcaSlicer boundary

- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:1761-1814`,
  `generate_support_toolpaths`:
  - Computes `organic_tree = support_params.support_style == SupportMaterialStyle::smsTreeOrganic`,
    `top_interfaces = support_params.num_top_interface_layers > 0`, and
    `bottom_interfaces = support_params.num_bottom_interface_layers > 0`.
  - Wraps the entire same-layer `bottom_contact_layer` merge and overlap block
    in `if (!organic_tree)` (`:1787-1814`), because organic tree bottom
    contacts are projection seeds used by `generate_interface_layers` rather
    than same-layer toolpaths and must not merge into `base_layer`,
    `top_contact_layer`, or `interface_layer`.
  - For non-organic supports (`!organic_tree`), merges `bottom_contact_layer`
    into `base_layer` only when `!bottom_interfaces && can_merge_support_regions`,
    resolves `bottom_contact_layer` / `top_contact_layer` overlap according to
    `(top_interfaces, bottom_interfaces)` (`:1796-1804`), and resolves
    `bottom_contact_layer` / `interface_layer` overlap (`:1805-1813`).
- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:1892-1898`,
  `generate_support_toolpaths`:
  - Extrudes `bottom_contact_layer` only when `!organic_tree`, using
    `bottom_interfaces ? BottomContact : InterfaceAsBase`.
  - Extrudes `interface_layer` using `Interface` when
    `interface_layer.layer->layer_type == BottomInterface ? bottom_interfaces : top_interfaces`,
    otherwise `InterfaceAsBase`.

## Rust boundary

- `crates/ares-core/src/project_slice/support_material/toolpath_cache/contacts.rs`,
  `LayerCache::prepare_grid_contacts`: previously checked
  `input.object.support_interface_top_layers.0 == 0` /
  `input.object.support_interface_bottom_layers.0 == 0` instead of
  `input.counts.top > 0` / `input.counts.bottom > 0`, left the
  `(top_zero || bottom_zero)` merge into `self.base` unguarded by `!organic`,
  and explicitly merged `self.bottom` into `self.top` in an
  `else if organic && !raft_contact` branch. That caused organic tree bottom
  contact seeds to be extruded as same-layer support or support interface
  whenever a top contact or zero bottom-interface setting coincided on the
  same layer.
- `crates/ares-core/src/project_slice/support_material/toolpath_cache/interfaces.rs`,
  `LayerCache::fill_grid_interfaces`: previously gated `bottom_interfaces` on
  `top_interfaces && input.counts.bottom > 0` and chose `interface_type` using
  only `top_interfaces` instead of checking `BottomInterface` vs `TopInterface`.

## Included and deferred

Included:
- Guarding all same-layer `self.bottom` merge/overlap branches in
  `prepare_grid_contacts` behind `!organic`, matching `SupportCommon.cpp:1787-1814`.
- Using `input.counts.top > 0` and `input.counts.bottom > 0` for
  `top_interfaces` / `bottom_interfaces`, including the non-organic
  `bottom_contact_layer` / `top_contact_layer` overlap branches at `:1796-1804`.
- Selecting `Interface` vs `InterfaceAsBase` for `self.interface` in
  `fill_grid_interfaces` based on `BottomInterface` vs `TopInterface` per
  `SupportCommon.cpp:1892-1898`.

Deferred:
- Nothing of `SupportCommon.cpp:1761-1814, 1892-1898`.

Verification:
`runner/tree_support/organic_bottom_contact_seed.rs` slices a synthetic
two-tier overhang STL with organic tree support where a branch landing shelf
and a lower overhang share the same support contact layer, comparing complete
output against native OrcaSlicer both with top and bottom interfaces enabled
and with `support_interface_top_layers = 0` and bottom interfaces enabled.
