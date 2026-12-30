# Real-source bed shape probe: compiles pinned BuildVolume.cpp, Model /
# TriangleMeshSlicer (project_mesh via horizontal_projection) and the
# BedShapeDialog.cpp shape/load functions extracted by bed-shape-cut.py.
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  cpus = builtins.getEnv "ORCA_BUILD_TASKSET";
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
  injection = pkgs.writeText "bed-shape.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
    if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
      function(ares_add_bed_shape_probe)
        find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
        if(NOT TARGET opencv_world)
          add_library(opencv_world INTERFACE)
          target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
        endif()
        find_package(EXPAT REQUIRED MODULE)
        add_executable(bed-shape-probe "''${CMAKE_CURRENT_SOURCE_DIR}/bed-shape.cpp")
        target_compile_features(bed-shape-probe PRIVATE cxx_std_17)
        target_include_directories(bed-shape-probe PRIVATE
          "''${CMAKE_SOURCE_DIR}" "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_SOURCE_DIR}/deps_src"
          "''${CMAKE_BINARY_DIR}")
        target_link_libraries(bed-shape-probe PRIVATE libslic3r EXPAT::EXPAT)
      endfunction()
      cmake_language(DEFER CALL ares_add_bed_shape_probe)
    endif()
  '';
in
assert nixpkgs != "";
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-bed-shape-probe";
  version = pin;
  src = source;
  patches = [];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./bed-shape.cpp} bed-shape.cpp
    cp ${./bed-shape-cut.py} bed-shape-cut.py
    ${pkgs.python3}/bin/python3 bed-shape-cut.py . bed-shape-cut.inc
  '';
  buildInputs = (builtins.filter
    (p: !(builtins.elem (pkgs.lib.getName p) [ "cgal" "opencascade-occt" "expat" ]))
    old.buildInputs) ++ [ pkgs.cgal pkgs.opencascade-occt expat pkgs.assimp pkgs.libdatachannel slvs python pkgs.boost ];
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
    cmake --build . --target bed-shape-probe --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/bed-shape-probe
    install -m755 bed-shape-probe $out/bin/bed-shape-probe
    printf '%s\n' '${pin}' > $out/share/bed-shape-probe/source-pin
  '';
  postInstall = "";
  preFixup = ''
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${./bed-shape.cpp} $out/bin/bed-shape-probe || true
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/bed-shape-probe || true
  '';
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
})
