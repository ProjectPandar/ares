# Filament selection for two model parts on a belt

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) handles this case in `src/libslic3r`.

- `PrintApply.cpp` lines 1956–1959 create a separate print object for each belt instance. Lines 1156–1170 of `generate_print_object_regions` assign each model part a region in stored order.
- `PrintObject.cpp` lines 4378–4431 preserve explicit feature selectors when `region_config_from_model_volume` applies the object and part settings. The base extruder fills unspecified features. Setting just the outer wall can therefore change tools within a part. Assigning the second part its own extruder can change tools between parts.
- `Print::object_extruders` in `Print.cpp` lines 689–714 collects both region and model selectors. `ModelVolume::get_extruders` in `Model.cpp` lines 2713–2742 includes each model part's extruder. `LayerTools::extruder` in `GCode/ToolOrdering.cpp` lines 150–177 selects the tool for each extrusion. If all six features select the other slot, the inventory still has two entries even though only one tool prints.

## Rust boundary

Narrow the temporary multipart restriction in `crates/ares-core/src/project_slice/belt/volume_admission.rs` for a single by-layer placement of two ordinary, nonempty model parts on the stock IdeaFormer IR3 V2 setup. The setup uses one 0.4 mm nozzle and two PLA slots. Both slots must be valid in the resolved inventory. The new case excludes support, brim, painted material assignments and managed purge towers. Retain the combined inventory from `project/effective_config/usage.rs` and use the existing region and tool ordering paths. The one-used-slot rule for copies and the later material checks stay in place.

Defer other slot counts and materials, independent heads, multiple placements, modifiers, negative volumes and changes to support, warning generation or tool ordering.

## Live comparisons

Compare a saved outer-wall override, a second-part assignment and a project with all six feature selectors overridden. Reverse the slot assignments in each. Verify that both slots extrude for the wall and part cases and only the feature slot extrudes for the all-feature cases. Keep controls with matching selectors, each default slot and the corresponding single-part feature overrides.

For each input, compare the complete ordered CLI and public API G-code to a live Native slice with only the generator line normalized. Check tool selections and per-slot filament lengths. Compare CLI reports byte for byte after normalizing only elapsed times. Keep all warning fields in the comparison.
