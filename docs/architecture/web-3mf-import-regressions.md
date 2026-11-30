# Web 3MF import lifecycle and project choice

## Source boundary

The reference is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This fixes the web adapter for [3MF model import](three-mf-geometry-import.md);
it does not add a second archive loader or alter the meaning of `LoadStrategy`.

| Behavior | OrcaSlicer source | Ares destination |
| --- | --- | --- |
| Import begins with an application-modal loading indicator | `src/slic3r/GUI/Plater.cpp:9004–9009`, `Plater::priv::load_files` | `web/app/src/state/actions.ts` publishes loading before reading the file. Cancel or read failure leaves the previous scene and selection intact. |
| The default is `ask_when_relevant`; a single 3MF opens as a project on an empty plate and prompts when objects are present | `src/libslic3r/AppConfig.cpp:624–625`; `src/slic3r/GUI/Plater.cpp:18865–18871` (drop), `:18923–18979` (`determine_load_type`, `Plater::open_3mf_file`), `:19024–19039` (`Plater::add_file`) | `web/app/src/shell/` applies the same decision to a drop and File > Import. The existing project/geometry choices call the existing strategy API; cancel does not start import. |
| The Import submenu has model, ZIP archive, and configs, in that order | `src/slic3r/GUI/MainFrame.cpp:3113–3132`, File menu construction | `web/app/src/shell/FileMenu.tsx` uses the existing supported-model row and removes the separate geometry row and its picker wiring. |
| Nonnegative slice status updates reach the plater progress indicator | `src/slic3r/GUI/Plater.cpp:13150–13167`, `Plater::priv::on_slicing_update` | The `web/app/src/state/actions.ts` slice path and the plater/worker adapters must deliver progress while the slice is active. Identify the change in the archive-import path before choosing a fix. |
| Presets are loaded before startup completes | `src/slic3r/GUI/GUI_App.cpp:3717–3724,3870–3878`, preset loading and `post_init` | Resolve the initial selected process settings before the ready state in the web startup/preset path. Identify which request escapes the ready boundary before changing it. |
| Printer model and nozzle resolve through a compatible printer preset | `src/slic3r/GUI/Plater.cpp:13016–13024,1934–1942`, calls to `PresetBundle::get_similar_printer_preset` | Recheck the accepted archive-import build with all native fixture tools configured. Change the Ares preset resolution path only if the regression reproduces and its cause is established. |
| A reopened project's embedded profile may share a name with an installed profile without causing an ambiguous catalog entry | `src/libslic3r/Preset.cpp:3028–3154` compares print parameters while loading external presets; equal values reuse the existing preset, while differing values select the existing preset and apply loaded edits. `:3157–3163` updates project-embedded profiles. If a new external preset is required, `:3171–3205` derives `new_name = prefix + "(" + name + ")"`; `prefix` is `original_name` (or `original_name + "-" + idx`) or, when empty, `inherits` (or `inherits + "-" + idx`) until unused. For a 3MF, `src/libslic3r/PresetBundle.cpp:6158,6281–6300` derives `name` from the external source filename and passes it to `load_external_preset`. | `web/app/src/state/threeMfImport.ts` performs content-aware collision handling for the auxiliary `currentProfiles` bundle: equal print-parameter duplicates are reused; differing profiles are retained with exactly that upstream-derived name using the 3MF filename as `name`, while the opened file's original profile IDs continue through the existing selector in `crates/ares-core/src/profiles/project_selection/collection.rs:191–244`, which applies the embedded values as edited or project-local state. The broader persistence semantics for standalone user imports and every `LoadAndSelect` mode remain deferred. |

The internal archive-import helper in `web/packages/ares-wasm-js` must not add an
entry to the public package. This is an Ares package boundary, not an OrcaSlicer
behavior; the existing package file list is the contract.

## Scope and verification

Only the single-3MF decision under the default policy is included. The settings
UI and alternate policy values, standalone archive config choices, additional
model formats, and changes to multi-file policy are deferred.

Use the existing loading, metadata, file menu, package, slicing progress,
startup, and nozzle browser contracts unchanged. Exercise both drop and picker
with and without existing objects. Compare the complete browser suite across
clean builds of the predecessor and the fix, with the same native fixture tools.
