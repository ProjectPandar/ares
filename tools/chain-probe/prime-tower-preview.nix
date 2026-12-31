# Prime tower preview oracle (docs/architecture/2026-12-31-prime-tower-in-prepare.md):
# OrcaSlicer v2.5.5 with seeded replay plus prime-tower-preview.patch, which with
# ARES_PRIME_TOWER_PREVIEW_DUMP=<path> writes what the Prepare view draws for each plate and exits.
import ./orca-release {
  pname = "orca-slicer-prime-tower-preview";
  patches = [
    ./orca-release/seed.patch
    ./prime-tower-preview.patch
  ];
}
