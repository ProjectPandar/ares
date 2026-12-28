# Standalone GCodeProcessor oracle (`--process-gcode <file>` and
# `--dump-moves <csv>`), built from a clean upstream 2.5.5 worktree with
# procgcode.patch. Usage (same pinned nixpkgs as scripts/orca-replay/build.nix):
#
#   ORCA_PROCGCODE_SOURCE="$PWD/OrcaSlicer" \
#   ORCA_PROCGCODE_NIXPKGS=/nix/store/9qzkr0n1671awz5sjrmbgzmbp0y58wpc-source \
#   nix build --impure --no-link --print-out-paths --file tools/chain-probe/procgcode.nix
let
  source = builtins.getEnv "ORCA_PROCGCODE_SOURCE";
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  expat = pkgs.expat.overrideAttrs (old: {
    version = "2.10.0";
    src = pkgs.fetchurl {
      url = "https://github.com/libexpat/libexpat/releases/download/R_2_10_0/expat-2.10.0.tar.gz";
      hash = "sha256-VGajQfnGku96lYpogTEb5Zf44c40WYTPeEFPVHk96kw=";
    };
  });
in
assert source != "";
assert nixpkgs != "";
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-slicer-procgcode";
  src = builtins.path {
    path = builtins.toPath source;
    name = "orca-slicer-${old.version}-procgcode-source";
    filter = path: type: builtins.baseNameOf path != ".git";
  };
  buildInputs = builtins.filter
    (dep: !(pkgs.lib.isDerivation dep && pkgs.lib.getName dep == "expat"))
    old.buildInputs ++ [ expat ];
  cmakeFlags = old.cmakeFlags ++ [
    "-DEXPAT_INCLUDE_DIR=${expat.dev}/include"
    "-DEXPAT_LIBRARY=${expat}/lib/libexpat.so"
  ];
  patches = (old.patches or []) ++ [ ./procgcode.patch ];
})
