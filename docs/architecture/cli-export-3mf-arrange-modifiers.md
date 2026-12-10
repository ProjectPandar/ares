# Arrange modifiers on unsliced STL 3MF export

## Upstream boundary

This slice ports two options on OrcaSlicer's direct, single-STL, unsliced `--export-3mf` route. `OrcaSlicer.cpp:1597-1603,1624-1626,1670-1676` reads `allow_rotations`, explicit Y alignment, `avoid_extrusion_cali_region`, and `allow_multicolor_oneplate`. The ordinary arrangement path adds the calibration-region exclusion before building arrangement parameters at `OrcaSlicer.cpp:5483-5491`, then assigns the two new values at `:5489-5491`. The selected-plate arrangement path has the corresponding assignments at `:5963-5966`. The option declarations and defaults are `PrintConfig.cpp:13197-13216`, with `allow_multicolor_oneplate` defaulting to true and `avoid_extrusion_cali_region` defaulting to false.

The direct unsliced export reaches the same model placement and project writer as the existing rotation and Y-alignment support. The Rust destination is `ares-cli/src/args.rs` and `direct_stl/arrange.rs` for CLI admission, `ares-cli/src/export_3mf/stl.rs` for forwarding, `ares-core/src/project/export/stl.rs` and `project_slice/profile_entry.rs` for the load-and-place seam, and the existing `plater/arrange_job` parameter construction. Reuse the existing arrangement implementation and its `ArrangeParams` fields. Do not add a second packer or modify saved-project arrangement routes.

## Included behavior

- Accept `--avoid-extrusion-cali-region[=BOOL]` on one STL with unsliced `--export-3mf` and `--arrange 1`.
- Accept `--allow-multicolor-oneplate[=BOOL]` on the same route, preserving Native's true default and explicit false behavior.
- Forward both values into the existing CLI arrangement settings before packing. The calibration flag must reach the existing Bambu first-layer scan-region exclusion when the loaded machine exposes that region. The multicolor flag must reach the existing multi-material plate policy.
- Preserve `--arrange 0`, omitted arrangement, `--allow-rotations`, and `--align-to-y-axis` behavior. Arrangement modifiers remain inert when arrangement is disabled.
- Preserve every unsliced 3MF member, report, stdout, stderr, placement transform, and existing saved-project and sliced routes.

## Deferred behavior

`--skip-objects` and `--clone-objects` remain a separate follow-up because their Native model admission and object cardinality changes occur before this arrangement settings seam. No saved-project route, multi-STL export shape, slice action, or new calibration geometry is included.

## Verification

Add failing-first public parity cases under the existing unsliced STL export module. Run Native before Ares in both official and seeded lanes. Use an Ender-3 no-op control for each option, a Bambu machine with `scan_first_layer=1` and a geometry witness for calibration-region avoidance, and two loaded filament settings with `--allow-multicolor-oneplate=0` for the multi-material policy witness. Compare ordered archive members and every uncompressed member byte, reports with only established elapsed fields normalized, stdout, stderr, and exit status. The first implementation must use the exact Native argv and fixture bytes in both lanes.
