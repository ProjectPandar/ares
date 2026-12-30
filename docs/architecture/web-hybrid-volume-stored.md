# The stored nozzle flow type keeps Hybrid out of the app config

`TabPrinter::set_extruder_volume_type` (`Tab.cpp:8728-8750`) applies the selected flow type to the
project's `nozzle_volume_type`, then stores a copy under the selected printer in the app config
(`nozzle_volume_types`, `AppConfig.cpp:1555-1580`). Before writing that copy it replaces every
`Hybrid` with `Standard` (`Tab.cpp:8741-8747`), because Hybrid depends on the nozzles installed
on the connected printer and must not be restored in a later session. The project value and the
live selection stay `Hybrid`.

The browser currently writes the selection straight into `storedConfig.nozzleVolumeTypes`
(`setVolumeType`, `web/app/src/state/extruders.ts`). The stored copy must use `Standard` for
`Hybrid`, including other entries of the extruder list; switching printers and returning, or
reloading the page, then selects `Standard` instead of `Hybrid`.
