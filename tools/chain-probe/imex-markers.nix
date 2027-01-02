# Preview IMEX marker plan oracle: GCodeViewer::resolve_imex_marker_plan
# (GCodeViewer.cpp:1976-2182) and ImexMarkerPlan (GCodeViewer.hpp:250-272),
# cut verbatim from the pinned source with sed and linked against libslic3r.
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  common = import ./common.nix { inherit pkgs affinity source; };
  expat = common.expat;
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  # Pin the local daemon's builders too, not just the client.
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
  python = common.python;
  slvs = common.slvs;
  ilmBase = common.ilmBase;
  injection = pkgs.writeText "imex-markers.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
  '';
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-imex-markers";
  version = pin;
  src = source;
  patches = [ ./imex-markers.patch ];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./imex-markers.cpp} imex-markers.cpp
    mkdir -p gen
    {
      echo '#pragma once'
      echo '#include "libslic3r/BoundingBox.hpp"'
      echo '#include "libslic3r/PrintConfig.hpp"'
      echo '#include <string>'
      echo '#include <vector>'
      echo 'namespace Slic3r { namespace GUI {'
      echo 'struct GCodeViewer {'
      sed -n '250,272p' src/slic3r/GUI/GCodeViewer.hpp
      echo '    static ImexMarkerPlan resolve_imex_marker_plan(const DynamicPrintConfig& printer_cfg, const std::string& mode, const BoundingBoxf& bed_extents);'
      echo '};'
      echo '}}'
    } > gen/imex_markers_plan.hpp
    sed -n '1976,2182p' src/slic3r/GUI/GCodeViewer.cpp > gen/imex_markers_fn.inc
  '';
  buildInputs = (builtins.filter
    (p: !(builtins.elem (pkgs.lib.getName p) [ "cgal" "opencascade-occt" "expat" ]))
    old.buildInputs) ++ [ pkgs.cgal pkgs.opencascade-occt expat pkgs.assimp pkgs.libdatachannel slvs python ];
  nativeBuildInputs = old.nativeBuildInputs ++ [ python ];
  cmakeFlags = old.cmakeFlags ++ [
    "-DSLIC3R_GUI=OFF" "-DSLIC3R_CAD=OFF" "-DSLIC3R_PCH=OFF"
    "-DORCA_BUILD_PYTHON_STUBGEN_MODULE=OFF"
    "-DPython3_ROOT_DIR=${python}"
    "-DORCA_BUNDLED_UV_EXECUTABLE=${pkgs.uv}/bin/uv"
    "-DCMAKE_PROJECT_INCLUDE=${injection}"
    "-DIlmBase_DIR=${ilmBase}/lib/cmake/IlmBase"
    "-DCMAKE_FIND_PACKAGE_PREFER_CONFIG=ON"
    "-DEXPAT_INCLUDE_DIR=${expat.dev}/include"
    "-DEXPAT_LIBRARY=${expat}/lib/libexpat.so"
  ];
  buildPhase = ''
    runHook preBuild
    cmake --build . --target imex-markers.cpp.o
    cmake --build . --target imex-markers --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/imex-markers
    install -m755 imex-markers $out/bin/imex-markers
    printf '%s\n' '${pin}' > $out/share/imex-markers/source-pin
  '';
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
