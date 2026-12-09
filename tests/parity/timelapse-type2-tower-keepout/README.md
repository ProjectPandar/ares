# Traditional timelapse with Type2 towers

These projects are copies of the read-only witnesses and controls derived
from `../type2-tower-approach-feedrate/xplorer-idex.3mf` (rectangular tower)
and `../type2-tower-entry-z/mytoolchanger-two-tools.3mf` (rib tower rotated
90°). The source settings still select traditional by-layer printing and
Type2; only the saved tower XY, enable flag, and formerly empty timelapse
template are changed. The template renders a comment with the picker
placeholders. All non-settings archive members are byte-identical to source.

| Input | Tower | Native position on all 50 layers |
| --- | --- | --- |
| `xplorer-near.3mf` | `(225,240)` | `(264,195,true)` |
| `xplorer-away.3mf` | `(225,150)` | `(211,254,true)` |
| `xplorer-off.3mf` | disabled at `(225,240)` | `(211,254,true)` |
| `mytoolchanger-near.3mf` | `(190,210)` | `(225,174,true)` |
| `mytoolchanger-away.3mf` | `(190,100)` | `(225,175,true)` |
| `mytoolchanger-off.3mf` | disabled at `(190,210)` | `(225,175,true)` |

The tests assert the live Native markers and tower blocks, then compare
complete ordered Native, public API, and CLI G-code. Only the generator
banner is normalized. See the
[source references](../../../docs/architecture/timelapse-type2-tower-keepout.md).
