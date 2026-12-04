# Traditional timelapse photo-head selection

These files are the discovery inputs derived from
`../type2-tower-entry-z/j1-two-tools.3mf`, keeping its saved settings,
XY placements and head assignments. The two boxes are shortened along Z
to one or two layers at the saved heights (Z0.20 and Z0.36), with matching
Z placement metadata. The tower enable flag and the comment-only timelapse
template are the only settings changed. The comment does not invoke the
position picker.

| Input | Layers printed on heads T0 / T1 | Tower | Native snapshot heads |
| --- | --- | --- | --- |
| `left-tall-off-marker.3mf` | 2 / 1 | off | T0, T0 |
| `left-tall-on-marker.3mf` | 2 / 1 | on | T0, T0 |
| `left-tall-off-empty.3mf` | 2 / 1 | off | no marker (empty template) |
| `right-tall-off-marker.3mf` | 1 / 2 | off | T1, T1 |
| `equal-one-layer-off-marker.3mf` | 1 / 1 | off | T1 |

The parity tests observe the heads in live Native output and compare the
complete ordered output of Native, the public API and CLI. Only the
generator banner is normalized. See the
[source references](../../../docs/architecture/timelapse-photo-head-count.md).
