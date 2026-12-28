# Flush matrix rebuild uses loaded support flags

When the CLI changes the nozzle volume types, Native rebuilds the flush
volume matrix in `OrcaSlicer.cpp:3851-4023` from the loaded print config.
That rebuild runs before `m_extra_config` is applied to `m_print_config`
(`OrcaSlicer.cpp:4168`), so `filament_is_support` overrides supplied on the
command line do not affect the rebuilt matrix. The final applied config
still reports the CLI support flags; only the matrix values use the loaded
project's support flags.

A reduction on `nozzle-reader-clearance/left.3mf` needs
`--nozzle-volume-type "Hybrid,TPU High Flow"` (triggers the rebuild),
`--filament-is-support=1,0,0` (CLI value that must not enter the rebuild),
and `--extruder-printable-area` (keeps the model printable); Native produces
matrix row 474/311 while Ares produced support-specialised 700/230.
Ares now captures `filament_is_support` in `PreparationContext` before CLI
overrides mutate the raw project settings and uses that snapshot for the
matrix calculation.
