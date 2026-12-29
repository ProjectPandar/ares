# Tree Slim/Strong/Hybrid support interface ironing

## Upstream behavior

v2.5.5 shares `generate_support_ironing` between normal support and tree
support (`SupportCommon.cpp:621-640`). Tree support uses it for the top raft
interface under the object when `support_ironing` is enabled and for
uncovered roof/roof-first areas, filling roof interfaces solid and skipping
roofs printed as base material (`TreeSupport.cpp:1618-1668, 1700-1818` in
v2.5.5). Only the area not covered by the support layer directly above is
ironed.

## Ares correction

The shared support-material ironing path is exposed as
`append_support_ironing`. Tree non-organic raft interfaces iron their top
layer when enabled, and roof/roof-first groups fill at the top interface
density and iron the roof minus the upper layer's support areas.

## Witness

`tests/parity/tree-support-interface-ironing/witness.3mf`: slim-shelf with
Tree Slim and `support_ironing=1`. Official 2.5.0 emits no ironing paths;
2.5.5 emits 29 `;TYPE:Ironing` paths.
