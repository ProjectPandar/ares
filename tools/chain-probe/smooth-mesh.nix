let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  source = pkgs.fetchzip {
    name = pin;
    url = "https://codeload.github.com/SoftFever/OrcaSlicer/tar.gz/${pin}";
    extension = "tar.gz";
    hash = "sha256-ekzjq69gqryz6uIttHbKlT+MRdQIUgfu2HAGFQ2XEI8=";
  };
in
assert nixpkgs != "";
pkgs.stdenv.mkDerivation {
  pname = "smooth-mesh-probe";
  version = pin;
  src = source;
  buildInputs = [ pkgs.eigen ];
  postPatch = ''
    cp ${./smooth-mesh.cpp} smooth-mesh.cpp
    cp ${source}/src/libslic3r/TriangleMeshDeal.cpp .
    cp ${source}/src/libslic3r/TriangleMeshDeal.hpp .
    sed -i '/boost\/log\/trivial.hpp/d' TriangleMeshDeal.cpp
  '';
  buildPhase = ''
    runHook preBuild
    g++ -std=c++17 -O2 -DNDEBUG \
      -I ${./smooth-mesh/shim} -I . \
      -I ${source}/deps_src/libigl \
      -I ${pkgs.eigen}/include/eigen3 \
      smooth-mesh.cpp TriangleMeshDeal.cpp \
      -o smooth-mesh
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/smooth-mesh
    install -m755 smooth-mesh $out/bin/smooth-mesh
    printf '%s\n' '${pin}' > $out/share/smooth-mesh/source-pin
  '';
  dontStrip = true;
  separateDebugInfo = false;
}
