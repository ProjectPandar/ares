# Runtime Model::read_from_archive observer. Uses the existing chain-probe
# nixpkgs selector; upstream sources are fetched by immutable revision/hash.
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
  common = import ./common.nix { inherit pkgs source; };
  expat = common.expat;
  python = common.python;
  slvs = common.slvs;
  ilmBase = common.ilmBase;
  injection = pkgs.writeText "triangle-paint.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
    if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
      function(ares_add_triangle_paint_probe)
        find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
        if(NOT TARGET opencv_world)
          add_library(opencv_world INTERFACE)
          target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
        endif()
        find_package(EXPAT REQUIRED MODULE)
        add_executable(triangle-paint "''${CMAKE_SOURCE_DIR}/triangle-paint.cpp")
        target_compile_features(triangle-paint PRIVATE cxx_std_17)
        target_include_directories(triangle-paint PRIVATE
          "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_SOURCE_DIR}/deps_src")
        target_link_libraries(triangle-paint PRIVATE libslic3r EXPAT::EXPAT)
      endfunction()
      cmake_language(DEFER CALL ares_add_triangle_paint_probe)
    endif()
  '';
in
assert nixpkgs != "";
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-triangle-paint";
  version = pin;
  src = source;
  patches = [];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./triangle-paint.cpp} triangle-paint.cpp
    ${python}/bin/python3 ${./triangle-paint-cut.py} src/slic3r/GUI/Gizmos/GLGizmoPainterBase.cpp triangle-paint-extracted.inc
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
    cmake --build . --target triangle-paint --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/triangle-paint
    install -m755 triangle-paint $out/bin/triangle-paint
    cp -r ../resources $out/share/triangle-paint/resources
    printf '%s\n' '${pin}' > $out/share/triangle-paint/source-pin
  '';
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
})
