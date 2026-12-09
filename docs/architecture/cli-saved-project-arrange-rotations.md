# Allow rotation during selected saved-project arrangement

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) parses `--allow-rotations` as a Boolean with default false (`PrintConfig.cpp:13202`, `OrcaSlicer.cpp:1597–1599`). The ordinary arrange branch assigns it to `ArrangeParams::allow_rotations` before packing the selected plate (`OrcaSlicer.cpp:5964,6011–6033`).

For top-level `--arrange 1 --slice N --outputdir DIR` with `N > 0` on a saved Orca/BBL 3MF using retained presets, carry the existing `DirectArrangeArgs::allow_rotations` value from `direct_project.rs` through the saved-project slicing context to the selected-plate arrange call in `project_slice/state.rs`. Apply it to the existing CLI `ArrangeSettings::enable_rotation` in `plater/arrange_job/cli.rs`. Preserve the parser’s bare flag, explicit Boolean forms and last-occurrence precedence.

The slice’s scope is the retained selected-plate path. The narrow-bed fit error mapping has its own follow-up witness.

## Verification

Run Native first in the official and seeded lanes. Build synthetic rectangular prisms from the saved Ender-3 fixture. A 68 × 8 mm prism on a 52 × 92 mm CoreXY bed needs rotation to fit. On the stock i3 bed, a 26 × 8 mm prism witnesses the changed placement when rotations are enabled. Exercise bare true, false followed by true, true followed by explicit off, omission and fixed placement. Compare process status, output inventory, the full result report with timings zeroed, and ordered G-code with only the generator line removed.
