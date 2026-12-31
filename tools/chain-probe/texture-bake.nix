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
  pname = "texture-bake-probe";
  version = pin;
  src = source;
  buildInputs = [ pkgs.eigen pkgs.onetbb ];
  postPatch = ''
    cp ${./texture-bake.cpp} texture-bake.cpp
  '';
  buildPhase = ''
    runHook preBuild
    mkdir -p libslic3r
    cp -r ${source}/src/libslic3r/TextureBake libslic3r/
    cp ${./texture-bake/shim/libslic3r/Point.hpp} libslic3r/Point.hpp
    cp ${./texture-bake/shim/libslic3r/TriangleMesh.hpp} libslic3r/TriangleMesh.hpp
    cp ${./texture-bake/shim/libslic3r/libslic3r.h} libslic3r/libslic3r.h
    g++ -std=c++17 -O2 -DNDEBUG -ffp-contract=off \
      -I . -I ${./texture-bake/shim} -I ${pkgs.eigen}/include/eigen3 -I ${tbbDev}/include \
      texture-bake.cpp libslic3r/TextureBake/TextureBakeIndex.cpp \
      libslic3r/TextureBake/TextureBakeMesh.cpp libslic3r/TextureBake/TextureBakeDisplace.cpp \
      libslic3r/TextureBake/TextureBakeSubdivide.cpp libslic3r/TextureBake/TextureBakeRegularize.cpp \
      libslic3r/TextureBake/TextureBakeRelocate.cpp libslic3r/TextureBake/TextureBakeFlip.cpp \
      libslic3r/TextureBake/TextureBakeRepair.cpp libslic3r/TextureBake/TextureBakeDecimate.cpp \
      libslic3r/TextureBake/TextureBakePipeline.cpp libslic3r/TextureBake/TextureBakeDebug.cpp \
      -L ${pkgs.onetbb}/lib -ltbb -Wl,-rpath,${pkgs.onetbb}/lib \
      -o texture-bake
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/texture-bake
    install -m755 texture-bake $out/bin/texture-bake
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/texture-bake
    printf '%s\n' '${pin}' > $out/share/texture-bake/source-pin
  '';
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
