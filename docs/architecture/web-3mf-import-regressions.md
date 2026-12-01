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
| Nonnegative slice status updates reach the plater progress indicator | `src/slic3r/GUI/Plater.cpp:13150–13167`, `Plater::priv::on_slicing_update` | Archive-import sessions forward the same status callback as byte-loaded sessions. The project slice passes the catalog, `FROM_PROJECT` and thumbnail rendering to the asynchronous processed slice. |
| Presets are loaded before startup completes | `src/slic3r/GUI/GUI_App.cpp:3717–3724,3870–3878`, preset loading and `post_init` | Resolve the initial selected process settings before the ready state in the web startup/preset path. Identify which request escapes the ready boundary before changing it. |
| Printer model and nozzle resolve through a compatible printer preset | `src/slic3r/GUI/Plater.cpp:13016–13024,1934–1942`, calls to `PresetBundle::get_similar_printer_preset` | Recheck the accepted archive-import build with all native fixture tools configured. Change the Ares preset resolution path only if the regression reproduces and its cause is established. |
| A reopened project selects its own presets without publishing a User preset | `Plater::load_project` calls `reset` before loading (`src/slic3r/GUI/Plater.cpp:16222–16233`), and `reset` clears project-embedded presets (`:10905–10906`). `PresetBundle::load_config_file_config` passes `LoadAndSelect::Always` and the 3MF basename (`src/libslic3r/PresetBundle.cpp:6281–6300`). `PresetCollection::load_external_preset` reuses an equal preset or selects an existing preset and updates its edited copy (`src/libslic3r/Preset.cpp:3093–3106,3133–3155`). If it needs a new external preset, it derives `prefix + "(" + name + ")"` and marks the 3MF preset as project-embedded, not a User preset (`:3171–3224,3246–3253`). | The archive worker uses `currentProfiles` only to supply the fallback settings for geometry imports. Equal auxiliary profiles can reuse a catalog entry; differing ones use the source project's filename to disambiguate the request-local name. The project selector in `crates/ares-core/src/profiles/project_selection/collection.rs` sees only the installed and user catalog; it applies incoming values to the selected preset or creates a project-local one. |

The internal archive-import helper in `web/packages/ares-wasm-js` must not add an
entry to the public package. This is an Ares package boundary, not an OrcaSlicer
behavior; the existing package file list is the contract.

## Scope and verification

Only the single-3MF decision under the default policy is included. The settings
UI and alternate policy values, standalone archive config choices, additional
model formats, and changes to multi-file policy are deferred.

Keep the loading, metadata, file menu, package, slicing progress, startup, and
nozzle assertions. Tests that replace a project through the import picker choose
Open as project. Exercise both drop and picker with and without existing objects.
Compare the complete browser suite across clean builds of the predecessor and the
fix, with the same native fixture tools.
