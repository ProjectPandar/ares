# Two-part filament selection on a belt

## Upstream behavior

Paths refer to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r`.

`PrintApply.cpp:1156–1170` assigns the model volumes their print regions in stored order. `PrintObject.cpp:4378–4431` preserves explicit feature selectors when `region_config_from_model_volume` applies the object and part settings. The base extruder fills unspecified features. Setting only the outer wall can change tools within a part. Assigning the second part its own extruder can change tools between parts.

`Print::object_extruders` in `Print.cpp:689–714` collects both region and model selectors. `ModelVolume::get_extruders` in `Model.cpp:2713–2742` includes each model part's extruder. `LayerTools::extruder` in `GCode/ToolOrdering.cpp:150–177` selects a tool for the actual extrusion. If all six features select the other slot, the inventory still has two entries even though only one tool prints.

## Admission boundary

Narrow the temporary restriction in `crates/ares-core/src/project_slice/belt/volume_admission.rs`. Keep the inventory from `project/effective_config/usage.rs` and the existing region slicing, material validation and tool ordering paths. Printer identity, nozzle diameter and filament names do not determine how the two selectors map to regions. The printer configuration still supplies the physical diameter. The usual temperature compatibility checks apply to the selected materials (`Print.cpp:1910–1948`).

The following limits describe which combinations of upstream behavior remain outside this two-selector port. Existing admissions, including the separate copy path, stay intact.

| Structural limit | Upstream behavior deferred for this combination |
| --- | --- |
| One placement, by layer | `PrintApply.cpp:1956–1959` gives each belt instance a separate print object. Combining tool sequences across those objects and counting layers separately for by-object printing (`GCode.cpp:3506–3538`) require distinct schedules. |
| X belt rotation | `BeltTransform.hpp:62–93` distinguishes the YZ tilt from an XZ tilt or an in-plane spin. The other orientations need the corresponding floor projection and placement of tool changes in the transformed frame (`BeltSliceStrategy.cpp:17–65`). |
| Two configured slots with both indices in the inventory, one physical nozzle | `GCode/ToolOrdering.cpp:1796–1812` maps multiple heads to physical extruders or constructs a nozzle group. Independent heads and ordering a larger slot inventory are separate from the two-slot schedule here. |
| Two nonempty model parts | Each part contributes a printable region. More parts add further region ordering. Modifiers and cutters require parent partitioning and predecessor subtraction (`PrintApply.cpp:1156–1197` and `PrintObjectSlice.cpp:479–505`). Support annotations use separate slices (`PrintObjectSlice.cpp:1745–1762`). |
| Part overrides limited to the extruder | `PrintObject.cpp:4410–4431` also merges per-volume process options. Changes such as a different wall count alter the extrusion roles available for each tool (`PrintRegion.cpp:79–111`). |
| No material painting | `PrintApply.cpp:1202–1221` creates additional painted regions with their own filament assignments and parent ordering. |
| No managed purge tower or marked purge object | `BeltPurge.cpp:47–64,109–123` identifies the purge prism and aligns its layers with the printing objects. Purge allocation during these tool changes remains separate. |
| Support disabled | `Print.cpp:738–768` adds support and interface extruders, including current-tool selection. Their interaction with the two model regions remains deferred. |
| No brim | `GCode/ToolOrdering.cpp:820–840` collects first-layer wall tools for the brim. Coordinating those tools with the belt apron layers in `GCode.cpp:3517–3519` requires additional ordering. |

## Deferred boundary for an active brim

Loading two Generic PETG profiles for the second-part assignment and saving with Native yields a project whose process overrides include only `enable_prime_tower`. The original save (SHA-256 `a607627bbb37616667d3250dff4b95ad7238bb0e03abc6de5e30f64f58629ab6`) stores `no_brim`, but refreshing the process for slicing resolves `auto_brim` with a width of 5 mm. Native then selects tools 63 times, with 62 changes, and uses 131.97 and 75.06 mm. The next step is to account for the apron and first-layer wall tools together in this active-brim case.

The paired Native save `two-part-petg.3mf` additionally protects only `brim_type` as `no_brim`. The resolved width remains 5 mm and no brim prints. Native emits T0 followed by T1 eleven times, with 21 changes, and uses 100.59 and 75.06 mm. Both slots print in both projects.

## Live comparisons

Compare a saved outer-wall override, a second-part assignment and a project with all six feature selectors overridden. Reverse the slot assignments in each. Check that both slots extrude for the wall and part cases and only the feature slot extrudes for the all-feature cases. Keep controls with matching selectors, each default slot and the corresponding single-part feature overrides.

Include three additional Native saves with a changed printer model name, a 0.6 mm nozzle and two PETG profiles respectively. Compare complete ordered CLI and public API G-code to live Native with only the generator line normalized. Check tool selections and per-slot filament lengths. Compare CLI reports byte for byte after normalizing only elapsed times, retaining every warning field.
