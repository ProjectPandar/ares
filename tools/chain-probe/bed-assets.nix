# Bed asset selection oracle: links the complete pinned libslic3r, loads all
# vendors, calls PresetUtils/system_printer_bed_model/texture,
# PresetBundle::get_stl_model_for_printer_model/get_texture_for_printer_model,
# and the Bed3D::detect_type body cut from 3DBed.cpp by sed line range.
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
  common = import ./common.nix { inherit pkgs source; };
  expat = common.expat;
  python = common.python;
  slvs = common.slvs;
  ilmBase = common.ilmBase;
  injection = pkgs.writeText "bed-assets.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
    if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
      function(ares_add_bed_assets_probe)
        find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
        if(NOT TARGET opencv_world)
          add_library(opencv_world INTERFACE)
          target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
        endif()
        find_package(EXPAT REQUIRED MODULE)
        add_executable(bed-assets-actions ${./bed-assets-probe.cpp})
        target_compile_features(bed-assets-actions PRIVATE cxx_std_17)
        target_include_directories(bed-assets-actions PRIVATE
          "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_SOURCE_DIR}/deps_src"
          "''${CMAKE_SOURCE_DIR}/gen" "''${CMAKE_BINARY_DIR}/gen")
        target_link_libraries(bed-assets-actions PRIVATE libslic3r EXPAT::EXPAT)
      endfunction()
      cmake_language(DEFER CALL ares_add_bed_assets_probe)
    endif()
  '';
in
assert nixpkgs != "";
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-bed-assets-actions";
  version = pin;
  src = source;
  patches = [];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./bed-assets-probe.cpp} bed-assets-probe.cpp
    mkdir -p gen
    sed -n '458,487p' src/slic3r/GUI/3DBed.cpp > gen/bed_detect_type.inc
  '';
  buildInputs = (builtins.filter
    (p: !(builtins.elem (pkgs.lib.getName p) [ "cgal" "opencascade-occt" "expat" ]))
    old.buildInputs) ++ [ pkgs.cgal pkgs.opencascade-occt expat pkgs.assimp pkgs.libdatachannel slvs python ];
  nativeBuildInputs = old.nativeBuildInputs ++ [ python pkgs.removeReferencesTo ];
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
    cmake --build . --target bed-assets-actions --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/bed-assets
    install -m755 bed-assets-actions $out/bin/bed-assets-actions
    printf '%s\n' '${pin}' > $out/share/bed-assets/source-pin
  '';
  postInstall = "";
  postFixup = ''
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/bed-assets-actions
  '';
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
