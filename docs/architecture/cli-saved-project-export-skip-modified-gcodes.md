# Skip modified filament G-code in saved 3MF export

Positional unsliced `--export-3mf` of a saved BBL-family 3MF uses the same retained filament merge as saved slicing. With `--skip-modified-gcodes` enabled, the merge restores retained `filament_start_gcode` and `filament_end_gcode` from the system preset and removes those script keys from an authored dirty column. A marked non-script value, such as `filament_density`, remains protected. `--load-filaments` still replaces its listed slots, and skip does not reset the explicit replacement's scripts.

The flag applies with or without `--uptodate`; it does not imply `--uptodate`. When skip is omitted or explicitly false, opt-in refresh keeps marked scripts. This change leaves export with both flags omitted on its existing route. Native's automatic refresh of unprotected values when both flags are omitted is a separate gap. Sliced export, STL export, and Custom layer events are outside this change.

## Native boundary

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` reads `skip_modified_gcodes` in `src/OrcaSlicer.cpp:1605–1607`. `:2775–2788` separates refresh admission from the rule for preserving unlisted settings; `:3571–3577` distinguishes retained refresh from explicit filament inputs. `:3670–3678` releases dirty G-code keys only on the retained path, and `:3804–3811` serializes the remaining dirty keys. `:8081–8086` and `:8393–8405` pass the resulting config to the archive serializer.

The Ares export adapter supplies the existing `ProjectPresetRefresh` to saved project composition. Script reset stays in `profiles/project_refresh/filament/slot.rs:38–44`; the archive writer receives the composed raw settings without an export-specific merge.

## Verification

Run the pinned Native controls and active cases before Ares in the official and seeded lanes. Compare settings parsed from `Metadata/project_settings.config`: complete start/end script vectors, density, and the dirty-column vector. For full and partial `--uptodate`, compare omission of skip against the enabled flag; also compare explicit false for full refresh. For skip without `--uptodate`, compare the active outputs and verify the retained script delta against each engine's own no-flag control, since Native and Ares already differ on unprotected density there.

Compare exit status, output inventory, elapsed-normalized reports, member order, and members that matched on the base. Exclude `3D/3dmodel.model` and `Metadata/project_settings.config` from raw byte comparison; assert the selected settings as parsed values.
