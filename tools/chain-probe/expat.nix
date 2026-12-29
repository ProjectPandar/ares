# Pinned Expat 2.10.0 for every recipe that builds libslic3r with OrcaSlicer 2.5.5.
# OrcaSlicer 2.5.5 requires the entity-amplification guard in Expat >= 2.10.0
# (upstream 95997277), while the pinned nixpkgs still carries 2.8.2.
{ pkgs }:
pkgs.expat.overrideAttrs (old: {
  version = "2.10.0";
  src = pkgs.fetchurl {
    url = "https://github.com/libexpat/libexpat/releases/download/R_2_10_0/expat-2.10.0.tar.gz";
    hash = "sha256-VGajQfnGku96lYpogTEb5Zf44c40WYTPeEFPVHk96kw=";
  };
})
