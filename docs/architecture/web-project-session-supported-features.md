# Web project session supported feature admission

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

The command-line route already slices belt-printer projects with multi-volume
objects and objects carrying `layer_config_ranges` through the shared
`Print::apply` → validate → slice pipeline (`OrcaSlicer.cpp:1624-1640,
4277-4282`; `Print.cpp`). The web project session route added two Ares-only
refusal doors that the command line does not have:

- `project_slice/belt/admission.rs` rejected multi-volume belt objects with
  `unsupported project feature: belt_printer: volumes`, even when the
  command-line route accepts the same `BeltTransform` / `PrintObjectSlice`
  inputs.
- `project_slice/capabilities.rs`, `raw_intersections.rs::validate_layer_ranges`
  and `profile.rs::update_layer_height_profile` rejected
  `layer_config_ranges` whenever a layer-height profile was regenerated and a
  range omitted `layer_height` (or a profile was cleared because the refreshed
  first-layer height changed). The profile generator already skips ranges
  without a layer height (`profile::layer_height_profile_from_ranges`) and the
  direct route slices the same projects with those ranges as region-only
  overrides.

## Ares destination

- Remove the belt `admits_volumes` refusal and its now-unused admission
  helpers; keep the belt support/admission rules that mirror the shared
  printer validation, and keep `admits_distinct_parts` for belt multi-slots.
- Remove the layer-config-range refusal from `capabilities::validate`,
  `raw_intersections::validate_layer_ranges` and
  `profile::update_layer_height_profile`; generate the profile from ranges,
  skipping ranges without `layer_height` as the generator already does.
- `project_slice.rs` and `planning.rs` drop the deleted `capabilities` module
  hook.

## Included and deferred

Included: the belt volume projects from TODO 614 (`belt-placement/ir3-v2-*`)
and the layer-config-range projects (`object-layer-ranges/*`) on the session
route. Deferred: no new belt or range slicing capability; the actual slicing
math stays on the shared upstream-ported path.
