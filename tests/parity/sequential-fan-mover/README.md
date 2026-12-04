# Sequential FanMover scope

These cases use the two 0.20 mm slabs from the J1
`../timelapse-photo-head-count/equal-one-layer-off-marker.3mf` fixture.
Their build-item translations are `(95,90)` and `(180,90)`. The tower
is off and the timelapse template emits a layer-Z comment.

| Input | Print sequence | Fan speedup | Initial travel speed | Native marker pairs after first layer starts |
| --- | --- | --- | --- | --- |
| `small-seq-default.3mf` | By object | 0.3 s | 80% | 1 |
| `small-seq-default-off.3mf` | By object | Off | 80% | 0 |
| `small-layer-uniform.3mf` | By layer | 0.3 s | 100% | 0 |
| `small-seq-uniform.3mf` | By object | 0.3 s | 100% | 1 |

The tests also check the startup marker pair in each fan-enabled case
and compare complete live Native, API and CLI G-code after normalizing
the generator banner. See the [source references](../../../docs/architecture/sequential-fan-mover.md).
