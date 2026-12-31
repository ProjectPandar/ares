# Mixed-slot plate check precedes manual map admission

Native's per-plate loop validates mixed filament slots before the
manual/Nozzle Manual map admission block (`OrcaSlicer.cpp:6680-6721` precedes
`:6819-6836`). Ares applied the CLI filament maps first, and
`apply_cli_filament_maps` could return `NozzleManualAdmission` (exit 254)
before `mixed_filament::check_plate` ran, hiding the earlier
`MixedFilamentInvalid` refusal (exit 187).

Run the per-plate mixed-filament consistency check before applying the CLI
filament maps, matching the Native refusal order. The later map-admission
checks still reject the same configurations when the mixed slots are valid.
