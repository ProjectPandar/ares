# Synchronize Type2 tower temperature commands with motion

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) drains the
motion queue before a Type2 `M104` or `M109` when `sync` is true.
`WipeTower2.cpp:650–659` defaults that flag to true. The planner drain is
`M400` for Klipper and `G4 S0` for other flavors (`WipeTower.cpp:719–722`).
`WipeTower2.cpp:707–712` separately skips the drain for Klipper at toolchange
boundaries.

Use the same Type2 temperature writer for every caller. The interface wait
at `:1420`, unloading and cooling changes at `:1504,1626,1672`, and tagged
parked and priming waits at `:1829,1844` all use `sync=true`. The two returns
to the base temperature at `:1422,1435` synchronize only for non-Klipper flavors.
The writer places optional comment text on the temperature line so the
parked and priming waits keep the tag used by interface-temperature
deduplication. Keep the flavor gate on the toolchange-boundary drain.

Use the stock-profile MyToolChanger Klipper Type2 archive with tower waits
enabled. After the park move, the single tagged `M109 S220` follows `M400`.
Compare the complete output through the public API and CLI against both
OrcaSlicer reference lanes using generator-line normalization. Use the
same project with only the wait option disabled as a control. Run the
Type2 and wipe-tower parity groups before and after the change.
