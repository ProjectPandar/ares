# No-move Z lift normalization

These synthetic two-box projects derive from [`j1-two-tools.3mf`](../type2-tower-entry-z/j1-two-tools.3mf), a Snapmaker J1 (0.4 mm nozzle) project with two stock Snapmaker J1 PLA filament slots. The witness places the two boxes at `(95, 90)` and `(180, 90)`, selects by-object order, disables the prime tower, and sets initial-layer travel to `100%`. The timelapse and by-object templates are empty. The same-tool control assigns the second box to filament slot 1 instead of slot 2; the by-layer control changes only print order.

Run the `no_move_z_lift` tests in `orca_parity` against the official and seeded OrcaSlicer v2.5.0 lanes. Each test compares whole G-code files with only the generator line normalized. The witness also checks that Native emits the raised Z leg after traveling to the second object's origin.
