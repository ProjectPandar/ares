# Arrange one plate from a CLI assembly list

Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). This extends [CLI model assembly](cli-assemble.md) for `need_arrange: true` on a one-plate STL list using a single logical filament. The manifest remains the placement selector. Positional transforms remain incompatible with `--load-assemble-list`; fixed placement and positional assembly retain their existing paths.

## Source boundary

- `libslic3r/Format/AssembleList.cpp:70–73` reads the plate's `need_arrange`. `OrcaSlicer.cpp:5375–5405,5563–5576` branches per plate between arrangement and fixed grid translation. Ares validates the supported list shape in `project/domain/assembly/list.rs` and carries the placement choice with the assembly into the resolved-project slicing path.
- `OrcaSlicer.cpp:5404–5423,5484–5517` starts with fresh `ArrangeParams`, takes the resolved print sequence (`:4525–4537`), and prepares the plate's objects and exclusions. Initialize automatic spacing to zero, use the 5 mm sequential bed margin when printing by object, and take rod/lid clearance, clearance radius, nozzle height, printable height and `best_object_pos` from the resolved settings (`:4354–4360`). Use zero GUI object-skirt offset. Rotation defaults off (`:1597–1599`); final axis alignment uses the i3 printer default unless explicitly overridden (`:1600–1603,5503–5507`). Forward the CLI `--allow-rotations` and `--align-to-y-axis` Boolean overrides for the arranged list without making either flag select arrangement.
- Use the existing `plater/arrange_job` parameter preparation, inflation, axis alignment, shrunk bed and packing (`libslic3r/Arrange.cpp`, `update_arrange_params`, `update_selected_items_inflation`, `update_unselected_items_inflation`, `update_selected_items_axis_align`, `arrange`). Use the ordinary bed/extruder exclusions and place the list's objects on its existing plate. No alternative geometry or packing algorithm. Apply the returned placements before the ordinary slice of the selected plate. Native treats a result assigned outside the requested plate as arrangement failure (`OrcaSlicer.cpp:5535–5562`); do not silently spill onto another plate.

## Deferred

The multi-material false cost (`Arrange.cpp:823–831`), calibration-region insertion (`OrcaSlicer.cpp:5485–5486`), and wrapping inputs and wipe-tower estimates (`:5426–5481,5484,5516–5517`) are deferred. Multi-plate list arrangement, multiple logical filaments in the arranged list, and list `plate_params`, `print_params`, `height_ranges` and `assembled_params` remain deferred. Keep the existing fixed-placement support for multiple plates. Do not change the positional assembly or saved-project CLI arrangement behavior.

## Verification

Stage an Ender-3 list with two off-center STL objects and one filament. Vary only the `need_arrange` bit. Run Native first in both reference lanes and verify that the fixed case preserves placement and the arranged case moves it. Compare all ordered plate 1 G-code bytes with only the generator banner normalized. The fixed case must pass before the change. The arranged case must fail on Ares' existing fixed-placement admission before the production change, then produce the same output as Native.
