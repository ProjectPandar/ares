# Type1 contact tool-change entry

Extend [Type1 contact block entry and priming](type1-contact-block-priming.md) to the interface-enabled `Contact` filament change exercised on the same Type1 tower. Port the entry and template handoff from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

In `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/tool_change.rs`, keep the planned wipe length, depth, and purge volume through `tool_change_new` (`src/libslic3r/GCode/WipeTower.cpp:3516–3533,3619`). The template uses that purge volume to derive its flush lengths and receives the filament interface purge option as a separate placeholder (`src/libslic3r/GCode.cpp:1333–1335,1448–1461`).

Use the incoming category's wipe gap and the planned wipe length to locate the contact change's initial raster row (`WipeTower.cpp:2238–2266,5535–5543`). Apply the incoming filament's outward X offset and reuse the contact block's shared-bed clamp (`:2267–2285,3553–3556`). The result's start position drives the direct return travel and the first wipe row's extrusion (`GCode.cpp:1131–1137,1513–1518`).

Pass the interface temperature through the existing template configuration (`GCode.cpp:1386–1409,1451–1453`). Remove the Type1 contact change writer's extra temperature and pre-extrusion commands. The upstream raw wipe omits those commands on this route (`WipeTower.cpp:4247–4263,4305–4310,4352–4353`). The separate contact finish raster retains its own temperature and priming sequence.

The support cap projects in the contact block parity cases also reach a single-nozzle `Contact` change at Z10. Their full-stream comparisons cover the flush lengths, direct return X and Y, wipe raster and temperature commands in both Native modes. Ramming, skip points, Type2, and the PETG switcher approach remain deferred.
