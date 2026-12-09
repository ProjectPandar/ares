# Vendor preset inheritance in installation order

## Native installation

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) installs process, filament, then machine rows, walking each collection in manifest order (`PresetBundle.cpp:8101–8118`). For a nonempty `inherits`, it resolves a registered configuration from the current collection first, then the base bundle. If neither has the name, it returns `Can not find inherits`. This runs before include overlays and the config-only decision, so a missing parent fails even for an unselected row or an ordinary `instantiation="false"` row (`:7794–7825,7830–7862`). The Orca filament library publishes its filament configuration map for subsequent vendor loads.

`install_vendor_entries` first collects the names used as parents or includes in the collection (`:8036–8044`). It scans the rows, tracking referenced names declared in the current run. Before a row that inherits or includes a name in the current run, it resolves and commits that run, clears its names, and starts the next run at the dependent row. It flushes the final run at the end (`:8073–8096`). `ParallelResolve.hpp::resolve_then_commit` resolves each batch of up to 64 against the registrations visible before the batch and commits the results in row order. Commit registers retained configurations and reports failure through `failed_loading_error` (`PresetBundle.cpp:7970–7976,8028–8029,8066–8071`). A child that resolves through the library keeps that parent if a local row with the same name appears later.

## Ares boundary

Run the same dependency scan, batch resolution, and ordered commit inside `Catalog::push_vendor`, shared by CLI source manifests, one-shot JSON catalogs and incremental WASM catalogs. Resolve and retain the parent record position at install time so later composition and printer admission use the same parent. Ordered commits publish the records for subsequent batches. A failed vendor install returns `SliceError::InvalidPresetFile` and rolls back that vendor's catalog entries, leaving previously loaded vendors and imports usable.

Native bulk loading installs `OrcaFilamentLibrary` before installing dependent vendors (`PresetBundle.cpp:3419–3424,3450–3474`). Ares likewise places the library first in a one-shot JSON catalog or CLI installed-resource scan, preserving relative order for other vendors. Incremental callers load the library explicitly before any dependent vendor.

The port uses the existing config composition and include overlay rules. Include names participate in run splitting. User/import inheritance and its missing-parent diagnostics follow their existing lookup. Filament-ID and printer model and variant admission retain their respective checks. Desktop `PresetBundle::load_vendors` and CLI source resolution use the same Native installer with caller-specific error handling (`PresetBundle.cpp:654–688,3419–3424,3483–3500`). The CLI maps rejected explicit source loads to exit 251, a report with code −5, and absent G-code (`OrcaSlicer.cpp:2238–2241`).

## Verification

Use pinned Native first in both lanes. Keep the selected presets and geometry fixed while moving an unselected machine, process, or filament child across its exact parent row. Cover absent parents for an instantiated and a config-only process. Compare complete G-code after generator-banner removal and complete `result.json` after the four wall-clock fields are normalized. Exercise library fallback with a same-name local parent registered before or after the child, and check that incremental and one-shot catalogs surface invalid vendor inheritance. Run the bundled WASM catalog tests against the shipped manifests.
