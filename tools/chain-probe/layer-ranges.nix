# Real-source height range probe: compiles the pinned GUI_ObjectList.cpp and
# GUI_ObjectLayers.cpp range functions with stubs. The functions are extracted
# from the pinned source by layer-ranges-cut.py; no upstream copy is stored here.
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
  pname = "orca-layer-ranges-probe";
  version = pin;
  src = source;
  nativeBuildInputs = [ pkgs.python3 ];
  buildInputs = [ pkgs.nlohmann_json ];
  postPatch = ''
    cp ${./layer-ranges.cpp} layer-ranges.cpp
    cp ${./layer-ranges-stubs.hpp} layer-ranges-stubs.hpp
    cp ${./layer-ranges-stubs-base.hpp} layer-ranges-stubs-base.hpp
    cp ${./layer-ranges-stubs-widgets.hpp} layer-ranges-stubs-widgets.hpp
    ${pkgs.python3}/bin/python3 ${./layer-ranges-cut.py} . layer-ranges-extracted.inc
    printf '#define ORCA_SOURCE_PIN "%s"\n' '${pin}' > layer-ranges-source-pin.hpp
  '';
  buildPhase = ''
    runHook preBuild
    $CXX -std=c++17 -O2 -DNDEBUG -w -I. -I${pkgs.nlohmann_json}/include layer-ranges.cpp -o layer-ranges-probe
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/layer-ranges-probe
    install -m755 layer-ranges-probe $out/bin/layer-ranges-probe
    printf '%s\n' '${pin}' > $out/share/layer-ranges-probe/source-pin
  '';
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
