let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  cpus = builtins.getEnv "ORCA_BUILD_TASKSET";
  affinity = pkgs.lib.optionalAttrs (cpus != "") {
    realBuilder = "${pkgs.util-linux}/bin/taskset";
    args = [ "-c" cpus "${pkgs.bash}/bin/bash" "-e"
      "${pkgs.path}/pkgs/stdenv/generic/source-stdenv.sh"
      "${pkgs.path}/pkgs/stdenv/generic/default-builder.sh" ];
  };
  source = pkgs.fetchzip {
    name = pin;
    url = "https://codeload.github.com/SoftFever/OrcaSlicer/tar.gz/${pin}";
    extension = "tar.gz";
    hash = "sha256-ekzjq69gqryz6uIttHbKlT+MRdQIUgfu2HAGFQ2XEI8=";
  };
  tbbDev = pkgs.lib.getDev pkgs.onetbb;
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.stdenv.mkDerivation ({
  pname = "simplify-mesh-probe";
  version = pin;
  src = source;
  buildInputs = [ pkgs.eigen pkgs.onetbb ];
  postPatch = ''
    cp ${./simplify-mesh.cpp} simplify-mesh.cpp
  '';
  buildPhase = ''
    runHook preBuild
    cp ${source}/src/libslic3r/QuadricEdgeCollapse.cpp .
    cp ${source}/src/libslic3r/QuadricEdgeCollapse.hpp .
    cp ${source}/src/libslic3r/MutablePriorityQueue.hpp .
    g++ -std=c++17 -O2 -DNDEBUG \
      -I ${./simplify-mesh/shim} -I . \
      -I ${pkgs.eigen}/include/eigen3 -I ${tbbDev}/include \
      simplify-mesh.cpp QuadricEdgeCollapse.cpp \
      -L ${pkgs.onetbb}/lib -ltbb -Wl,-rpath,${pkgs.onetbb}/lib \
      -o simplify-mesh
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/simplify-mesh
    install -m755 simplify-mesh $out/bin/simplify-mesh
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/simplify-mesh
    printf '%s\n' '${pin}' > $out/share/simplify-mesh/source-pin
  '';
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
