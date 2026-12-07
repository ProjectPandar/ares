# Skip imported custom layer events in direct STL slicing

## Contract

For one positional STL with explicit machine/process and filament preset lists, `--slice 0`, and `--outputdir`, honor `--skip-modified-gcodes` on the events read from `--load-custom-gcodes`. When true, remove only items of type `Custom`, regardless of payload. Preserve the plate index, mode, and the order and values of all other items, including `PausePrint`, `Template`, `ColorChange`, and `ToolChange`. Omission and explicit false keep every item. The flag is independent of its position relative to `--slice`. Without an event file it has no effect on this route, including on start, pause, and other preset scripts.

## Native order and Rust scope

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) defines the false-by-default boolean in `src/libslic3r/PrintConfig.cpp:13218–13221` and reads it in `src/OrcaSlicer.cpp:1605–1607`. The external JSON is parsed into a plate map (`:2048–2073`), the map replaces the model events (`:4104–4115`), then `:4117–4134` removes only `CustomGCode::Custom` from each plate. Later, `src/libslic3r/GCode.cpp:5765–5771` emits the same `;CUSTOM_GCODE` tag for both `Template` and `Custom`, but the former renders `template_custom_gcode` and the latter uses the event payload. Filtering must operate on event types before emission, not on G-code tags or text.

Apply the filter in `ares-cli` after the existing JSON parser accepts the file and before its typed event map is installed in the slice context. Use the existing direct-single-STL-with-presets admission predicate and pass the policy from `direct_stl.rs` to `custom_gcodes.rs`. Keep file errors, saved-project loading and filtering, preset refresh, archives, multiple inputs, and G-code generation unchanged. Warning logging at non-default levels is deferred.

## Paired verification

Use one synthetic STL and an external `SingleExtruder` JSON with `PausePrint`, `Custom`, and `Template` events at separate layers. Add distinct markers to the preset start script, the custom payload, and `template_custom_gcode`; keep the preset pause script `M25`. In official and seeded Native, then Ares with the same argv, compare exit, stdout/stderr at debug level 0, inventory, complete timing-normalized report, and complete banner-normalized G-code.

For a bare flag before or after `--slice` and for `=true`, the custom payload must be absent, the pause and template events must stay, and the preset start script must stay. Controls: the mixed file without the flag or with `=false`; the retained-events-only file without the flag; and no file with and without the flag. The retained-events-only control produces the same complete normalized outputs as the filtered Native case. No saved-project behavior is inferred from this fixture.
