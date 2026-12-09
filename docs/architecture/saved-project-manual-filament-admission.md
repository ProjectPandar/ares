# Saved-project manual filament admission

OrcaSlicer v2.5.0 checks a plate's used logical filaments against its resolved manual map during CLI preflight (`OrcaSlicer.cpp:6676,6724–6736,6891–6907`). On multi-extruder machines, the bit at the mapped physical extruder index minus one must be set in each used filament's printable mask. An unused slot cannot reject the plate. A missing mask entry is not a rejection by this check.

Run this check on the saved-project CLI path after loading and selecting the plate, before print validation and grouping. A violation exits with −68 and reports “Some filaments cannot be printed on the extruder mapped to.” in Linux `result.json`, without emitting plate G-code. Automatic maps, single-extruder machines, unsliced exports, and non-CLI slicing do not use this check. Keep the BBL API check at grouping time.

The paired witnesses use the mixed-nozzle Snapmaker U1 with logical slots 1 and 3, including an inactive-slot control, and a Bambu Lab H2C with right-only TPU manually mapped to the left head.
