# Arrange plates from a CLI assembly list

Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). This extends [CLI model assembly](cli-assemble.md) for `need_arrange: true` on STL list plates. The manifest remains the placement selector; positional transforms remain incompatible with `--load-assemble-list`.

## Source boundary

- `libslic3r/Format/AssembleList.cpp:70–73` reads the plate's `need_arrange`. `OrcaSlicer.cpp:5375–5405,5563–5576` branches per plate between arrangement and fixed grid translation. Ares validates the supported list shape in `project/domain/assembly/list.rs` and carries the placement choice with the assembly into the resolved-project slicing path.
- `OrcaSlicer.cpp:5404–5423,5484–5517` starts with fresh `ArrangeParams`, takes the resolved print sequence (`:4525–4537`), and prepares the plate's objects and exclusions. Initialize automatic spacing to zero, use the 5 mm sequential bed margin when printing by object, and take rod/lid clearance, clearance radius, nozzle height, printable height and `best_object_pos` from the resolved settings (`:4354–4360`). Use zero GUI object-skirt offset. Rotation defaults off (`:1597–1599`); final axis alignment uses the i3 printer default unless explicitly overridden (`:1600–1603,5503–5507`). Forward the CLI `--allow-rotations` and `--align-to-y-axis` Boolean overrides for the arranged list without making either flag select arrangement.
- Use the existing `plater/arrange_job` parameter preparation, inflation, axis alignment, shrunk bed and packing (`libslic3r/Arrange.cpp`, `update_arrange_params`, `update_selected_items_inflation`, `update_unselected_items_inflation`, `update_selected_items_axis_align`, `arrange`). Use the ordinary bed/extruder exclusions and place the list's objects on its existing plate. No alternative geometry or packing algorithm. Apply the returned placements before the ordinary slice of the selected plate. Native treats a result assigned outside the requested plate as arrangement failure (`OrcaSlicer.cpp:5535–5562`); do not silently spill onto another plate.
- `OrcaSlicer.cpp:963–1040,1089–1094` assigns the filament for each STL copy and counts the distinct manifest IDs used on each plate. Preserve these assignments through model assembly and keep the count local to the plate. The shared `plater/arrange_job/polygon.rs` supplies the item's `extrude_ids` from the resolved model volumes. `arrangement/arranger.rs` uses those sets for `Arrange.cpp:815–836`: skip virtual items, collect the packed filament IDs, and add one point per newly introduced ID for by-layer packing.

## Multi-plate lists

`OrcaSlicer.cpp:5375–5405` walks the entire manifest, not just the requested slice plate. Carry the `need_arrange` plate indexes in manifest order from `AssemblyList` into the resolved model's arrangement. Fixed entries keep their existing grid translation (`:5564–5575`). For each arranged plate, use only its member instances in manifest order, fresh selected/unselected items and `ArrangeParams`, and the shared CLI packing job in `plater/arrange_job/cli.rs`. Pack in bed-local coordinates. Map bed zero back to that plate and add its grid origin with the existing placement helpers (`PartPlate.cpp:7905–7946`). Keep the list's membership and object order; do not let an item spill onto another listed plate.

Apply this loop before slice selection. Failure on any arranged plate stops the request with the arrangement failure report below, even if a different plate was requested. A mixed list with plate 1 fixed and plate 2 arranged must match whole ordered plate 2 G-code and report; its all-fixed control must keep matching. Also check both plates requesting arrangement and an overflow on a non-selected plate. Do not add a multi-plate slice action to the existing one-plate Ares adapter.

## Arrangement failure report

When a packed item lands outside the manifest's plate, `OrcaSlicer.cpp:5544–5550` stops before slicing and reports `CLI_OBJECT_ARRANGE_FAILED` (`libslic3r/Utils.hpp:64`, `-21`, shell exit `235` on Linux). Carry that specific failure from the assembly-list route in `plater/arrange_job/cli.rs` into the existing CLI failure reporter in `ares-cli/src/failure/mapping.rs`. Keep the packing and other arrange routes unchanged.

On Linux, write only `result.json` to the selected output directory: `return_code: -21`, `plate_index: 0`, and `error_string: "An error occurred when auto-arranging object(s)."` (`OrcaSlicer.cpp:215,535–565,5549`). No G-code or `sliced_plates`; the slicing metrics and warnings remain empty or zero. Use the existing Ares defaults for pre-slice timings: Native leaves `prepare_time` and `export_time` uninitialized on this exit (`:258–259,555–556`), so compare the rest of the report and assert Ares's zero defaults separately.

Verify with an Ender-3 plate that packs one 125 mm square, then add a second identical square as a separate object, with the same filament and rotation disabled. Native must reach the post-pack spill, not reject the model before arrangement. The fit control must keep whole G-code and success-report parity; the overflow test must detect the exit/report mismatch before the fix.

## Mixed colors on one plate

`libslic3r/PrintConfig.cpp:13197–13200` registers `--allow-multicolor-oneplate` as a Boolean, defaulting to true. `OrcaSlicer.cpp:1670,5489–5491` forwards it to the arrange parameters. Pass it through the assembly-list arrangement options with the other CLI arrange inputs. The flag neither selects arrangement nor changes fixed placement; only plates with `need_arrange: true` run the packer with this setting.

Reuse the shared color score (`libslic3r/Arrange.cpp:815–839`): collect the packed real items' filament IDs, exempt the first real item and either-direction subsets, and apply the existing large cost to the remaining combinations when the flag is false. This is a packing policy, not a manifest-level rejection. Keep both the weak by-layer filament cost and tower preparation unchanged. When the packing result spills off the requested plate, use the existing arrangement failure report.

For a tower-off by-layer mixed plate, omission and `=1` must match whole Native output; `=0` must report the same spill as Native with no G-code. With `=0`, a same-filament arranged plate and a fixed by-object mixed plate must match their respective Native omission controls. Verify exit status, output inventory, full normalized G-code, and the report in both reference lanes.

## Deferred

Calibration-region insertion (`OrcaSlicer.cpp:5485–5486`), and wrapping inputs and wipe-tower estimates (`:5426–5481,5484,5516–5517`) are deferred. See [plate settings](cli-assemble-list-plate-params.md) for how `plate_params` apply at slice time. See [per-object settings](cli-assemble-list-object-params.md) for object and group `print_params` and `height_ranges` on STL lists. Do not change the positional assembly or saved-project CLI arrangement behavior.

## Verification

Stage an Ender-3 list with two off-center STL objects and one filament. Vary only the `need_arrange` bit. Run Native first in both reference lanes and verify that the fixed case preserves placement and the arranged case moves it. Compare all ordered plate 1 G-code bytes with only the generator banner normalized. Add a tower-off mixed-filament plate with the same geometry and filament IDs `1` and `2`. Run fixed, arranged and by-layer controls in both lanes. Native must log `filaments_count 2`, emit both tools, and complete the arrangement for each arranged case. The fixed and arranged one-filament controls must keep whole-output parity before the change. The mixed cases must fail Ares at the existing one-filament validator before the production change, then produce the same output as Native.
