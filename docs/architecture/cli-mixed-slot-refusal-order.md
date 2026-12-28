# Mixed-slot refusal follows nozzle inventory

`build_filament_group_context` builds the physical nozzle inventory and throws
`No valid nozzle found. Please check nozzle count.` immediately when the list is
empty (`ToolOrdering.cpp:1640-1644`). Ares checked mixed-slot rejection before
that inventory check, so a configuration with both mixed slots and an empty
nozzle inventory reported `unsupported automatic filament grouping context`
(export exit 243) instead of Native's slicing refusal.

Keep the mixed-slot guard, but run it after nozzle inventory and the
For-Match empty-AMS refusal, where the remaining grouping dispatch rejects
configurations it cannot solve. A mixed-slot plate still refuses with the same
unsupported context once the earlier Native checks pass.
