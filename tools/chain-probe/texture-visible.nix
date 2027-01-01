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
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.stdenv.mkDerivation ({
  pname = "texture-visible-probe";
  version = pin;
  src = source;
  nativeBuildInputs = [ pkgs.clang ];
  buildInputs = [ pkgs.eigen ];
  postPatch = ''
    cp ${./texture-visible.cpp} texture-visible.cpp
    mkdir -p shim/libslic3r
    cp ${./texture-bake/shim/libslic3r/TriangleMesh.hpp} shim/libslic3r/TriangleMesh.hpp
    cp ${./texture-bake/shim/libslic3r/libslic3r.h} shim/libslic3r/libslic3r.h
    cp ${./texture-bake/shim/libslic3r/Point.hpp} shim/libslic3r/Point.hpp
    sed -n '5298,5422p' ${source}/src/slic3r/GUI/Gizmos/GLGizmoTextureDisplacement.cpp > oracle-visible.inc
    sed -n '509,551p' ${source}/src/slic3r/GUI/MeshUtils.cpp > oracle-unobscured.inc
  '';
  buildPhase = ''
    runHook preBuild
    clang++ -std=c++17 -O2 -DNDEBUG -Werror -I shim -I . -I ${pkgs.eigen}/include/eigen3 texture-visible.cpp -o texture-visible
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin
    install -m755 texture-visible $out/bin/texture-visible
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/texture-visible
    printf '%s\n' '${pin}' > $out/source-pin
  '';
  dontStrip = true;
} // affinity)
