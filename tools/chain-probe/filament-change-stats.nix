# Probe mode for TODO 799 A.1: the merged-oracle binary with the
# print-statistics patch's `filament_change_stats` field
# (`Print::statistics_by_extruder()`, Print.hpp:1027-1035,
# ToolOrdering.cpp:212-258,3206-3290). Same source/nixpkgs env as
# merged-oracle.nix (`ORCA_PROCGCODE_NIXPKGS`).
(import ./merged-oracle.nix).overrideAttrs (old: {
  pname = "orca-slicer-filament-change-stats";
})
