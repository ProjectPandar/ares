# H2C traditional snapshot position

Both projects use the three 10 mm cubes and saved configuration from
[`h2c_auto_flush_three_pla.3mf`](../filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf).
Their build items remain at `(115.4,166)`, `(115.4,154)`, and `(127.4,166)` mm.
Only `Metadata/project_settings.config` changed: both enable the prime tower;
`h2c-snapshot.3mf` uses the stock H2C timelapse template from the pinned
OrcaSlicer resources and `h2c-no-snapshot.3mf` uses an empty template.

The full saved-project CLI output is compared with live OrcaSlicer.
See [object exclusions for traditional timelapse](../../../docs/architecture/traditional-timelapse-object-exclusions.md).
