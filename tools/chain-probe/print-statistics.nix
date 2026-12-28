# Summary oracle (docs/architecture/web-summary.md): the seeded replay producer
# (1k0p5nlb…-orca-slicer-seed-replay-2.4.2, same source store path) plus
# print-statistics.patch, which with --outputdir <dir> also writes
# <dir>/plate_<n>.print_statistics.json after export: the GUI PrintStatistics totals
# (GCode.cpp:1904-1940) and their GCodeProcessorResult sources.
#
#   ORCA_PRINT_STATISTICS_NIXPKGS=/nix/store/9qzkr0n1671awz5sjrmbgzmbp0y58wpc-source \
#   nix build --impure --cores 8 --no-link --print-out-paths --file tools/chain-probe/print-statistics.nix
let
  source = builtins.getEnv "ORCA_PRINT_STATISTICS_SOURCE";
  nixpkgs = builtins.getEnv "ORCA_PRINT_STATISTICS_NIXPKGS";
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
  pname = "orca-slicer-print-statistics";
  src = builtins.path {
    path = builtins.toPath source;
    name = "orca-slicer-${old.version}-seed-replay-source";
    filter = path: type: builtins.baseNameOf path != ".git";
  };
  buildInputs = builtins.filter
    (dep: !(pkgs.lib.isDerivation dep && pkgs.lib.getName dep == "expat"))
    old.buildInputs ++ [ expat ];
  cmakeFlags = old.cmakeFlags ++ [
    "-DEXPAT_INCLUDE_DIR=${expat.dev}/include"
    "-DEXPAT_LIBRARY=${expat}/lib/libexpat.so"
  ];
  patches = (old.patches or []) ++ [ ./print-statistics.patch ];
})
