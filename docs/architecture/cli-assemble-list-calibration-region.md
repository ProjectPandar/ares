# `--load-assemble-list` calibration-region policy

## Upstream boundary

OrcaSlicer reads `avoid_extrusion_cali_region` from the CLI configuration at `src/OrcaSlicer.cpp:1624-1626`. In the `assemble_plate_info_list` loop, the Native list route adds the nonpreferred calibration-area virtual object after ordinary exclusion areas at `:5375-5386`. It assigns the same option to `ArrangeParams` at `:5483-5491`.

The Ares destination is `ares slice --load-assemble-list LIST --slice/--plate 1`, implemented through `crates/ares-cli/src/assembly.rs`, `AssemblyArrangeOptions`, and `ares-core/src/plater/arrange_job/cli/assembly_list.rs`. The existing `ListPacking::pack` already adds ordinary exclusion virtual objects and calls `pack_cli_plate`. Add the Native calibration virtual object to that fixed/unselected set whenever the CLI option is enabled. Reuse `PlateList::nonprefered_areas(1)`, which ports the `preprocess_nonprefered_areas` rectangle with zero inflation.

## Included behavior

- Admit `--avoid-extrusion-cali-region[=BOOL]` on the load-assemble-list slice route.
- Forward the parsed value into `AssemblyArrangeOptions` without changing positional assembly defaults.
- For a `need_arrange: true` list plate, make `=1` avoid the Native calibration strip and make `=0` the control without that virtual object, regardless of printer model or `scan_first_layer`.
- Preserve Native output inventory, result reports, stdout, stderr, exit status, and relevant G-code after established normalization.
- Cover Bambu scanning enabled, Bambu scanning disabled, and a non-Bambu GUI-valid printer preset.

## Deferred behavior

This slice does not change saved-project or positional assembly routes, direct STL export, multi-plate calibration policies, or `skip-objects` and `clone-objects`.

## Verification

Add a final public parity test with a synthetic 10 x 230 x 10 mm rectangular STL, one `need_arrange: true` list plate, Bambu X1 Carbon presets, and a GUI-valid non-Bambu preset. Run Native control `avoid=0` and witness `avoid=1` for Bambu scanning enabled, Bambu scanning disabled, and the non-Bambu printer before Ares in official and seeded lanes. Assert the Native witness changes the arrangement and relevant G-code where the printer emits it, then compare each Ares case against its Native counterpart by exit status, inventory, normalized report, stdout, stderr, and normalized G-code. The Bambu witness has the Native calibration command and object start shifted by 3 mm in Y.
